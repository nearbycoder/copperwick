// Storage. `LicenseStore` is the interface the handlers use; `KvLicenseStore` implements it over
// any Cloudflare-KV-shaped namespace (the `LICENSES` binding in production), and `MemoryKV`
// provides that shape in memory for tests and the Node dev server — so tests exercise the exact
// key layout production uses.
//
// Key layout:
//   lic:<licenseId>                 → LicenseCore (JSON). Written only at issuance, with the same
//                                     content by every racing issuer, so a late write is harmless.
//   pi:<paymentIntentId>            → licenseId
//   email:<lower-cased email>:<id>  → "1"   (index, read with a prefix list)
//   emailed:<licenseId>             → ISO time the purchase email went out
//   refund:<paymentIntentId>        → RefundInfo (JSON). Keyed by PaymentIntent so a refund that
//                                     arrives before the license exists is not lost.
//   mockpi:<paymentIntentId>        → MockPaymentIntent (JSON, mock mode only, 30-day TTL)
//   rl:<bucket>                     → JSON array of hit times (ms), TTL = window
//
// KV has no transactions and is eventually consistent across locations (a read elsewhere can be
// ~60 s stale). Hence: issuance is deterministic (same PaymentIntent → same record), state that
// changes later (emailed, refunded) lives in keys issuance never writes, and rate limits are
// best-effort.

import type { Mode } from "./config.ts";

/** The subset of Cloudflare's KVNamespace this service uses. Adapt any key-value store to it. */
export interface KVNamespaceLike {
  get(key: string): Promise<string | null>;
  put(key: string, value: string, options?: { expirationTtl?: number }): Promise<void>;
  delete(key: string): Promise<void>;
  list(options?: { prefix?: string; limit?: number; cursor?: string }): Promise<{
    keys: { name: string }[];
    list_complete: boolean;
    cursor?: string;
  }>;
}

export interface RefundInfo {
  status: "partial" | "full";
  amountRefundedCents: number;
  chargeId: string;
  updatedAt: string;
}

/** What issuance writes, once. Never changes afterwards. */
export interface LicenseCore {
  licenseId: string;
  paymentIntentId: string;
  key: string;
  /** Purchaser email as entered (trimmed). */
  email: string;
  emailLower: string;
  name: string | null;
  /** Issue date in the key (`YYYY-MM-DD`, UTC, from the PaymentIntent's creation time). */
  iat: string;
  /** When this record was first written (ISO 8601). */
  issuedAt: string;
  mode: Mode;
  amountCents: number;
  currency: string;
}

/** A license as read back: the core plus the state kept under its own keys. */
export interface LicenseRecord extends LicenseCore {
  /** When the purchase email went out; null until it has. */
  emailedAt: string | null;
  /** Set by `charge.refunded`. The key keeps verifying offline; this is for support records. */
  refund: RefundInfo | null;
}

export type MockPaymentIntentStatus = "requires_payment_method" | "processing" | "succeeded" | "canceled";

/** Mock mode only: stripe-mock is stateless, so the service remembers what it "created". */
export interface MockPaymentIntent {
  id: string;
  clientSecret: string;
  email: string;
  name: string | null;
  amountCents: number;
  currency: string;
  status: MockPaymentIntentStatus;
  lastError: string | null;
  /** Unix seconds. */
  createdAt: number;
}

export interface LicenseStore {
  getByPaymentIntent(paymentIntentId: string): Promise<LicenseRecord | null>;
  getById(licenseId: string): Promise<LicenseRecord | null>;
  /** Every license for an address (case-insensitive). */
  listByEmail(email: string): Promise<LicenseRecord[]>;
  /** Write a new license and its indexes. Writing the same license twice is harmless. */
  insert(core: LicenseCore): Promise<void>;
  /** Record that the purchase email was sent. */
  markEmailed(licenseId: string, at: string): Promise<void>;
  getRefund(paymentIntentId: string): Promise<RefundInfo | null>;
  setRefund(paymentIntentId: string, refund: RefundInfo): Promise<void>;
  getMockPaymentIntent(id: string): Promise<MockPaymentIntent | null>;
  putMockPaymentIntent(pi: MockPaymentIntent): Promise<void>;
  /**
   * Sliding-window limiter. Returns true and records the hit when fewer than `limit` hits fall in
   * the last `windowSeconds`; returns false (recording nothing) otherwise.
   */
  rateLimit(bucket: string, limit: number, windowSeconds: number, nowMs: number): Promise<boolean>;
}

const MOCK_PI_TTL_SECONDS = 30 * 24 * 3600;
/** Per-isolate queue of rate-limit updates, keyed by bucket. */
const rateLimitLocks = new Map<string, Promise<void>>();
const MAX_LICENSES_PER_EMAIL = 50;

function parse<T>(raw: string | null): T | null {
  if (raw === null) return null;
  try {
    return JSON.parse(raw) as T;
  } catch {
    return null;
  }
}

export class KvLicenseStore implements LicenseStore {
  private readonly kv: KVNamespaceLike;
  constructor(kv: KVNamespaceLike) {
    this.kv = kv;
  }

  async getById(licenseId: string): Promise<LicenseRecord | null> {
    const stored = parse<LicenseCore & Partial<LicenseRecord>>(await this.kv.get(`lic:${licenseId}`));
    if (!stored) return null;
    const { emailedAt: _e, refund: _r, ...core } = stored; // ignore any legacy inline state
    const [emailedAt, refund] = await Promise.all([this.kv.get(`emailed:${licenseId}`), this.getRefund(core.paymentIntentId)]);
    return { ...core, emailedAt: emailedAt || null, refund };
  }

  async getByPaymentIntent(paymentIntentId: string): Promise<LicenseRecord | null> {
    const id = await this.kv.get(`pi:${paymentIntentId}`);
    return id ? this.getById(id) : null;
  }

  async listByEmail(email: string): Promise<LicenseRecord[]> {
    const prefix = `email:${email.trim().toLowerCase()}:`;
    const ids: string[] = [];
    let cursor: string | undefined;
    do {
      const page = await this.kv.list(cursor ? { prefix, cursor } : { prefix });
      for (const k of page.keys) ids.push(k.name.slice(prefix.length));
      cursor = page.list_complete ? undefined : page.cursor;
    } while (cursor && ids.length < MAX_LICENSES_PER_EMAIL);
    const records = await Promise.all(ids.slice(0, MAX_LICENSES_PER_EMAIL).map((id) => this.getById(id)));
    return records.filter((r): r is LicenseRecord => r !== null).sort((a, b) => a.issuedAt.localeCompare(b.issuedAt));
  }

  async insert(core: LicenseCore): Promise<void> {
    const { licenseId, paymentIntentId, key, email, emailLower, name, iat, issuedAt, mode, amountCents, currency } = core;
    // Core first, then the indexes that point at it.
    await this.kv.put(`lic:${licenseId}`, JSON.stringify({ licenseId, paymentIntentId, key, email, emailLower, name, iat, issuedAt, mode, amountCents, currency }));
    await Promise.all([this.kv.put(`pi:${paymentIntentId}`, licenseId), this.kv.put(`email:${emailLower}:${licenseId}`, "1")]);
  }

  async markEmailed(licenseId: string, at: string): Promise<void> {
    await this.kv.put(`emailed:${licenseId}`, at);
  }

  async getRefund(paymentIntentId: string): Promise<RefundInfo | null> {
    return parse<RefundInfo>(await this.kv.get(`refund:${paymentIntentId}`));
  }

  async setRefund(paymentIntentId: string, refund: RefundInfo): Promise<void> {
    await this.kv.put(`refund:${paymentIntentId}`, JSON.stringify(refund));
  }

  async getMockPaymentIntent(id: string): Promise<MockPaymentIntent | null> {
    return parse<MockPaymentIntent>(await this.kv.get(`mockpi:${id}`));
  }

  async putMockPaymentIntent(pi: MockPaymentIntent): Promise<void> {
    await this.kv.put(`mockpi:${pi.id}`, JSON.stringify(pi), { expirationTtl: MOCK_PI_TTL_SECONDS });
  }

  async rateLimit(bucket: string, limit: number, windowSeconds: number, nowMs: number): Promise<boolean> {
    // KV has no atomic increment. Serialising per bucket inside this isolate stops a burst that lands
    // on one isolate from racing past the limit; across isolates/locations the limit is best-effort.
    const key = `rl:${bucket}`;
    const previous = rateLimitLocks.get(key) ?? Promise.resolve();
    const run = previous.then(() => this.rateLimitUnlocked(key, limit, windowSeconds, nowMs));
    const tail = run.then(
      () => undefined,
      () => undefined,
    );
    rateLimitLocks.set(key, tail);
    try {
      return await run;
    } finally {
      if (rateLimitLocks.get(key) === tail) rateLimitLocks.delete(key);
    }
  }

  private async rateLimitUnlocked(key: string, limit: number, windowSeconds: number, nowMs: number): Promise<boolean> {
    const since = nowMs - windowSeconds * 1000;
    const hits = (parse<number[]>(await this.kv.get(key)) ?? []).filter((t) => typeof t === "number" && t > since);
    if (hits.length >= limit) return false;
    hits.push(nowMs);
    // KV's minimum TTL is 60 s.
    await this.kv.put(key, JSON.stringify(hits), { expirationTtl: Math.max(60, windowSeconds) });
    return true;
  }
}

/** In-memory KV with TTLs and prefix listing, behaving like Cloudflare KV for our purposes. */
export class MemoryKV implements KVNamespaceLike {
  private readonly data = new Map<string, { value: string; expiresAt: number | null }>();
  private readonly now: () => number;

  constructor(now: () => number = Date.now) {
    this.now = now;
  }

  private live(key: string): string | null {
    const entry = this.data.get(key);
    if (!entry) return null;
    if (entry.expiresAt !== null && entry.expiresAt <= this.now()) {
      this.data.delete(key);
      return null;
    }
    return entry.value;
  }

  async get(key: string): Promise<string | null> {
    return this.live(key);
  }

  async put(key: string, value: string, options?: { expirationTtl?: number }): Promise<void> {
    const ttl = options?.expirationTtl;
    this.data.set(key, { value, expiresAt: ttl ? this.now() + ttl * 1000 : null });
  }

  async delete(key: string): Promise<void> {
    this.data.delete(key);
  }

  async list(options: { prefix?: string; limit?: number; cursor?: string } = {}): Promise<{ keys: { name: string }[]; list_complete: boolean; cursor?: string }> {
    const prefix = options.prefix ?? "";
    const limit = Math.min(options.limit ?? 1000, 1000);
    const names = [...this.data.keys()].filter((k) => k.startsWith(prefix) && this.live(k) !== null).sort();
    const start = options.cursor ? names.findIndex((n) => n > options.cursor!) : 0;
    const page = start < 0 ? [] : names.slice(start, start + limit);
    const complete = start < 0 || start + limit >= names.length;
    return complete ? { keys: page.map((name) => ({ name })), list_complete: true } : { keys: page.map((name) => ({ name })), list_complete: false, cursor: page[page.length - 1]! };
  }

  /** Test helper: number of live keys. */
  get size(): number {
    return [...this.data.keys()].filter((k) => this.live(k) !== null).length;
  }

  /** Test helper: live keys, sorted. */
  keys(): string[] {
    return [...this.data.keys()].filter((k) => this.live(k) !== null).sort();
  }
}

export function memoryLicenseStore(now?: () => number): LicenseStore {
  return new KvLicenseStore(new MemoryKV(now));
}
