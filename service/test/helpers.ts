// Shared test helpers. Webhook signatures here are computed with node:crypto, independently of the
// service's Web Crypto implementation, so the two cross-check each other.

import { createHmac, randomBytes } from "node:crypto";
import { readFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";
import { type Deps, handleRequest } from "../src/app.ts";
import type { Env } from "../src/config.ts";
import type { LogLevel } from "../src/log.ts";
import type { Mailer, OutgoingEmail } from "../src/mailer.ts";
import { KvLicenseStore, type LicenseStore, MemoryKV } from "../src/store.ts";

export const REPO_ROOT = join(dirname(fileURLToPath(import.meta.url)), "..", "..");
const testdata = (name: string) => readFileSync(join(REPO_ROOT, "crates", "cw-license", "testdata", name), "utf8");
export const TEST_SEED = testdata("test_license_signing.key").trim();
export const TEST_PUBLIC_KEY = testdata("test_license_verifying.pub").trim();
export const VECTORS = JSON.parse(testdata("vectors.json")) as {
  test_public_key: string;
  licenses: { payload: Record<string, unknown>; key: string; activation_link: string }[];
};

export const WEBHOOK_SECRET = "whsec_test_copperwick_0123456789abcdef";
export const SITE = "http://localhost:4620";
export const T0 = Date.UTC(2026, 10, 30, 12, 0, 0); // 2026-11-30T12:00:00Z

export class CapturingMailer implements Mailer {
  readonly provider = "capture";
  readonly sent: OutgoingEmail[] = [];
  failing = false;
  async send(email: OutgoingEmail): Promise<void> {
    if (this.failing) throw new Error("mail provider unavailable");
    this.sent.push(email);
  }
  of(kind: OutgoingEmail["kind"]): OutgoingEmail[] {
    return this.sent.filter((e) => e.kind === kind);
  }
}

export class TestContext {
  readonly pending: Promise<unknown>[] = [];
  waitUntil(promise: Promise<unknown>): void {
    this.pending.push(promise);
  }
  async drain(): Promise<void> {
    while (this.pending.length > 0) await Promise.allSettled(this.pending.splice(0));
  }
}

export function baseEnv(overrides: Partial<Env> = {}): Env {
  return {
    MOCK_PAYMENTS: "1",
    STRIPE_SECRET_KEY: "sk_test_123",
    STRIPE_API_BASE: "http://localhost:4611",
    STRIPE_WEBHOOK_SECRET: WEBHOOK_SECRET,
    LICENSE_SIGNING_KEY: TEST_SEED,
    LICENSE_ID_SALT: "test-salt-0123456789abcdef",
    ALLOWED_ORIGINS: SITE,
    SITE_URL: SITE,
    EMAIL_PROVIDER: "console",
    ...overrides,
  };
}

export interface CallOptions {
  body?: unknown;
  rawBody?: string | Uint8Array;
  headers?: Record<string, string>;
  origin?: string | null;
  ip?: string | null;
}

export interface CallResult {
  status: number;
  headers: Headers;
  body: any;
  text: string;
}

export interface Harness {
  env: Env;
  kv: MemoryKV;
  store: LicenseStore;
  mailer: CapturingMailer;
  ctx: TestContext;
  clock: { now: number };
  logs: { level: LogLevel; event: string; fields: Record<string, unknown> | undefined }[];
  call(method: string, path: string, opts?: CallOptions): Promise<CallResult>;
  /** POST a Stripe event to /api/webhook, signed like Stripe (or with `signature` verbatim). */
  webhook(event: unknown, opts?: { secret?: string; timestamp?: number; signature?: string }): Promise<CallResult>;
}

export function harness(opts: { env?: Partial<Env>; fetch?: typeof fetch; deps?: Partial<Deps> } = {}): Harness {
  const clock = { now: T0 };
  const kv = new MemoryKV(() => clock.now);
  const env = baseEnv({ LICENSES: kv, ...opts.env });
  const mailer = new CapturingMailer();
  const ctx = new TestContext();
  const logs: Harness["logs"] = [];
  const h: Harness = {
    env,
    kv,
    store: new KvLicenseStore(kv),
    mailer,
    ctx,
    clock,
    logs,
    async call(method, path, o = {}) {
      const headers: Record<string, string> = { ...o.headers };
      const origin = o.origin === undefined ? SITE : o.origin;
      if (origin !== null) headers.Origin = origin;
      let body: string | Uint8Array | undefined;
      if (o.rawBody !== undefined) body = o.rawBody;
      else if (o.body !== undefined) {
        body = JSON.stringify(o.body);
        headers["Content-Type"] ??= "application/json";
      }
      const request = new Request(`http://localhost:4610${path}`, { method, headers, ...(body !== undefined ? { body } : {}) });
      const response = await handleRequest(request, env, ctx, {
        mailer,
        now: () => clock.now,
        log: (level, event, fields) => logs.push({ level, event, fields }),
        ...(opts.fetch ? { fetch: opts.fetch } : {}),
        clientIp: o.ip === undefined ? "203.0.113.7" : o.ip,
        ...opts.deps,
      });
      const text = await response.text();
      let parsed: unknown = null;
      try {
        parsed = text ? JSON.parse(text) : null;
      } catch {
        parsed = null;
      }
      return { status: response.status, headers: response.headers, body: parsed, text };
    },
    async webhook(event, o = {}) {
      const raw = typeof event === "string" ? event : JSON.stringify(event);
      const t = o.timestamp ?? Math.floor(clock.now / 1000);
      const signature = o.signature ?? stripeSignatureHeader(o.secret ?? WEBHOOK_SECRET, raw, t);
      return h.call("POST", "/api/webhook", { rawBody: raw, origin: null, headers: { "Content-Type": "application/json", "Stripe-Signature": signature } });
    },
  };
  return h;
}

/** `Stripe-Signature` computed with node:crypto, the way Stripe documents it. */
export function stripeSignatureHeader(secret: string, payload: string | Uint8Array, timestamp: number, extraItems: string[] = []): string {
  const v1 = createHmac("sha256", secret).update(`${timestamp}.`).update(payload).digest("hex");
  return [`t=${timestamp}`, ...extraItems, `v1=${v1}`].join(",");
}

export interface PiFields {
  id: string;
  email?: string;
  name?: string | null;
  created?: number;
  amount?: number;
  status?: string;
  product?: string;
  livemode?: boolean;
}

export function paymentIntentObject(f: PiFields): Record<string, unknown> {
  const metadata: Record<string, string> = { product: f.product ?? "copperwick", email: f.email ?? "ada@example.com", major: "1" };
  if (f.name) metadata.name = f.name;
  return {
    id: f.id,
    object: "payment_intent",
    amount: f.amount ?? 3900,
    amount_received: f.amount ?? 3900,
    currency: "usd",
    status: f.status ?? "succeeded",
    created: f.created ?? Math.floor(T0 / 1000),
    livemode: f.livemode ?? false,
    metadata,
    receipt_email: f.email ?? "ada@example.com",
    last_payment_error: null,
  };
}

export function stripeEvent(type: string, object: Record<string, unknown>, opts: { livemode?: boolean; id?: string } = {}): Record<string, unknown> {
  return {
    id: opts.id ?? `evt_${randomBytes(12).toString("hex")}`,
    object: "event",
    api_version: "2026-10-28.clover",
    created: Math.floor(T0 / 1000),
    data: { object },
    livemode: opts.livemode ?? false,
    pending_webhooks: 1,
    request: { id: null, idempotency_key: null },
    type,
  };
}

export const succeededEvent = (f: PiFields, opts: { livemode?: boolean; id?: string } = {}) =>
  stripeEvent("payment_intent.succeeded", paymentIntentObject(f), opts.livemode === undefined ? { ...opts, livemode: f.livemode ?? false } : opts);

export function chargeRefundedEvent(f: { paymentIntentId: string; amount?: number; amountRefunded: number; refunded?: boolean; chargeId?: string; livemode?: boolean }) {
  const amount = f.amount ?? 3900;
  return stripeEvent(
    "charge.refunded",
    {
      id: f.chargeId ?? "ch_test_123",
      object: "charge",
      amount,
      amount_refunded: f.amountRefunded,
      refunded: f.refunded ?? f.amountRefunded >= amount,
      payment_intent: f.paymentIntentId,
      currency: "usd",
      livemode: f.livemode ?? false,
    },
    { livemode: f.livemode ?? false },
  );
}

/**
 * A stand-in for stripe-mock's POST /v1/payment_intents (unit tests stay hermetic; the integration
 * test talks to the real stripe-mock).
 */
export function stripeMockLikeFetch(): typeof fetch & { calls: { url: string; init: RequestInit | undefined }[] } {
  let n = 0;
  const calls: { url: string; init: RequestInit | undefined }[] = [];
  const fn = (async (input: string | URL | Request, init?: RequestInit) => {
    const url = String(input instanceof Request ? input.url : input);
    calls.push({ url, init });
    if (url.endsWith("/v1/payment_intents") && init?.method === "POST") {
      n++;
      return new Response(
        JSON.stringify({
          id: `pi_StubIntent${String(n).padStart(6, "0")}`,
          object: "payment_intent",
          amount: Number(new URLSearchParams(String(init.body)).get("amount")),
          currency: "usd",
          status: "requires_payment_method",
          client_secret: "pi_1PgafyB7WZ01zgkWSjxsAJo3_secret_Dm43xiq1k0ywrRRjDoi8y1gkM",
          created: 1234567890,
          livemode: false,
          metadata: {},
          receipt_email: new URLSearchParams(String(init.body)).get("receipt_email"),
        }),
        { status: 200, headers: { "Content-Type": "application/json" } },
      );
    }
    return new Response(JSON.stringify({ error: { type: "invalid_request_error", message: "unexpected call in test" } }), { status: 400 });
  }) as typeof fetch & { calls: typeof calls };
  fn.calls = calls;
  return fn;
}

/** Create a checkout in mock mode through the API; returns ids. */
export async function mockCheckout(h: Harness, email = "ada@example.com", name: string | null = "Ada Lovelace") {
  const res = await h.call("POST", "/api/checkout", { body: name === null ? { email } : { email, name } });
  if (res.status !== 200) throw new Error(`checkout failed: ${res.status} ${res.text}`);
  return res.body as { paymentIntentId: string; clientSecret: string; amountCents: number; currency: string; mode: string };
}

export const licensePath = (pi: string, secret: string) =>
  `/api/license?payment_intent=${encodeURIComponent(pi)}&payment_intent_client_secret=${encodeURIComponent(secret)}`;
