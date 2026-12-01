// The license service: one host-agnostic fetch handler.
//
//   GET  /api/health          liveness
//   GET  /api/config          prices + Stripe publishable key for the buy page
//   POST /api/checkout        create a PaymentIntent
//   GET  /api/license         success page: poll for the key (needs the PaymentIntent's client secret)
//   POST /api/recover         email every license for an address (always 202)
//   POST /api/webhook         Stripe webhooks (payment_intent.succeeded, charge.refunded)
//   POST /api/mock/complete   MOCK_PAYMENTS=1 only: fabricate + dispatch a signed webhook event
//
// Uses only fetch/Request/Response/URL/Web Crypto, so it runs unmodified on Cloudflare Workers and
// with a few lines of glue on Deno Deploy, Vercel/Netlify Edge and Node (see node/server.ts).

import { ConfigError, type Env, isMockEnabled, type LicenseConfig, type LoadedConfig, type MailConfig, type Mode, loadConfig } from "./config.ts";
import { type LicenseForEmail, purchaseEmail, recoveryEmail } from "./emails.ts";
import { fromUtf8, randomString, sha256Hex, timingSafeEqualText, utf8 } from "./encoding.ts";
import {
  activationLink,
  deriveLicenseId,
  EDITION,
  importSigningKey,
  isoDate,
  type LicensePayload,
  MAJOR_VERSION,
  PRODUCT_ID,
  PRODUCT_NAME,
  publicKeyForSeed,
  signLicense,
} from "./license.ts";
import { consoleLogger, errorMessage, type Logger } from "./log.ts";
import { createMailer, type Mailer } from "./mailer.ts";
import {
  KvLicenseStore,
  type LicenseCore,
  type LicenseRecord,
  type LicenseStore,
  type MockPaymentIntent,
  type MockPaymentIntentStatus,
  type RefundInfo,
} from "./store.ts";
import { signStripePayload, verifyStripeSignature } from "./stripe-signature.ts";
import { StripeApiError, StripeClient, type StripePaymentIntent } from "./stripe.ts";
import { corsHeaders, errorBody, HttpError, isOriginAllowed, json, parseAllowedOrigins, preflight, readBodyBytes, readJsonObject } from "./http.ts";
import { CLIENT_SECRET_RE, normalizeEmail, normalizeName, PAYMENT_INTENT_ID_RE } from "./validate.ts";

/** The part of Cloudflare's ExecutionContext the service uses. */
export interface ExecutionContextLike {
  waitUntil(promise: Promise<unknown>): void;
}

/** Overridable dependencies (tests, other hosts). Everything defaults to production behaviour. */
export interface Deps {
  /** Default: KvLicenseStore over env.LICENSES. */
  store?: LicenseStore | undefined;
  /** Default: chosen by EMAIL_PROVIDER. */
  mailer?: Mailer | undefined;
  /** Outgoing HTTP (Stripe, email providers). Default: global fetch. */
  fetch?: typeof fetch | undefined;
  /** Clock in milliseconds. Default: Date.now. */
  now?: (() => number) | undefined;
  log?: Logger | undefined;
  /** Client IP for per-IP rate limits. Default: the CF-Connecting-IP header (set by Cloudflare). */
  clientIp?: string | null | undefined;
}

export const JSON_BODY_LIMIT = 8 * 1024;
export const WEBHOOK_BODY_LIMIT = 256 * 1024;
export const RECOVER_LIMIT_PER_EMAIL = 3;
export const RECOVER_LIMIT_PER_IP = 10;
const HOUR = 3600;

interface App {
  env: Env;
  ctx: ExecutionContextLike;
  deps: Deps;
  log: Logger;
  now: () => number;
  fetch: typeof fetch;
  clientIp: string | null;
  store(): LicenseStore;
  mailer(cfg: MailConfig, mode: Mode): Mailer;
}

/** What a paid (or paying) PaymentIntent tells us about the purchase. */
interface Purchase {
  paymentIntentId: string;
  email: string;
  name: string | null;
  /** PaymentIntent creation time, Unix seconds (→ the key's `iat`). */
  createdAt: number;
  amountCents: number;
  currency: string;
}

type Route = { [method: string]: (app: App, request: Request, url: URL) => Promise<Response> };

const ROUTES: Record<string, Route> = {
  "/api/health": { GET: async () => json(200, { ok: true }) },
  "/api/config": { GET: getConfig },
  "/api/checkout": { POST: postCheckout },
  "/api/license": { GET: getLicense },
  "/api/recover": { POST: postRecover },
  "/api/webhook": { POST: postWebhook },
  "/api/mock/complete": { POST: postMockComplete },
};

/** Routes a browser calls cross-origin; the webhook is server-to-server and gets no CORS. */
const BROWSER_ROUTES = new Set(["/api/health", "/api/config", "/api/checkout", "/api/license", "/api/recover", "/api/mock/complete"]);

export async function handleRequest(request: Request, env: Env, ctx: ExecutionContextLike, deps: Deps = {}): Promise<Response> {
  const url = new URL(request.url);
  const path = url.pathname.length > 1 ? url.pathname.replace(/\/+$/, "") : url.pathname;
  const origin = request.headers.get("Origin");
  const allowed = parseAllowedOrigins(env.ALLOWED_ORIGINS);
  const log = deps.log ?? consoleLogger;
  const withCors = (res: Response): Response => {
    if (!BROWSER_ROUTES.has(path)) return res;
    for (const [k, v] of Object.entries(corsHeaders(origin, allowed))) res.headers.set(k, v);
    return res;
  };

  const route = Object.hasOwn(ROUTES, path) ? ROUTES[path] : undefined;
  // The mock endpoint does not exist unless MOCK_PAYMENTS=1.
  if (!route || (path === "/api/mock/complete" && !isMockEnabled(env))) return withCors(json(404, errorBody("not_found")));

  if (request.method === "OPTIONS" && BROWSER_ROUTES.has(path)) return preflight(origin, allowed, Object.keys(route));
  const handler = Object.hasOwn(route, request.method) ? route[request.method] : undefined;
  if (!handler) return withCors(json(405, errorBody("method_not_allowed"), { Allow: [...Object.keys(route), ...(BROWSER_ROUTES.has(path) ? ["OPTIONS"] : [])].join(", ") }));
  // State-changing browser calls from origins we don't serve are refused outright (CORS only stops reading).
  if (request.method === "POST" && BROWSER_ROUTES.has(path) && origin !== null && !isOriginAllowed(origin, allowed)) {
    return json(403, errorBody("origin_not_allowed", "This origin may not call the license API."));
  }

  let store: LicenseStore | undefined = deps.store;
  const app: App = {
    env,
    ctx,
    deps,
    log,
    now: deps.now ?? Date.now,
    fetch: deps.fetch ?? ((input, init) => fetch(input, init)),
    clientIp: deps.clientIp !== undefined ? deps.clientIp : request.headers.get("CF-Connecting-IP"),
    store() {
      if (!store) {
        if (!env.LICENSES) throw new ConfigError(["The LICENSES KV namespace binding is missing."]);
        store = new KvLicenseStore(env.LICENSES);
      }
      return store;
    },
    mailer(cfg, mode) {
      return deps.mailer ?? createMailer(cfg, { mode, fetch: this.fetch, log });
    },
  };

  try {
    return withCors(await handler(app, request, url));
  } catch (err) {
    if (err instanceof HttpError) return withCors(json(err.status, errorBody(err.code, err.publicMessage), err.headers));
    if (err instanceof ConfigError) {
      log("error", "config.invalid", { path, problems: err.problems });
      return withCors(json(500, errorBody("server_misconfigured", err.message)));
    }
    log("error", "request.failed", { path, error: errorMessage(err) });
    return withCors(json(500, errorBody("internal_error", "Something went wrong on our side. Please try again in a minute.")));
  }
}

// ---------------------------------------------------------------------------------------------
// GET /api/config

async function getConfig(app: App): Promise<Response> {
  const cfg = loadConfig(app.env, ["publishableKey"]);
  return json(200, {
    mode: cfg.mode,
    publishableKey: cfg.publishableKey,
    currency: cfg.currency,
    launchPriceCents: cfg.priceCents,
    regularPriceCents: cfg.regularPriceCents,
    refundDays: cfg.refundDays,
    product: PRODUCT_NAME,
    majorVersion: MAJOR_VERSION,
  });
}

// ---------------------------------------------------------------------------------------------
// POST /api/checkout

async function postCheckout(app: App, request: Request): Promise<Response> {
  const body = await readJsonObject(request, JSON_BODY_LIMIT);
  const email = normalizeEmail(body.email);
  if (!email) throw new HttpError(400, "invalid_email", "Please enter a valid email address. Your license key is sent there.");
  const name = normalizeName(body.name);
  if (!name.ok) throw new HttpError(400, "invalid_name", "Please enter a name of at most 100 characters, or leave it blank.");

  // Everything needed to fulfil the order (sign, store, email) must be in place before anyone pays.
  const cfg = loadConfig(app.env, ["stripe", "webhookSecret", "license", "mail", "site"]);
  await signingKey(cfg.license); // also enforces LICENSE_PUBLIC_KEY
  const store = app.store();
  const stripe = new StripeClient({ ...cfg.stripe, fetch: app.fetch });
  const metadata: Record<string, string> = { product: PRODUCT_ID, email, major: String(MAJOR_VERSION) };
  if (name.name) metadata.name = name.name;

  let pi: StripePaymentIntent;
  try {
    pi = await stripe.createPaymentIntent(
      {
        amount: cfg.priceCents,
        currency: cfg.currency,
        automatic_payment_methods: { enabled: true },
        receipt_email: email,
        description: `${PRODUCT_NAME} ${MAJOR_VERSION}.x license`,
        metadata,
      },
      `copperwick-checkout-${randomString(32)}`,
    );
  } catch (err) {
    if (err instanceof StripeApiError && err.status === 400 && err.param === "receipt_email") {
      throw new HttpError(400, "invalid_email", "Please enter a valid email address. Your license key is sent there.");
    }
    app.log("error", "checkout.stripe_failed", { error: errorMessage(err) });
    throw new HttpError(502, "payment_provider_error", "We couldn't start checkout. Please try again in a moment.");
  }
  if (typeof pi.id !== "string" || !PAYMENT_INTENT_ID_RE.test(pi.id) || (cfg.mode !== "mock" && typeof pi.client_secret !== "string")) {
    app.log("error", "checkout.unexpected_stripe_response", {});
    throw new HttpError(502, "payment_provider_error", "We couldn't start checkout. Please try again in a moment.");
  }

  let paymentIntentId = pi.id;
  let clientSecret = pi.client_secret ?? "";
  let amountCents = pi.amount;
  if (cfg.mode === "mock") {
    // stripe-mock returns one fixed fixture client secret and remembers nothing, so mock mode mints
    // a real-looking secret and keeps its own record of the PaymentIntent.
    if (await store.getMockPaymentIntent(paymentIntentId)) paymentIntentId = `pi_mock${randomString(24)}`;
    clientSecret = `${paymentIntentId}_secret_${randomString(24)}`;
    amountCents = cfg.priceCents;
    await store.putMockPaymentIntent({
      id: paymentIntentId,
      clientSecret,
      email,
      name: name.name,
      amountCents,
      currency: cfg.currency,
      status: "requires_payment_method",
      lastError: null,
      createdAt: Math.floor(app.now() / 1000),
    });
  }
  app.log("info", "checkout.created", { paymentIntentId, mode: cfg.mode });
  return json(200, { paymentIntentId, clientSecret, amountCents, currency: cfg.currency, mode: cfg.mode });
}

// ---------------------------------------------------------------------------------------------
// GET /api/license?payment_intent=…&payment_intent_client_secret=…

const NOT_FOUND = () => json(404, errorBody("not_found"));

type PaymentState = { kind: "succeeded" } | { kind: "processing" } | { kind: "failed"; message: string };

function classify(status: string, lastError: string | null | undefined): PaymentState {
  if (status === "succeeded") return { kind: "succeeded" };
  if (status === "canceled") return { kind: "failed", message: "This payment was canceled, so you weren't charged. You can start a new purchase any time." };
  if (status === "requires_payment_method" && lastError) {
    const reason = lastError.replace(/[\p{Cc}]/gu, " ").trim().slice(0, 200);
    return { kind: "failed", message: `${reason}${/[.!?]$/.test(reason) ? "" : "."} You weren't charged. Please go back and try again.` };
  }
  // requires_payment_method (nothing attempted yet), requires_action, requires_confirmation,
  // requires_capture, processing: not finished.
  return { kind: "processing" };
}

async function getLicense(app: App, _request: Request, url: URL): Promise<Response> {
  const paymentIntentId = url.searchParams.get("payment_intent") ?? "";
  const clientSecret = url.searchParams.get("payment_intent_client_secret") ?? "";
  // Unknown id, malformed input and a wrong secret all get the same answer: no enumeration.
  if (!PAYMENT_INTENT_ID_RE.test(paymentIntentId) || !CLIENT_SECRET_RE.test(clientSecret)) return NOT_FOUND();

  const cfg = loadConfig(app.env, ["stripe", "license"]);
  const store = app.store();
  let state: PaymentState;
  let purchase: Purchase | null;

  if (cfg.mode === "mock") {
    const mock = await store.getMockPaymentIntent(paymentIntentId);
    if (!mock || !timingSafeEqualText(mock.clientSecret, clientSecret)) return NOT_FOUND();
    state = classify(mock.status, mock.lastError);
    purchase = purchaseFromMock(mock);
  } else {
    let pi: StripePaymentIntent | null;
    try {
      pi = await new StripeClient({ ...cfg.stripe, fetch: app.fetch }).retrievePaymentIntent(paymentIntentId);
    } catch (err) {
      app.log("error", "license.stripe_failed", { paymentIntentId, error: errorMessage(err) });
      throw new HttpError(502, "payment_provider_error", "We couldn't check your payment just now. This page will keep trying.");
    }
    if (!pi || typeof pi.client_secret !== "string" || !timingSafeEqualText(pi.client_secret, clientSecret) || pi.metadata?.product !== PRODUCT_ID) {
      return NOT_FOUND();
    }
    state = classify(pi.status, pi.last_payment_error?.message);
    purchase = purchaseFromIntent(pi);
  }

  if (state.kind === "processing") return json(200, { status: "processing" });
  if (state.kind === "failed") return json(402, { status: "failed", message: state.message });
  if (!purchase) {
    app.log("error", "license.unusable_payment_intent", { paymentIntentId });
    throw new HttpError(500, "internal_error", "Your payment went through but we couldn't create the key automatically. Please contact support.");
  }
  const { record } = await issueLicense(app, cfg, purchase);
  return json(200, { status: "ready", key: record.key, activationLink: activationLink(record.key), email: record.email, licenseId: record.licenseId });
}

function purchaseFromMock(mock: MockPaymentIntent): Purchase {
  return {
    paymentIntentId: mock.id,
    email: mock.email,
    name: mock.name,
    createdAt: mock.createdAt,
    amountCents: mock.amountCents,
    currency: mock.currency,
  };
}

/** Purchase details from a PaymentIntent we created (metadata.email, metadata.name). */
function purchaseFromIntent(pi: StripePaymentIntent): Purchase | null {
  const email = normalizeEmail(pi.metadata?.email) ?? normalizeEmail(pi.receipt_email);
  if (!email || typeof pi.created !== "number" || !Number.isFinite(pi.created)) return null;
  const name = normalizeName(pi.metadata?.name);
  return {
    paymentIntentId: pi.id,
    email,
    name: name.ok ? name.name : null,
    createdAt: pi.created,
    amountCents: typeof pi.amount === "number" ? pi.amount : 0,
    currency: typeof pi.currency === "string" ? pi.currency : "usd",
  };
}

// ---------------------------------------------------------------------------------------------
// Issuance (shared by the webhook and the success page)

const signingKeys = new Map<string, Promise<CryptoKey>>();

function signingKey(lc: LicenseConfig): Promise<CryptoKey> {
  const cacheKey = `${lc.seed}\n${lc.expectedPublicKey ?? ""}`;
  let key = signingKeys.get(cacheKey);
  if (!key) {
    key = (async () => {
      if (lc.expectedPublicKey) {
        const actual = await publicKeyForSeed(lc.seed);
        if (actual !== lc.expectedPublicKey.replace(/=+$/, "")) {
          throw new ConfigError(["LICENSE_SIGNING_KEY does not match LICENSE_PUBLIC_KEY; refusing to issue keys the app would reject."]);
        }
      }
      return importSigningKey(lc.seed);
    })();
    key.catch(() => signingKeys.delete(cacheKey));
    if (signingKeys.size > 4) signingKeys.clear();
    signingKeys.set(cacheKey, key);
  }
  return key;
}

/**
 * Get-or-create the license for a paid PaymentIntent. Every field of the key is derived from the
 * PaymentIntent (id via HMAC, iat from its creation date), so racing callers — webhook vs. success
 * page, or two webhook deliveries — produce byte-identical keys even if neither sees the other's
 * write in KV.
 */
async function issueLicense(app: App, cfg: LoadedConfig<"license">, purchase: Purchase): Promise<{ record: LicenseRecord; created: boolean }> {
  const store = app.store();
  const existing = await store.getByPaymentIntent(purchase.paymentIntentId);
  if (existing) return { record: existing, created: false };

  const licenseId = await deriveLicenseId(cfg.license.idSalt, purchase.paymentIntentId);
  const payload: LicensePayload = {
    v: 1,
    p: PRODUCT_ID,
    id: licenseId,
    e: purchase.email,
    ...(purchase.name ? { n: purchase.name } : {}),
    ed: EDITION,
    mv: MAJOR_VERSION,
    iat: isoDate(purchase.createdAt),
  };
  const key = await signLicense(payload, await signingKey(cfg.license));
  const core: LicenseCore = {
    licenseId,
    paymentIntentId: purchase.paymentIntentId,
    key,
    email: purchase.email,
    emailLower: purchase.email.toLowerCase(),
    name: purchase.name,
    iat: payload.iat,
    issuedAt: new Date(app.now()).toISOString(),
    mode: cfg.mode,
    amountCents: purchase.amountCents,
    currency: purchase.currency,
  };
  await store.insert(core);
  app.log("info", "license.issued", { licenseId, paymentIntentId: purchase.paymentIntentId, mode: cfg.mode });
  // Read back, so state recorded elsewhere (an early refund, a racing webhook's email) is included.
  const record = (await store.getById(licenseId)) ?? { ...core, emailedAt: null, refund: await store.getRefund(core.paymentIntentId) };
  return { record, created: true };
}

const forEmail = (r: LicenseRecord): LicenseForEmail => ({ licenseId: r.licenseId, key: r.key, email: r.email, name: r.name, iat: r.iat });

// ---------------------------------------------------------------------------------------------
// POST /api/webhook (and /api/mock/complete, which dispatches through processWebhook)

async function postWebhook(app: App, request: Request): Promise<Response> {
  const raw = await readBodyBytes(request, WEBHOOK_BODY_LIMIT);
  return processWebhook(app, raw, request.headers.get("Stripe-Signature"));
}

interface StripeEvent {
  id: string;
  type: string;
  livemode: boolean;
  data: { object: Record<string, unknown> };
}

function isStripeEvent(v: unknown): v is StripeEvent {
  if (typeof v !== "object" || v === null) return false;
  const e = v as Record<string, unknown>;
  const data = e.data as Record<string, unknown> | undefined;
  return typeof e.id === "string" && typeof e.type === "string" && typeof data === "object" && data !== null && typeof data.object === "object" && data.object !== null;
}

const ack = (extra: Record<string, unknown> = {}) => json(200, { received: true, ...extra });

async function processWebhook(app: App, raw: Uint8Array, signatureHeader: string | null): Promise<Response> {
  // "stripe" is loaded for its checks only (mock mode must point at a local stripe-mock).
  const cfg = loadConfig(app.env, ["stripe", "webhookSecret", "license", "mail", "site"]);
  const check = await verifyStripeSignature(signatureHeader, raw, cfg.webhookSecret, Math.floor(app.now() / 1000));
  if (!check.ok) {
    app.log("warn", "webhook.rejected", { reason: check.reason });
    return json(400, errorBody("invalid_signature", "Webhook signature verification failed."));
  }
  let event: unknown;
  try {
    event = JSON.parse(fromUtf8(raw));
  } catch {
    event = undefined;
  }
  if (!isStripeEvent(event)) return json(400, errorBody("invalid_payload", "Not a Stripe event."));

  const expectLive = cfg.mode === "live";
  if (cfg.mode !== "mock" && event.livemode !== expectLive) {
    app.log("warn", "webhook.wrong_mode", { eventId: event.id, type: event.type, livemode: event.livemode, mode: cfg.mode });
    return ack({ ignored: "livemode mismatch" });
  }
  app.log("info", "webhook.received", { eventId: event.id, type: event.type });

  switch (event.type) {
    case "payment_intent.succeeded":
      return onPaymentSucceeded(app, cfg, event);
    case "charge.refunded":
      return onChargeRefunded(app, cfg, event);
    case "payment_intent.processing":
    case "payment_intent.payment_failed":
    case "payment_intent.canceled":
      await syncMockStatus(app, cfg.mode, event.data.object as unknown as StripePaymentIntent);
      return ack();
    default:
      return ack({ ignored: "event type not handled" });
  }
}

/** Mock mode: mirror the event's PaymentIntent status into the record /api/license reads. */
async function syncMockStatus(app: App, mode: Mode, pi: StripePaymentIntent): Promise<void> {
  if (mode !== "mock" || typeof pi.id !== "string") return;
  const store = app.store();
  const mock = await store.getMockPaymentIntent(pi.id);
  if (!mock) return;
  const statuses: MockPaymentIntentStatus[] = ["requires_payment_method", "processing", "succeeded", "canceled"];
  if (!statuses.includes(pi.status as MockPaymentIntentStatus)) return;
  mock.status = pi.status as MockPaymentIntentStatus;
  mock.lastError = typeof pi.last_payment_error?.message === "string" ? pi.last_payment_error.message : null;
  await store.putMockPaymentIntent(mock);
}

async function onPaymentSucceeded(app: App, cfg: LoadedConfig<"license" | "mail" | "site">, event: StripeEvent): Promise<Response> {
  const pi = event.data.object as unknown as StripePaymentIntent;
  if (pi.object !== "payment_intent" || typeof pi.id !== "string" || !PAYMENT_INTENT_ID_RE.test(pi.id)) {
    return json(400, errorBody("invalid_payload", "payment_intent.succeeded without a PaymentIntent."));
  }
  if (pi.metadata?.product !== PRODUCT_ID) return ack({ ignored: "not a Copperwick payment" });
  await syncMockStatus(app, cfg.mode, pi);

  const purchase = purchaseFromIntent(pi);
  if (!purchase) {
    // Only possible for a PaymentIntent made outside /api/checkout. Non-2xx makes Stripe retry and
    // flag the failure on the dashboard, which is what we want: someone paid and needs a key.
    app.log("error", "webhook.unusable_payment_intent", { eventId: event.id, paymentIntentId: pi.id });
    return json(422, errorBody("cannot_issue", "The PaymentIntent has no usable customer email."));
  }
  const { record } = await issueLicense(app, cfg, purchase);
  if (record.refund?.status === "full") {
    // The refund was processed before this event (Stripe doesn't order retries): don't send a key.
    app.log("info", "license.not_emailed_refunded", { licenseId: record.licenseId });
  } else if (!record.emailedAt) {
    const message = purchaseEmail(forEmail(record), { siteUrl: cfg.site.siteUrl, recoverUrl: cfg.site.recoverUrl, refundDays: cfg.refundDays });
    // A send failure throws → 500 → Stripe retries the event later, and the retry sends the email.
    await app.mailer(cfg.mail, cfg.mode).send({ to: record.email, ...message, kind: "purchase", idempotencyKey: `purchase-${record.licenseId}` });
    await app.store().markEmailed(record.licenseId, new Date(app.now()).toISOString());
    app.log("info", "license.emailed", { licenseId: record.licenseId });
  }
  return ack();
}

async function onChargeRefunded(app: App, cfg: LoadedConfig<"stripe">, event: StripeEvent): Promise<Response> {
  const charge = event.data.object;
  const piRef = charge.payment_intent;
  const paymentIntentId = typeof piRef === "string" ? piRef : typeof piRef === "object" && piRef !== null ? (piRef as { id?: unknown }).id : undefined;
  if (typeof paymentIntentId !== "string" || !PAYMENT_INTENT_ID_RE.test(paymentIntentId)) return ack({ ignored: "charge without a PaymentIntent" });
  const store = app.store();
  const record = await store.getByPaymentIntent(paymentIntentId);
  // No license yet can mean the refund simply arrived first (Stripe doesn't order retries), so keep
  // it as long as the payment is a Copperwick one; issuance picks it up.
  if (!record && !(await isCopperwickPayment(app, cfg, paymentIntentId))) return ack({ ignored: "not a Copperwick payment" });

  const amount = typeof charge.amount === "number" ? charge.amount : (record?.amountCents ?? 0);
  const refunded = typeof charge.amount_refunded === "number" ? charge.amount_refunded : 0;
  const full = charge.refunded === true || (amount > 0 && refunded >= amount);
  if (refunded <= 0 && !full) return ack({ ignored: "nothing refunded" });
  // Events can arrive out of order; never let an older, smaller refund overwrite a newer one.
  const previous = record ? record.refund : await store.getRefund(paymentIntentId);
  if (previous && previous.amountRefundedCents >= refunded && (previous.status === "full" || !full)) return ack();
  const refund: RefundInfo = {
    status: full ? "full" : "partial",
    amountRefundedCents: refunded,
    chargeId: typeof charge.id === "string" ? charge.id : "",
    updatedAt: new Date(app.now()).toISOString(),
  };
  await store.setRefund(paymentIntentId, refund);
  // Keys verify offline, so a refunded key keeps working in the app; this record is for support.
  app.log("info", "license.refunded", { licenseId: record?.licenseId ?? null, paymentIntentId, status: refund.status });
  return ack();
}

/** Whether a PaymentIntent we hold no license for is a Copperwick purchase. */
async function isCopperwickPayment(app: App, cfg: LoadedConfig<"stripe">, paymentIntentId: string): Promise<boolean> {
  if (cfg.mode === "mock") return (await app.store().getMockPaymentIntent(paymentIntentId)) !== null;
  // A Stripe failure throws → 500 → Stripe retries the event later.
  const pi = await new StripeClient({ ...cfg.stripe, fetch: app.fetch }).retrievePaymentIntent(paymentIntentId);
  return pi?.metadata?.product === PRODUCT_ID;
}

// ---------------------------------------------------------------------------------------------
// POST /api/mock/complete (MOCK_PAYMENTS=1 only)

const MOCK_OUTCOMES = {
  succeeded: { type: "payment_intent.succeeded", status: "succeeded" },
  processing: { type: "payment_intent.processing", status: "processing" },
  failed: { type: "payment_intent.payment_failed", status: "requires_payment_method" },
  canceled: { type: "payment_intent.canceled", status: "canceled" },
} as const;

async function postMockComplete(app: App, request: Request): Promise<Response> {
  const body = await readJsonObject(request, JSON_BODY_LIMIT);
  const paymentIntentId = body.paymentIntentId;
  const outcomeName = body.outcome ?? "succeeded";
  if (typeof outcomeName !== "string" || !Object.hasOwn(MOCK_OUTCOMES, outcomeName)) {
    throw new HttpError(400, "invalid_request", `outcome must be one of ${Object.keys(MOCK_OUTCOMES).join(", ")}.`);
  }
  const outcome = MOCK_OUTCOMES[outcomeName as keyof typeof MOCK_OUTCOMES];
  if (typeof paymentIntentId !== "string" || !PAYMENT_INTENT_ID_RE.test(paymentIntentId)) return NOT_FOUND();

  const cfg = loadConfig(app.env, ["stripe", "webhookSecret"]); // "stripe": enforces the localhost-only guard
  const mock = await app.store().getMockPaymentIntent(paymentIntentId);
  if (!mock) return NOT_FOUND();

  const now = Math.floor(app.now() / 1000);
  const metadata: Record<string, string> = { product: PRODUCT_ID, email: mock.email, major: String(MAJOR_VERSION) };
  if (mock.name) metadata.name = mock.name;
  const event = {
    id: `evt_mock${randomString(24)}`,
    object: "event",
    api_version: null,
    created: now,
    livemode: false,
    pending_webhooks: 1,
    request: { id: null, idempotency_key: null },
    type: outcome.type,
    data: {
      object: {
        id: mock.id,
        object: "payment_intent",
        amount: mock.amountCents,
        amount_received: outcome.status === "succeeded" ? mock.amountCents : 0,
        currency: mock.currency,
        status: outcome.status,
        created: mock.createdAt,
        livemode: false,
        metadata,
        receipt_email: mock.email,
        last_payment_error:
          outcomeName === "failed" ? { type: "card_error", code: "card_declined", decline_code: "generic_decline", message: "Your card was declined." } : null,
      },
    },
  };
  // Sign exactly as Stripe does and go through the webhook path, signature check included.
  const raw = utf8(JSON.stringify(event));
  const response = await processWebhook(app, raw, await signStripePayload(cfg.webhookSecret, raw, now));
  if (response.status !== 200) return response;
  app.log("info", "mock.completed", { paymentIntentId, outcome: outcomeName });
  return json(200, { ok: true });
}

// ---------------------------------------------------------------------------------------------
// POST /api/recover

async function postRecover(app: App, request: Request): Promise<Response> {
  const body = await readJsonObject(request, JSON_BODY_LIMIT);
  const cfg = loadConfig(app.env, ["mail", "site"]);
  const store = app.store();
  const email = normalizeEmail(body.email);
  // Always 202, and all the work happens after the response, so neither the status nor the timing
  // says whether the address has licenses or was rate limited.
  if (email) {
    app.ctx.waitUntil(
      recover(app, cfg, store, email).catch((err: unknown) => app.log("error", "recover.failed", { error: errorMessage(err) })),
    );
  }
  return json(202, { ok: true });
}

async function recover(app: App, cfg: LoadedConfig<"mail" | "site">, store: LicenseStore, email: string): Promise<void> {
  const now = app.now();
  if (app.clientIp) {
    const ipOk = await store.rateLimit(`recover:ip:${await sha256Hex(app.clientIp)}`, RECOVER_LIMIT_PER_IP, HOUR, now);
    if (!ipOk) return app.log("warn", "recover.rate_limited", { scope: "ip" });
  }
  const emailOk = await store.rateLimit(`recover:email:${await sha256Hex(email.toLowerCase())}`, RECOVER_LIMIT_PER_EMAIL, HOUR, now);
  if (!emailOk) return app.log("warn", "recover.rate_limited", { scope: "email" });

  // Only this deployment's mode (a test-mode key doesn't belong in a live customer's inbox), and
  // nothing fully refunded.
  const licenses = (await store.listByEmail(email)).filter((l) => l.mode === cfg.mode && l.refund?.status !== "full");
  if (licenses.length === 0) return app.log("info", "recover.no_licenses", {});
  const message = recoveryEmail(licenses.map(forEmail), { siteUrl: cfg.site.siteUrl, recoverUrl: cfg.site.recoverUrl, refundDays: cfg.refundDays });
  await app.mailer(cfg.mail, cfg.mode).send({
    to: licenses[licenses.length - 1]!.email,
    ...message,
    kind: "recovery",
    idempotencyKey: `recovery-${randomString(24)}`,
  });
  app.log("info", "recover.sent", { licenses: licenses.map((l) => l.licenseId) });
}

