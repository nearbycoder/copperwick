# Copperwick payments and licensing

How a Copperwick purchase works end to end, how to configure and deploy the license service, and
how to support customers afterwards. The service lives in [`service/`](service/); the key format is
specified in [`docs/LICENSE_FORMAT.md`](docs/LICENSE_FORMAT.md).

**Price:** one-time purchase, USD. $39 launch price (`PRICE_CENTS=3900`), $59 regular
(`REGULAR_PRICE_CENTS=5900`, shown struck through). 14-day refund policy. A license unlocks every
1.x release.

> Steps that need an account or a decision only the owner can make are marked **[Owner]**.
> Nothing in this repository creates accounts, takes real payments or deploys anything by itself.

---

## 1. How a purchase flows

```
 Buy page (site)                   License service (Cloudflare Worker)            Stripe
 ───────────────                   ───────────────────────────────────            ──────
 GET  /api/config  ──────────────▶ price, mode, publishable key
 POST /api/checkout {email,name} ─▶ create PaymentIntent (fetch + form) ───────▶ PaymentIntent
                   ◀─ clientSecret                                               amount, receipt_email,
                                                                                 metadata{product,email,name,major}
 Payment Element: stripe.confirmPayment(clientSecret, return_url = success page) ─▶ card / wallet / Link
                                                                                     │
                                   POST /api/webhook  ◀── payment_intent.succeeded ──┘ (signed)
                                   verify Stripe-Signature
                                   issue key: Ed25519 over the payload JSON → KV
                                   email the key (Resend / Postmark / webhook)
 Success page (return_url):
 GET /api/license?payment_intent=…&payment_intent_client_secret=…   (poll every 2 s)
                   ◀─ {"status":"ready","key":"CW1-…","activationLink":"copperwick://activate?key=…"}
 "Activate" button / emailed link → copperwick://activate?key=…
 Copperwick app → verifies the signature offline with the public key built into the release
```

- The **webhook** is the source of truth: it issues the license, stores it and emails it.
- The **success page** gets the key without waiting for the webhook: `/api/license` asks Stripe
  for the PaymentIntent (checking the client secret), and if it has succeeded issues the license
  itself. Both paths use the same get-or-create, and every byte of a key is derived from the
  PaymentIntent (id = HMAC of the PaymentIntent id, issue date = its creation date), so the race
  between webhook and page always produces one identical key.
- **Keys verify offline.** The app never calls the service. That's what makes Copperwick
  private, and it means a key can't be revoked after a refund (see §8).
- `charge.refunded` marks the stored license as refunded, for support records.
- Lost keys: `POST /api/recover {email}` emails every (not fully refunded) license for that
  address.

### The pieces

| Piece | Where | Notes |
| --- | --- | --- |
| Buy page + success page | the marketing site (`site/`) | Stripe.js Payment Element; talks to the API below |
| License service | `service/` (Cloudflare Worker) | TypeScript, web APIs only (`fetch`, Web Crypto) |
| License storage | Cloudflare KV namespace `LICENSES` | records by PaymentIntent, by license id, by email |
| Email | Resend, Postmark, or any HTTPS webhook | key + activation link + refund + recovery info |
| Key format | `docs/LICENSE_FORMAT.md` | `CW1-<base64url(payload)>.<base64url(Ed25519 sig)>` |
| Verifier | `crates/cw-license` (in the app) | trusts the public keys in `CW_LICENSE_PUBKEYS` |

---

## 2. HTTP API

All JSON. CORS for the origins in `ALLOWED_ORIGINS` (preflight handled). Responses are
`Cache-Control: no-store`.

```
GET  /api/health   → 200 {"ok":true}
GET  /api/config   → 200 {"mode":"mock"|"test"|"live","publishableKey":"pk_test_…"|null,"currency":"usd",
                          "launchPriceCents":3900,"regularPriceCents":5900,"refundDays":14,
                          "product":"Copperwick","majorVersion":1}
POST /api/checkout {"email":"ada@example.com","name":"Ada Lovelace"(optional)}
     → 200 {"paymentIntentId":"pi_…","clientSecret":"pi_…_secret_…","amountCents":3900,"currency":"usd","mode":"…"}
     → 400 {"error":"invalid_email","message":"…"}
GET  /api/license?payment_intent=pi_…&payment_intent_client_secret=…
     → 200 {"status":"ready","key":"CW1-…","activationLink":"copperwick://activate?key=…","email":"…","licenseId":"lic_…"}
     → 200 {"status":"processing"}            (not finished yet; the page polls every 2 s)
     → 402 {"status":"failed","message":"…"}
     → 404 {"error":"not_found"}              (unknown PaymentIntent or wrong client secret: identical)
POST /api/recover  {"email":"…"} → 202 {"ok":true} always (rate-limited 3/hour per email, 10/hour per IP)
POST /api/webhook  Stripe webhook endpoint (raw body, Stripe-Signature verified)
POST /api/mock/complete {"paymentIntentId":"pi_…"} → 200 {"ok":true}   (only when MOCK_PAYMENTS=1; 404 otherwise)
```

Details the buy page should know:

- `publishableKey` is `null` in mock mode. Mock PaymentIntents can't be confirmed by Stripe.js, so
  in mock mode the page shows its own "Pay (simulated)" button that calls `/api/mock/complete`
  and then goes to the success page. `/api/mock/complete` also accepts an optional
  `"outcome": "succeeded" | "failed" | "processing" | "canceled"` (default `succeeded`) for
  testing the page's other states.
- Status mapping for `/api/license`: `succeeded` → ready; `processing`, `requires_action`,
  `requires_confirmation`, and `requires_payment_method` with no failed attempt → processing;
  `requires_payment_method` after a failed attempt (e.g. a decline after a redirect) and
  `canceled` → 402 with a customer-facing message. Stop polling after a few minutes and say the
  key will arrive by email (bank-debit methods can take days to clear).
- `/api/recover` answers 202 before doing any work, whether or not the address has licenses, is
  invalid, or is rate limited. Nothing in the response or its timing reveals anything.
- Other errors use the same shape `{"error": code, "message": text}`: `invalid_name` (400, name
  over 100 characters or containing control characters), `invalid_json` (400),
  `unsupported_media_type` (415, send `Content-Type: application/json`), `payload_too_large`
  (413, bodies over 8 KB), `origin_not_allowed` (403, a POST from an origin not in
  `ALLOWED_ORIGINS`), `method_not_allowed` (405, no message), `payment_provider_error` (502, Stripe
  unreachable; retry), `server_misconfigured` (500, names the variable that's wrong, never its
  value), `internal_error` (500).

---

## 3. Configuration

Plain variables go in `service/wrangler.toml` `[vars]`. **Secrets** go in with
`npx wrangler secret put NAME` and never into a file.

| Variable | Secret? | Required | Example / default | What it does |
| --- | --- | --- | --- | --- |
| `STRIPE_SECRET_KEY` | **secret** | yes (unless mock) | `sk_test_…` / `sk_live_…` (or `rk_…`) | Calls Stripe. Its prefix sets the mode: `test` or `live`. |
| `STRIPE_PUBLISHABLE_KEY` | no | yes (test/live) | `pk_test_…` | Returned by `/api/config` for Stripe.js. Must match the secret key's mode. |
| `STRIPE_WEBHOOK_SECRET` | **secret** | yes | `whsec_…` | Verifies `Stripe-Signature`. Each webhook endpoint (test, live) has its own. |
| `STRIPE_API_BASE` | no | no | `https://api.stripe.com` | `http://localhost:4611` for stripe-mock. |
| `STRIPE_API_VERSION` | no | no | unset | Optional `Stripe-Version` pin. Unset = the account's default (the service only reads long-stable fields). |
| `LICENSE_SIGNING_KEY` | **secret** | yes | 43-char base64url seed | Ed25519 seed that signs keys (§5). Live mode refuses the public test seed. |
| `LICENSE_PUBLIC_KEY` | no | recommended | 43-char base64url | If set, the service refuses to sign unless `LICENSE_SIGNING_KEY` matches it. |
| `LICENSE_ID_SALT` | **secret** | yes | 32+ random chars | Keys the HMAC that derives `lic_…` ids from PaymentIntent ids. Set once. |
| `PRICE_CENTS` | no | no | `3900` | Amount charged (USD cents). |
| `REGULAR_PRICE_CENTS` | no | no | `5900` | Price shown struck through. Must be ≥ `PRICE_CENTS`. |
| `ALLOWED_ORIGINS` | no | yes for browsers | `https://nearbycoder.github.io` | Comma-separated origins (scheme + host [+ port], no path). `*` allows any. |
| `SITE_URL` | no | yes | `https://nearbycoder.github.io/copperwick-site` | Linked from emails. https in live mode. |
| `RECOVER_URL` | no | no | `SITE_URL/recover/` | The "lost your key?" page linked from the purchase email. |
| `MOCK_PAYMENTS` | no | no | unset | `1` = mock mode (local development only; refuses a live key and any non-localhost `STRIPE_API_BASE`). Never set in production. |
| `EMAIL_PROVIDER` | no | live: not `console` | `console` | `console` (logs; refused in live mode), `resend`, `postmark`, `webhook`. |
| `EMAIL_FROM` | no | resend/postmark | `Copperwick <licenses@example.com>` | Sender; must be verified with the provider. |
| `EMAIL_REPLY_TO` | no | recommended | `support@example.com` | Where "reply for a refund" lands. Use a monitored inbox. |
| `RESEND_API_KEY` | **secret** | resend | `re_…` | Resend API key (sending access). |
| `POSTMARK_TOKEN` | **secret** | postmark | Server API token | Postmark server token. |
| `EMAIL_WEBHOOK_URL` | no | webhook | `https://…` | Receives each email as JSON (§6). |
| `EMAIL_WEBHOOK_SECRET` | **secret** | no | random | Sent as `Authorization: Bearer …` to `EMAIL_WEBHOOK_URL`. |
| `LICENSES` | binding | yes | KV namespace | License records, rate-limit counters, mock PaymentIntents. |

Configuration is validated on every request path for what that path needs; a problem is a 500
`server_misconfigured` that names the variable (never its value) and is logged as
`config.invalid`. `/api/checkout` checks everything fulfilment needs (signing key and its
`LICENSE_PUBLIC_KEY` match, salt, webhook secret, email, site URL, KV binding) before it creates a
PaymentIntent, so nobody is charged for a key the service couldn't issue or deliver.

---

## 4. Stripe setup

### 4.1 Account and catalog **[Owner: Stripe account]**

1. Create a Stripe account. Test mode works immediately; live payments need the account
   activated (business details, bank account, identity).
2. **Settings → Business → Public details:** business name, support email, statement descriptor
   (e.g. `COPPERWICK`, which is what appears on card statements).
3. **Product catalog → Add product:** name **Copperwick**, a short description and the app icon,
   one-time Price **$59.00 USD** (the list price). The service charges `PRICE_CENTS` directly on
   each PaymentIntent (the $39 launch price), so it never references this Price. The Product keeps
   your catalog, reports and any later Payment Links or coupons consistent. Payments are
   identifiable by description `Copperwick 1.x license` and metadata `product=copperwick`.
4. **Settings → Customer emails:** turn on *Successful payments* so Stripe also sends its own
   receipt (live mode only) to `receipt_email`. **Settings → Branding:** icon and colors for
   receipts and the payment sheet.

### 4.2 API keys **[Owner]**

**Developers → API keys.** Copy the publishable key into `STRIPE_PUBLISHABLE_KEY` in
`wrangler.toml` and put the secret key in with `npx wrangler secret put STRIPE_SECRET_KEY`.

Optional hardening: a *restricted key* (`rk_…`) with **PaymentIntents: Write** and nothing else.
The service creates and retrieves PaymentIntents and compares their `client_secret`. Run one
test-mode purchase end to end after switching to a restricted key.

### 4.3 Payment methods and the Payment Element **[Owner]**

- **Settings → Payment methods:** the service creates PaymentIntents with
  `automatic_payment_methods[enabled]=true`, so this page decides what the Payment Element
  offers. Recommended: Cards, Apple Pay, Google Pay, Link. Methods that settle later (bank
  debits and the like) work, but the success page then shows "processing" and the key arrives by
  email when the payment clears.
- **Settings → Payment methods → Payment method domains:** add the domain that serves the buy
  page (needed for wallets). **Apple Pay** additionally requires the file
  `/.well-known/apple-developer-merchantid-domain-association` at the root of that domain. A
  GitHub Pages *project* site (`nearbycoder.github.io/copperwick-site`) can't serve the domain
  root, so Apple Pay needs either a custom domain for the site or the file committed to the
  `nearbycoder.github.io` user-site repository. Cards, Google Pay and Link work without it.
- **Appearance** is set in the site's Stripe.js code (`elements({ appearance: { theme: "flat",
  variables: { colorPrimary: "#b5652b", borderRadius: "8px", fontFamily: … } } })`), not here.
  Use `layout: "tabs"` or `"accordion"` to taste. Set `return_url` to the success page; Stripe
  appends `payment_intent` and `payment_intent_client_secret`, exactly what `/api/license` takes.
- **Radar:** the defaults are fine. For digital goods, consider the rule *Request 3D Secure if
  3D Secure is supported for card*.

### 4.4 Webhook endpoint **[Owner]**

**Developers → Webhooks → Add endpoint**

- URL: `https://copperwick-license.<your-subdomain>.workers.dev/api/webhook` (or your custom
  domain + `/api/webhook`).
- Events: exactly **`payment_intent.succeeded`** and **`charge.refunded`**. (Anything else is
  acknowledged with 200 and ignored.)
- API version: the account default is fine.
- Copy the endpoint's **signing secret** (`whsec_…`) → `npx wrangler secret put STRIPE_WEBHOOK_SECRET`.

Signature checking follows Stripe's scheme: HMAC-SHA256 over `${t}.${rawBody}` with the endpoint
secret, constant-time comparison, any matching `v1` accepted (so rolling the secret in the
dashboard works), timestamps more than 300 s away rejected. Handling is idempotent, so Stripe's
retries and the dashboard's **Resend** button are always safe. If sending the email fails, the
webhook answers 500 and Stripe retries (for up to three days in live mode); the license itself is
already stored and the success page shows it.

### 4.5 Test mode, then live **[Owner]**

Test mode (`sk_test_…`, `pk_test_…`, a test-mode webhook endpoint):

1. Deploy (§7) with test keys and, as the signing key, the **staging** seed
   (`.secrets/staging_license_signing.key`). Pre-release app builds (made without
   `CW_LICENSE_PUBKEYS`) trust it, so test purchases activate real pre-release builds.
2. Buy with `4242 4242 4242 4242`, any future expiry, any CVC. Also try `4000 0000 0000 9995`
   (declined) and `4000 0025 0000 3155` (3-D Secure).
3. Check: the success page shows the key, the email arrives, the activation link opens the app,
   and the webhook shows 200 in the dashboard. Refund it from the dashboard and check the log line
   `license.refunded`.

Going live (each live value is separate from its test counterpart):

1. Activate the Stripe account.
2. Create the **live** webhook endpoint (same URL and events). It has its own `whsec_…`.
3. Generate the **production** license keypair (§5) and build the release app with its public key.
4. Swap the values:
   ```sh
   cd service
   npx wrangler secret put STRIPE_SECRET_KEY        # sk_live_…
   npx wrangler secret put STRIPE_WEBHOOK_SECRET    # the live endpoint's whsec_…
   npx wrangler secret put LICENSE_SIGNING_KEY      # production seed
   # wrangler.toml: STRIPE_PUBLISHABLE_KEY = "pk_live_…", LICENSE_PUBLIC_KEY = "<production public key>",
   #                EMAIL_PROVIDER = "resend" | "postmark" | "webhook" (console is refused in live mode)
   npm run deploy
   ```
5. `curl https://…/api/config` shows `"mode":"live"`. Buy one copy with your own card, activate the
   release build with it, then refund it.

### 4.6 Stripe Tax (optional) **[Owner decision]**

Not wired in. Selling software to consumers can create sales-tax/VAT obligations (e.g. EU VAT on
digital services from the first sale). Options:

- **Stripe Tax with the Tax API:** register where required (**Settings → Tax**), collect the
  buyer's country/postal code on the buy page, call `POST /v1/tax/calculations` before creating the
  PaymentIntent, charge `amount_total`, and record a tax transaction after
  `payment_intent.succeeded`. That's a change to `/api/checkout` and the webhook handler.
- **Stripe Checkout** (hosted page) with `automatic_tax[enabled]=true` is the lowest-effort way to
  get tax handled by Stripe, at the cost of replacing the embedded Payment Element.
- A **merchant of record** (e.g. Paddle, Lemon Squeezy) handles tax collection and remittance for
  you instead of Stripe.

---

## 5. License signing keys **[Owner machine]**

```sh
cargo run -p cw-keygen -- keypair
# private seed (keep secret): <43 chars>
# public key:                 <43 chars>
```

Run it on a machine you trust. The **seed** signs licenses; anyone who has it can mint valid keys.

- Put the seed into the service and nowhere else online: `cd service && npx wrangler secret put LICENSE_SIGNING_KEY`
  (paste it at the prompt; it never touches shell history or a file).
- Keep an **offline backup** (password manager plus an encrypted USB drive or paper in a safe). If
  the seed is lost you can't issue keys that existing app builds accept without shipping a new
  build with a new public key.
- Put the **public key** in `wrangler.toml` as `LICENSE_PUBLIC_KEY` (a mixed-up secret then fails
  loudly instead of issuing keys the app rejects), and build release apps with
  `CW_LICENSE_PUBKEYS=prod:<public key>`.
- Never commit the seed, paste it into chat or tickets, or set it with `--var`.

**Rotation:** generate a new keypair; ship an app update built with
`CW_LICENSE_PUBKEYS=prod2:<new public key>,prod:<old public key>`; once it's out, switch the
service (`wrangler secret put LICENSE_SIGNING_KEY` with the new seed, `LICENSE_PUBLIC_KEY` to the
new public key). Keep the old public key in the list so every key already sold keeps working. If
a seed **leaks**, rotate and drop the leaked key from the next build. That also invalidates the
honest keys it signed, so those customers need new keys: re-sign each stored record's payload with
the new seed (`cw-keygen mint` with the same id, email and name), update the records and email the
keys. There is no bulk tool for this yet.

Which keys exist (from `docs/LICENSE_FORMAT.md`):

| Key | Seed lives | Trusted by |
| --- | --- | --- |
| Test (`crates/cw-license/testdata/`) | committed, public | debug builds, tests, `--features dev-keys`; the dev server and tests sign with it |
| Staging (`.secrets/`) | maintainer machine | release builds made **without** `CW_LICENSE_PUBKEYS` (use for Stripe test mode) |
| Production | `LICENSE_SIGNING_KEY` secret + offline backup | release builds made with `CW_LICENSE_PUBKEYS=prod:<public key>` |

`LICENSE_ID_SALT`: generate once (`openssl rand -base64 32`) → `npx wrangler secret put LICENSE_ID_SALT`.
License ids are `lic_` + 26 Crockford base32 characters of HMAC-SHA256(salt, PaymentIntent id). Don't
change it casually: existing records are still found by PaymentIntent, but determinism between the
webhook and the success page relies on it being stable.

---

## 6. Email **[Owner: email provider account + a domain you control]**

Sending needs a domain you own with SPF/DKIM records. The GitHub Pages domain can't send email.

The purchase email contains the key, the one-click `copperwick://activate?key=…` link, the
fallback ("open Copperwick, choose *Enter License Key…* in the Help menu or Settings → License, paste the key"), the 14-day refund line
("reply to this email"), and the recovery link. The recovery email lists every non-refunded key for
the address. Set `EMAIL_REPLY_TO` (or make `EMAIL_FROM` a monitored inbox) so refund requests land
somewhere. Some webmail clients don't make custom-scheme links clickable; the pasted-key fallback
covers that.

- **Resend:** add and verify the sending domain (DNS records), create an API key with *Sending
  access*, then `EMAIL_PROVIDER = "resend"`, `EMAIL_FROM = "Copperwick <licenses@your-domain>"`,
  `npx wrangler secret put RESEND_API_KEY`. **Turn click tracking off** for the domain: it rewrites
  links and breaks `copperwick://`. Purchase emails carry an `Idempotency-Key`, so retries don't
  double-send.
- **Postmark:** create a server, verify a sender signature or domain (DKIM + Return-Path), then
  `EMAIL_PROVIDER = "postmark"`, `EMAIL_FROM`, `npx wrangler secret put POSTMARK_TOKEN` (Server API
  token). The service sends on the `outbound` transactional stream with link tracking off.
- **Anything else** (SES, Mailgun, SendGrid via Zapier/n8n/a small function):
  `EMAIL_PROVIDER = "webhook"`, `EMAIL_WEBHOOK_URL = "https://…"`, optionally
  `npx wrangler secret put EMAIL_WEBHOOK_SECRET` (sent as `Authorization: Bearer …`). The service
  POSTs `{"kind":"purchase"|"recovery","from","replyTo","to","subject","text","html","idempotencyKey"}`
  and treats any 2xx as sent, so return 2xx only once the message is accepted.

`console` (the default) sends nothing. In mock mode (local development only) it prints each
email; in test mode it only logs that an email was skipped, so keys never land in kept Workers
logs (the key is still on the success page); in live mode it's refused, so a missing email setup
fails loudly (webhook 500s, which Stripe reports) instead of silently dropping keys.

---

## 7. Deploy to Cloudflare Workers **[Owner: Cloudflare account]**

One-time setup:

```sh
cd service
npm ci
npx wrangler login
npx wrangler kv namespace create LICENSES          # paste the printed id into wrangler.toml
npx wrangler secret put STRIPE_SECRET_KEY
npx wrangler secret put STRIPE_WEBHOOK_SECRET
npx wrangler secret put LICENSE_SIGNING_KEY
npx wrangler secret put LICENSE_ID_SALT
npx wrangler secret put RESEND_API_KEY             # or POSTMARK_TOKEN / EMAIL_WEBHOOK_SECRET
# edit [vars] in wrangler.toml: STRIPE_PUBLISHABLE_KEY, ALLOWED_ORIGINS, SITE_URL,
# LICENSE_PUBLIC_KEY, EMAIL_PROVIDER, EMAIL_FROM, EMAIL_REPLY_TO, prices
```

Every deploy after that is one command:

```sh
npm run deploy                                      # = wrangler deploy
curl -s https://copperwick-license.<your-subdomain>.workers.dev/api/config
```

`npm run build` (`wrangler deploy --dry-run`) bundles without deploying, as a CI check. Logs:
`npx wrangler tail`, or Workers Logs in the dashboard (`observability` is on in `wrangler.toml`).
The service logs one JSON line per event with ids only, never keys, emails or secrets.

Capacity: the free plan allows 100,000 requests/day and 1,000 KV writes/day. A purchase costs
about 4–7 KV writes and a recovery 2, so the free plan covers on the order of 150 sales a day.
The $5/month Workers Paid plan removes that ceiling; switch before a launch spike. Rate limits
are stored in KV and are best-effort under heavy concurrency; for hard limits add a Cloudflare
rate-limiting rule on `/api/recover` and `/api/checkout` in the dashboard.

A custom domain (e.g. `license.<your-domain>`) is a `routes` entry in `wrangler.toml`. Update the
Stripe webhook URL and the site's API base if you add one.

### Running on other hosts

The service is one function, `handleRequest(request, env, ctx, deps)` in `service/src/app.ts`,
using only web-standard APIs. A host needs to supply (1) `env` with the variables above, (2)
`env.LICENSES`: any key-value store wrapped in the four-method `KVNamespaceLike` interface
(`get`, `put` with optional `expirationTtl`, `delete`, `list({prefix, cursor})`), (3) a `ctx` with
`waitUntil(promise)` (used by `/api/recover`), and (4) `deps.clientIp` for the per-IP rate limit
(on Cloudflare it comes from `CF-Connecting-IP`; elsewhere pass the platform's value, because that
header can be spoofed off Cloudflare).

**Deno Deploy** (this adapter has been run locally on Deno 2.9 through the full mock purchase flow):

```ts
import { handleRequest } from "./service/src/app.ts";
import type { KVNamespaceLike } from "./service/src/store.ts";

const kv = await Deno.openKv();
const LICENSES: KVNamespaceLike = {
  async get(key) { return (await kv.get<string>(["cw", key])).value ?? null; },
  async put(key, value, o) { await kv.set(["cw", key], value, o?.expirationTtl ? { expireIn: o.expirationTtl * 1000 } : undefined); },
  async delete(key) { await kv.delete(["cw", key]); },
  async list(o = {}) {
    const prefix = o.prefix ?? "";
    const keys: { name: string }[] = [];
    for await (const e of kv.list<string>({ start: ["cw", prefix], end: ["cw", prefix + "\uffff"] })) keys.push({ name: e.key[1] as string });
    return { keys, list_complete: true };
  },
};
const env = { ...Deno.env.toObject(), LICENSES };
Deno.serve((request, info) =>
  handleRequest(request, env, { waitUntil: (p) => void p }, { clientIp: (info.remoteAddr as Deno.NetAddr).hostname }));
```

**Vercel Edge / Netlify Edge** (sketch, not run): the same three lines of glue. Vercel:
`export default (req: Request) => handleRequest(req, { ...process.env, LICENSES }, { waitUntil }, { clientIp: req.headers.get("x-real-ip") })`
with `waitUntil` from `@vercel/functions` and `export const config = { runtime: "edge" }`. Netlify:
`export default (req: Request, context: Context) => handleRequest(req, { ...Netlify.env.toObject(), LICENSES }, { waitUntil: context.waitUntil }, { clientIp: context.ip })`
with `export const config = { path: "/api/*" }`. For `LICENSES`, wrap a store the platform offers:
Upstash Redis over REST (`GET`, `SET … EX`, `DEL`, `SCAN … MATCH prefix*`, escaping glob characters),
or Netlify Blobs (`get`, `set`, `delete`, `list({ prefix })`; no TTLs, which only means rate-limit
counters linger).

**Node** (self-hosting): `service/node/server.ts` serves the handler over `node:http`. Replace the
dev server's in-memory `MemoryKV` with a persistent store behind the same interface.

---

## 8. Refunds and support

**Refunding** (within 14 days, by policy): Stripe Dashboard → Payments → the payment → Refund.
Stripe sends `charge.refunded`; the service records `{status: "full"|"partial",
amountRefundedCents, chargeId}` for that payment. Keys verify offline, so **a refunded key keeps
working** in the app; revocation would need the app to phone home, which Copperwick deliberately
doesn't. Recovery no longer re-sends fully refunded keys, and if the refund is processed before the
payment event (Stripe doesn't order retries), the purchase email isn't sent at all. Recovery also
only sends keys issued in the deployment's current mode, so test-mode keys left in KV from before
go-live never reach a customer.

**Looking a license up** (add `--remote` for production data; Wrangler 4 defaults to local):

```sh
cd service
npx wrangler kv key list --binding LICENSES --remote --prefix "email:ada@example.com:"   # → email:<addr>:<licenseId>
npx wrangler kv key get  --binding LICENSES --remote "lic:lic_…"                          # the record, incl. the key
npx wrangler kv key get  --binding LICENSES --remote "pi:pi_…"                            # PaymentIntent → licenseId
```

`lic:<licenseId>` holds `licenseId, paymentIntentId, key, email, name, iat, issuedAt, mode,
amountCents, currency` and never changes after issuance. State that changes later lives in its own
keys: `emailed:<licenseId>` (when the purchase email went out) and `refund:<paymentIntentId>`
(`status`, `amountRefundedCents`, `chargeId`; keyed by payment so a refund processed before the
license existed still counts). In Stripe, search payments for the customer's email; the
PaymentIntent's metadata has `product=copperwick`, `email`, `name`.

| Situation | What to do |
| --- | --- |
| "I lost my key" | Point them to the recovery page (`RECOVER_URL`), or `curl -X POST https://…/api/recover -H 'Content-Type: application/json' -d '{"email":"…"}'` (same rate limits). |
| Email never arrived | Stripe → Developers → Webhooks → the endpoint: was `payment_intent.succeeded` answered 200? If not, fix the cause (often email config, see the `config.invalid` log line) and click **Resend**: safe, issuance and email are idempotent. Otherwise check the provider's logs and spam. |
| No longer has access to that inbox | Confirm the purchase another way (Stripe receipt number, card brand + last 4, date), then send them the key from the KV record. |
| Typo in the email at purchase | The key works anyway; the email is only shown as "Licensed to …". Send the key from the KV record to the right address. If they want the name/email corrected, mint a corrected key with `cargo run -p cw-keygen -- mint --seed-file <prod seed file> --email … --name … --id <same lic_ id>` on the offline machine (it isn't stored in KV, so recovery won't send it). |
| Bought twice by mistake | Refund one in Stripe; both keys keep working (offline). |
| Dispute / chargeback | Respond in the Stripe dashboard with the receipt and the delivery evidence (`issuedAt`, `emailedAt`). Keys can't be revoked. |
| Webhook endpoint failing | Stripe emails the account owner. Check `npx wrangler tail`, fix, then **Resend** failed events. |

---

## 9. Local development and testing

Everything below runs on your machine with no accounts and only uses ports 4610–4619.

```sh
cd service
npm ci
npm run dev            # http://localhost:4610: mock payments, in-memory store, emails printed,
                       # starts stripe-mock on :4611/:4612 if needed, CORS for http://localhost:4620
npm test               # typecheck + 145 tests (unit + integration with stripe-mock and the Rust verifier)
npm run e2e:smoke      # checkout → mock payment → license over HTTP; prints the activation link
```

- **stripe-mock:** `npm run stripe-mock` downloads stripe-mock v0.206.0 for your platform from
  GitHub, checks its SHA-256 against the release's checksums file (itself pinned by hash in
  `scripts/stripe-mock.ts`), unpacks it to `service/.bin/` (gitignored), and runs it with
  `-http-port 4611 -https-port 4612`. stripe-mock validates every request against Stripe's OpenAPI
  spec but is stateless (fixed client secret, no memory of PaymentIntents), so in mock mode the
  service keeps its own PaymentIntent records and mints real-looking client secrets.
- **Mock mode** (`MOCK_PAYMENTS=1`): `/api/checkout` still creates the PaymentIntent through the
  Stripe API (stripe-mock), and `/api/mock/complete` fabricates a `payment_intent.succeeded`
  event, signs it with `STRIPE_WEBHOOK_SECRET` exactly as Stripe does, and dispatches it through
  the webhook code path, signature check included. Keys are signed with the public test seed, so
  debug builds and `--features dev-keys` builds of the app accept them.
- **Driving the app:** `LINK=$(npm run -s e2e:smoke) && open "$LINK"` (macOS). `--verify` also runs
  `cargo run -p cw-keygen -- verify`, `--json` prints key/link/id, `--keep` leaves the dev server up,
  `--email`/`--name` set the purchaser.
- **The whole purchase, end to end:** from the repo root,
  `node scripts/e2e-purchase.mjs --app dist/macos/Copperwick.app` builds the site against this
  service, buys in headless Chrome (buy page → mock payment → success page), checks the key with the
  Rust verifier, starts the packaged app with a throwaway data folder, hands it the page's
  `copperwick://activate` link through macOS, and checks the app stored the license. The service signs
  with `.secrets/staging_license_signing.key` when present, so release builds accept the key.
- **Fabricated webhooks:** sign `${timestamp}.${body}` with HMAC-SHA256 and the webhook secret
  (`t=<timestamp>,v1=<hex>`); see `stripeSignatureHeader` in `service/test/helpers.ts`. For the
  dev server, the secret is `whsec_copperwick_local_development_only`.
- **Under workerd** (Cloudflare's runtime, still local): `cp .dev.vars.example .dev.vars`,
  `npm run stripe-mock &`, `npx wrangler dev --port 4613 --inspector-port 4614`, then
  `npm run e2e:smoke -- --base http://localhost:4613 --verify`.
- **Against Stripe test mode locally** **[Owner: Stripe test keys + Stripe CLI login]**:
  `stripe listen --forward-to localhost:4610/api/webhook --events payment_intent.succeeded,charge.refunded`
  prints a `whsec_…`; then
  `MOCK_PAYMENTS=0 STRIPE_SECRET_KEY=sk_test_… STRIPE_PUBLISHABLE_KEY=pk_test_… STRIPE_API_BASE=https://api.stripe.com STRIPE_WEBHOOK_SECRET=whsec_… npm run dev`
  and buy through the site's dev server with test cards. (`stripe trigger payment_intent.succeeded`
  sends events without Copperwick metadata, which the service correctly ignores.)

What the tests cover: every vector in `crates/cw-license/testdata/vectors.json` signs to the exact
key and activation link; keys issued by the service verify with the Rust verifier (and a tampered
one doesn't); webhook signatures (valid, tampered body, wrong secret, expired and future
timestamps, several `v1` values, malformed headers); configuration and mode rules; input
validation and size limits; CORS; rate limits (per email, per IP, sliding window); idempotent
issuance (duplicate deliveries, webhook vs. success page racing, separate KV replicas);
refunds; email failures and retries; the email providers' request formats (with a fake `fetch`,
nothing is sent); and the full flow over HTTP against stripe-mock.
