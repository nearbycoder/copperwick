// Configuration from env vars / Worker bindings, validated per request path.
//
// Every route asks loadConfig() for exactly what it needs; problems are collected and reported as
// one ConfigError (→ HTTP 500 "server_misconfigured") that names variables but never values.

import { timingSafeEqual } from "./encoding.ts";
import { decodeSeed } from "./license.ts";
import type { KVNamespaceLike } from "./store.ts";

export type Mode = "mock" | "test" | "live";

/** Env vars (all strings) and bindings. See PAYMENTS.md for each one. */
export interface Env {
  STRIPE_SECRET_KEY?: string | undefined;
  STRIPE_PUBLISHABLE_KEY?: string | undefined;
  STRIPE_WEBHOOK_SECRET?: string | undefined;
  STRIPE_API_BASE?: string | undefined;
  STRIPE_API_VERSION?: string | undefined;
  LICENSE_SIGNING_KEY?: string | undefined;
  LICENSE_PUBLIC_KEY?: string | undefined;
  LICENSE_ID_SALT?: string | undefined;
  PRICE_CENTS?: string | undefined;
  REGULAR_PRICE_CENTS?: string | undefined;
  ALLOWED_ORIGINS?: string | undefined;
  SITE_URL?: string | undefined;
  RECOVER_URL?: string | undefined;
  MOCK_PAYMENTS?: string | undefined;
  EMAIL_PROVIDER?: string | undefined;
  EMAIL_FROM?: string | undefined;
  EMAIL_REPLY_TO?: string | undefined;
  RESEND_API_KEY?: string | undefined;
  POSTMARK_TOKEN?: string | undefined;
  EMAIL_WEBHOOK_URL?: string | undefined;
  EMAIL_WEBHOOK_SECRET?: string | undefined;
  /** Cloudflare KV namespace binding (or any KVNamespaceLike on other hosts). */
  LICENSES?: KVNamespaceLike | undefined;
}

export const CURRENCY = "usd";
export const REFUND_DAYS = 14;
export const DEFAULT_PRICE_CENTS = 3900;
export const DEFAULT_REGULAR_PRICE_CENTS = 5900;
export const DEFAULT_STRIPE_API_BASE = "https://api.stripe.com";
/** The throwaway test seed committed in crates/cw-license/testdata (public: never valid for live sales). */
export const TEST_LICENSE_SEED = "mNbKN3TitF6usyTaeTccnlGDtxj4rRbG3dEpfAGuQ7w";

export class ConfigError extends Error {
  readonly problems: string[];
  constructor(problems: string[]) {
    super(`Server configuration problem: ${problems.join(" ")}`);
    this.name = "ConfigError";
    this.problems = problems;
  }
}

export interface BaseConfig {
  mode: Mode;
  currency: typeof CURRENCY;
  priceCents: number;
  regularPriceCents: number;
  refundDays: number;
  /** Exact origins allowed by CORS; "*" allows any. */
  allowedOrigins: string[];
}

export interface StripeConfig {
  secretKey: string;
  apiBase: string;
  apiVersion: string | undefined;
}

export interface LicenseConfig {
  seed: string;
  idSalt: string;
  /** When set, the signing key must match this public key (guards against a mixed-up secret). */
  expectedPublicKey: string | undefined;
}

export type MailConfig =
  | { provider: "console"; from: string; replyTo: string | undefined }
  | { provider: "resend"; from: string; replyTo: string | undefined; apiKey: string }
  | { provider: "postmark"; from: string; replyTo: string | undefined; token: string }
  | { provider: "webhook"; from: string; replyTo: string | undefined; url: string; secret: string | undefined };

export interface SiteConfig {
  siteUrl: string;
  recoverUrl: string;
}

interface NeedMap {
  stripe: StripeConfig;
  publishableKey: string | null;
  webhookSecret: string;
  license: LicenseConfig;
  mail: MailConfig;
  site: SiteConfig;
}
export type Need = keyof NeedMap;
export type LoadedConfig<N extends Need> = BaseConfig & { [K in N]: NeedMap[K] };

const str = (v: string | undefined): string | undefined => {
  const t = v?.trim();
  return t ? t : undefined;
};

/** Mock mode is on only for exactly MOCK_PAYMENTS=1. */
export function isMockEnabled(env: Env): boolean {
  return str(env.MOCK_PAYMENTS) === "1";
}

const isLoopbackHost = (host: string): boolean => host === "localhost" || host === "127.0.0.1" || host === "[::1]" || host.endsWith(".localhost");

function parseCents(name: string, raw: string | undefined, fallback: number, problems: string[]): number {
  const v = str(raw);
  if (v === undefined) return fallback;
  if (!/^\d{1,7}$/.test(v) || Number(v) < 50 || Number(v) > 1_000_000) {
    problems.push(`${name} must be a whole number of cents between 50 and 1000000.`);
    return fallback;
  }
  return Number(v);
}

function parseOrigins(raw: string | undefined, problems: string[]): string[] {
  const out: string[] = [];
  for (const item of (raw ?? "").split(",")) {
    const o = item.trim().replace(/\/+$/, "");
    if (!o) continue;
    if (o === "*") {
      out.push(o);
      continue;
    }
    let url: URL | undefined;
    try {
      url = new URL(o);
    } catch {
      url = undefined;
    }
    if (!url || (url.protocol !== "https:" && url.protocol !== "http:") || url.origin !== o) {
      problems.push(`ALLOWED_ORIGINS entries must be origins like https://example.com (no path); "${o.slice(0, 80)}" is not.`);
      continue;
    }
    out.push(url.origin);
  }
  return out;
}

function parseHttpUrl(name: string, raw: string | undefined, problems: string[], opts: { allowHttpLoopback: boolean }): URL | undefined {
  const v = str(raw);
  if (!v) return undefined;
  let url: URL;
  try {
    url = new URL(v);
  } catch {
    problems.push(`${name} is not a valid URL.`);
    return undefined;
  }
  const ok = url.protocol === "https:" || (url.protocol === "http:" && opts.allowHttpLoopback && isLoopbackHost(url.hostname));
  if (!ok || url.username || url.password) {
    problems.push(`${name} must be an https:// URL${opts.allowHttpLoopback ? " (http:// only for localhost)" : ""}.`);
    return undefined;
  }
  return url;
}

const SECRET_KEY_PROBLEM =
  "STRIPE_SECRET_KEY must be a Stripe secret or restricted key (sk_test_…, sk_live_…, rk_test_… or rk_live_…) with no spaces or line breaks.";

function resolveMode(env: Env, problems: string[]): Mode {
  const key = str(env.STRIPE_SECRET_KEY);
  const live = !!key && /^(sk|rk)_live_/.test(key);
  // Strict shape: anything else (an embedded newline, say) could end up echoed in a header error.
  const wellFormed = !key || /^(sk|rk)_(test|live)_[A-Za-z0-9_]+$/.test(key);
  if (isMockEnabled(env)) {
    if (live) problems.push("MOCK_PAYMENTS=1 cannot be combined with a live Stripe secret key.");
    else if (!wellFormed) problems.push(SECRET_KEY_PROBLEM);
    return "mock";
  }
  if (!key) {
    problems.push("STRIPE_SECRET_KEY is not set (or set MOCK_PAYMENTS=1 for local development).");
    return "test";
  }
  if (!wellFormed) problems.push(SECRET_KEY_PROBLEM);
  return live ? "live" : "test";
}

function loadStripe(env: Env, mode: Mode, problems: string[]): StripeConfig {
  const apiBaseUrl = parseHttpUrl("STRIPE_API_BASE", env.STRIPE_API_BASE, problems, { allowHttpLoopback: true });
  const apiBase = apiBaseUrl ? apiBaseUrl.origin + apiBaseUrl.pathname.replace(/\/+$/, "") : DEFAULT_STRIPE_API_BASE;
  if (mode === "mock" && !isLoopbackHost(new URL(apiBase).hostname)) {
    // Mock mode fabricates payments; it must never be reachable on a deployed service.
    problems.push("MOCK_PAYMENTS=1 requires STRIPE_API_BASE to point at a local stripe-mock (http://localhost:4611).");
  }
  if (mode === "live" && new URL(apiBase).protocol !== "https:") problems.push("STRIPE_API_BASE must use https:// with a live key.");
  return {
    secretKey: str(env.STRIPE_SECRET_KEY) ?? "sk_test_mock",
    apiBase,
    apiVersion: str(env.STRIPE_API_VERSION),
  };
}

function loadPublishableKey(env: Env, mode: Mode, problems: string[]): string | null {
  if (mode === "mock") return null; // mock PaymentIntents can't be confirmed by Stripe.js
  const pk = str(env.STRIPE_PUBLISHABLE_KEY);
  const prefix = mode === "live" ? "pk_live_" : "pk_test_";
  if (!pk) problems.push(`STRIPE_PUBLISHABLE_KEY is not set (expected ${prefix}…).`);
  else if (!pk.startsWith(prefix)) problems.push(`STRIPE_PUBLISHABLE_KEY must start with ${prefix} to match STRIPE_SECRET_KEY.`);
  return pk ?? null;
}

function loadWebhookSecret(env: Env, problems: string[]): string {
  const secret = str(env.STRIPE_WEBHOOK_SECRET);
  if (!secret) problems.push("STRIPE_WEBHOOK_SECRET is not set (whsec_… from the Stripe webhook endpoint).");
  else if (!secret.startsWith("whsec_") || secret.length < 16) problems.push("STRIPE_WEBHOOK_SECRET must be a Stripe endpoint secret (whsec_…).");
  return secret ?? "";
}

function loadLicense(env: Env, mode: Mode, problems: string[]): LicenseConfig {
  const seed = str(env.LICENSE_SIGNING_KEY);
  if (!seed || !decodeSeed(seed)) {
    problems.push("LICENSE_SIGNING_KEY is missing or is not a base64url 32-byte Ed25519 seed (create one with `cargo run -p cw-keygen -- keypair`).");
  } else if (mode === "live" && timingSafeEqual(decodeSeed(seed)!, decodeSeed(TEST_LICENSE_SEED)!)) {
    problems.push("LICENSE_SIGNING_KEY is the public test key; release builds reject its licenses. Use the production seed.");
  }
  const salt = str(env.LICENSE_ID_SALT);
  if (!salt || salt.length < 16) problems.push("LICENSE_ID_SALT must be set to at least 16 random characters.");
  const expected = str(env.LICENSE_PUBLIC_KEY);
  return { seed: seed ?? "", idSalt: salt ?? "", expectedPublicKey: expected };
}

const EMAIL_HEADER_RE = /^[^\r\n\u0000-\u001f\u007f]{3,320}$/;

function loadMail(env: Env, mode: Mode, problems: string[]): MailConfig {
  const provider = (str(env.EMAIL_PROVIDER) ?? "console").toLowerCase();
  const from = str(env.EMAIL_FROM);
  const replyTo = str(env.EMAIL_REPLY_TO);
  if (from !== undefined && (!EMAIL_HEADER_RE.test(from) || !from.includes("@"))) problems.push("EMAIL_FROM must look like `Copperwick <licenses@example.com>`.");
  if (replyTo !== undefined && (!EMAIL_HEADER_RE.test(replyTo) || !replyTo.includes("@"))) problems.push("EMAIL_REPLY_TO must be an email address.");
  const fromOrDefault = from ?? "Copperwick <licenses@copperwick.invalid>";
  switch (provider) {
    case "console":
      // Live customers must get their key by email (and recovery depends on it).
      if (mode === "live") problems.push("EMAIL_PROVIDER=console only logs; choose resend, postmark or webhook before taking live payments.");
      return { provider, from: fromOrDefault, replyTo };
    case "resend": {
      const apiKey = str(env.RESEND_API_KEY);
      if (!apiKey) problems.push("EMAIL_PROVIDER=resend needs RESEND_API_KEY.");
      if (!from) problems.push("EMAIL_PROVIDER=resend needs EMAIL_FROM (an address on a domain verified in Resend).");
      return { provider, from: fromOrDefault, replyTo, apiKey: apiKey ?? "" };
    }
    case "postmark": {
      const token = str(env.POSTMARK_TOKEN);
      if (!token) problems.push("EMAIL_PROVIDER=postmark needs POSTMARK_TOKEN (a Server API token).");
      if (!from) problems.push("EMAIL_PROVIDER=postmark needs EMAIL_FROM (a confirmed Postmark sender signature).");
      return { provider, from: fromOrDefault, replyTo, token: token ?? "" };
    }
    case "webhook": {
      const url = parseHttpUrl("EMAIL_WEBHOOK_URL", env.EMAIL_WEBHOOK_URL, problems, { allowHttpLoopback: mode !== "live" });
      if (!str(env.EMAIL_WEBHOOK_URL)) problems.push("EMAIL_PROVIDER=webhook needs EMAIL_WEBHOOK_URL.");
      return { provider, from: fromOrDefault, replyTo, url: url?.href ?? "", secret: str(env.EMAIL_WEBHOOK_SECRET) };
    }
    default:
      problems.push("EMAIL_PROVIDER must be one of console, resend, postmark, webhook.");
      return { provider: "console", from: fromOrDefault, replyTo };
  }
}

function loadSite(env: Env, mode: Mode, problems: string[]): SiteConfig {
  const site = parseHttpUrl("SITE_URL", env.SITE_URL, problems, { allowHttpLoopback: mode !== "live" });
  if (!str(env.SITE_URL)) problems.push("SITE_URL is not set (the marketing site, used for links in emails).");
  const siteUrl = site ? site.href.replace(/\/+$/, "") : "";
  const recover = parseHttpUrl("RECOVER_URL", env.RECOVER_URL, problems, { allowHttpLoopback: mode !== "live" });
  return { siteUrl, recoverUrl: recover?.href ?? `${siteUrl}/recover/` };
}

/** Parse and validate what a route needs. Throws ConfigError listing every problem found. */
export function loadConfig<N extends Need>(env: Env, needs: readonly N[]): LoadedConfig<N> {
  const problems: string[] = [];
  const mode = resolveMode(env, problems);
  const priceCents = parseCents("PRICE_CENTS", env.PRICE_CENTS, DEFAULT_PRICE_CENTS, problems);
  const regularPriceCents = parseCents("REGULAR_PRICE_CENTS", env.REGULAR_PRICE_CENTS, DEFAULT_REGULAR_PRICE_CENTS, problems);
  if (priceCents > regularPriceCents) problems.push("PRICE_CENTS must not be higher than REGULAR_PRICE_CENTS.");
  const base: BaseConfig = {
    mode,
    currency: CURRENCY,
    priceCents,
    regularPriceCents,
    refundDays: REFUND_DAYS,
    allowedOrigins: parseOrigins(env.ALLOWED_ORIGINS, problems),
  };
  const extra: Partial<NeedMap> = {};
  const want = new Set<Need>(needs);
  if (want.has("stripe")) extra.stripe = loadStripe(env, mode, problems);
  if (want.has("publishableKey")) extra.publishableKey = loadPublishableKey(env, mode, problems);
  if (want.has("webhookSecret")) extra.webhookSecret = loadWebhookSecret(env, problems);
  if (want.has("license")) extra.license = loadLicense(env, mode, problems);
  if (want.has("mail")) extra.mail = loadMail(env, mode, problems);
  if (want.has("site")) extra.site = loadSite(env, mode, problems);
  if (problems.length > 0) throw new ConfigError(problems);
  return { ...base, ...extra } as LoadedConfig<N>;
}
