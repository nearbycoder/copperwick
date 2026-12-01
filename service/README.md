# Copperwick license service

Checkout and license issuance for Copperwick: creates Stripe PaymentIntents, verifies Stripe
webhooks, signs Ed25519 license keys (`docs/LICENSE_FORMAT.md`), stores them in KV and emails them.
One host-agnostic `fetch` handler in TypeScript using only web-standard APIs (`fetch`, `Request`,
`Response`, `URL`, Web Crypto). Runs unmodified on Cloudflare Workers; checked locally on workerd
(`wrangler dev`), Node and Deno.

Owner setup, Stripe configuration, every variable, deployment and the support playbook:
**[`../PAYMENTS.md`](../PAYMENTS.md)**.

## Quick start (no accounts needed)

```sh
npm ci
npm run dev            # http://localhost:4610 · mock payments · stripe-mock on :4611/:4612 · emails printed
npm test               # typecheck + unit + integration (stripe-mock + the Rust verifier)
npm run e2e:smoke      # buy → mock-complete → license over HTTP; stdout = the activation link
```

Ports: dev server 4610, stripe-mock 4611 (HTTP) / 4612 (HTTPS), integration test 4615. `wrangler dev`
examples use 4613/4614. Node ≥ 22.18 (runs the TypeScript directly), and Rust for the verifier check
(`CW_SKIP_RUST_VERIFY=1` skips it).

| Script | What it does |
| --- | --- |
| `npm run dev` | Node adapter on :4610 with an in-memory store, console mailer, `MOCK_PAYMENTS=1`, the public test signing key, CORS for `http://localhost:4620`. Starts stripe-mock if it isn't running. Shell variables override the defaults. `--no-stripe-mock`, `--port N`. |
| `npm run stripe-mock` | Downloads stripe-mock v0.206.0, verifies SHA-256, runs `-http-port 4611 -https-port 4612`. |
| `npm test` | `tsc` for both projects, then every test in `test/`. |
| `npm run e2e:smoke` | `--verify` (Rust check), `--json`, `--keep`, `--email`, `--name`, `--base URL` (e.g. `wrangler dev`). |
| `npm run build` | `wrangler deploy --dry-run --outdir dist`: bundles for Workers without deploying. |
| `npm run deploy` | `wrangler deploy` (after the one-time setup in PAYMENTS.md §7). |

## API

```
GET  /api/health          → 200 {"ok":true}
GET  /api/config          → 200 {"mode","publishableKey","currency","launchPriceCents","regularPriceCents","refundDays","product","majorVersion"}
POST /api/checkout        {"email","name"?} → 200 {"paymentIntentId","clientSecret","amountCents","currency","mode"} | 400 invalid_email
GET  /api/license?payment_intent=…&payment_intent_client_secret=…
                          → 200 {"status":"ready","key","activationLink","email","licenseId"} | 200 {"status":"processing"}
                            | 402 {"status":"failed","message"} | 404 {"error":"not_found"}
POST /api/recover         {"email"} → 202 {"ok":true} (always; 3/hour per email, 10/hour per IP)
POST /api/webhook         Stripe events (payment_intent.succeeded, charge.refunded), Stripe-Signature verified
POST /api/mock/complete   {"paymentIntentId","outcome"?} → 200 {"ok":true}   (MOCK_PAYMENTS=1 only, else 404)
```

Full contract and error codes: PAYMENTS.md §2.

## Layout

```
src/
  index.ts             Workers entry: export default { fetch(request, env, ctx) }
  app.ts               router + handlers (checkout, license, webhook, recover, mock)
  config.ts            env parsing/validation, mode (mock | test | live)
  license.ts           key signing (Ed25519, Web Crypto), payload serialisation, license ids
  stripe.ts            minimal Stripe REST client (fetch + form encoding, idempotency, retries)
  stripe-signature.ts  Stripe-Signature verify/sign (HMAC-SHA256, constant time, 300 s tolerance)
  store.ts             LicenseStore over KV (Cloudflare KV binding or MemoryKV), rate limits
  mailer.ts            console / resend / postmark / webhook
  emails.ts            purchase + recovery templates (text + HTML)
  http.ts, validate.ts, encoding.ts, log.ts
node/server.ts         Node adapter (dev server, e2e, self-hosting template)
scripts/               dev.ts, stripe-mock.ts, e2e-smoke.ts
test/unit/             signatures, license vectors, config, validation, HTTP/CORS, flows, Stripe mode, mailers, store
test/integration/      stripe-mock + HTTP + signed webhooks + `cargo run -p cw-keygen -- verify`
wrangler.toml          Workers config (KV binding placeholder, vars; no secrets)
```

No Stripe SDK: the service needs two Stripe calls (create and retrieve a PaymentIntent), which are
a few lines with `fetch` and form encoding. That keeps the bundle small (~18 KB gzipped), keeps it
host-agnostic, and lets the exact same request code run against stripe-mock in tests.
