// End to end over real HTTP: stripe-mock on :4611 (started if it isn't running), the service on
// :4615 through the Node adapter, Stripe-signed webhook events fabricated here, and every issued
// key checked by the Rust verifier the app uses (`cargo run -p cw-keygen -- verify`).
//
// Set CW_SKIP_RUST_VERIFY=1 to skip the cargo step on machines without Rust.

import assert from "node:assert/strict";
import { execFile } from "node:child_process";
import { after, before, describe, test } from "node:test";
import { type RunningServer, startServer } from "../../node/server.ts";
import { ensureStripeMock, type RunningStripeMock } from "../../scripts/stripe-mock.ts";
import { silentLogger } from "../../src/log.ts";
import { KvLicenseStore, MemoryKV } from "../../src/store.ts";
import { baseEnv, CapturingMailer, chargeRefundedEvent, REPO_ROOT, SITE, stripeSignatureHeader, succeededEvent, WEBHOOK_SECRET } from "../helpers.ts";

const PORT = 4615;
const BASE = `http://localhost:${PORT}`;
const SKIP_RUST = process.env.CW_SKIP_RUST_VERIFY === "1";

function rustVerify(key: string): Promise<{ code: number; stdout: string; stderr: string }> {
  return new Promise((resolve, reject) => {
    execFile(
      "cargo",
      ["run", "-q", "-p", "cw-keygen", "--", "verify", key],
      { cwd: REPO_ROOT, timeout: 15 * 60_000, maxBuffer: 32 * 1024 * 1024 },
      (err, stdout, stderr) => {
        if (err && (err as NodeJS.ErrnoException).code === "ENOENT") {
          reject(new Error("cargo is not installed: install Rust, or set CW_SKIP_RUST_VERIFY=1 to skip this check"));
          return;
        }
        const code = err ? (typeof err.code === "number" ? err.code : 1) : 0;
        resolve({ code, stdout, stderr });
      },
    );
  });
}

interface ApiResult {
  status: number;
  headers: Headers;
  body: any;
}

async function api(method: string, path: string, body?: unknown, headers: Record<string, string> = {}): Promise<ApiResult> {
  const merged: Record<string, string> = { Origin: SITE, ...headers };
  if (merged.Origin === "") delete merged.Origin; // server-to-server calls (Stripe) send no Origin
  const init: RequestInit = { method, headers: merged };
  if (body !== undefined) {
    init.body = typeof body === "string" ? body : JSON.stringify(body);
    merged["Content-Type"] ??= "application/json";
  }
  const res = await fetch(`${BASE}${path}`, init);
  const text = await res.text();
  return { status: res.status, headers: res.headers, body: text ? JSON.parse(text) : null };
}

const licensePath = (pi: string, secret: string) => `/api/license?payment_intent=${encodeURIComponent(pi)}&payment_intent_client_secret=${encodeURIComponent(secret)}`;

describe("end to end: stripe-mock + HTTP + signed webhooks + Rust verifier", { concurrency: 1 }, () => {
  let stripeMock: RunningStripeMock | undefined;
  let server: RunningServer | undefined;
  const mailer = new CapturingMailer();
  const kv = new MemoryKV();

  let pi1 = "";
  let secret1 = "";
  let key1 = "";
  let licenseId1 = "";
  let signedEvent: { raw: string; signature: string } | undefined;
  let pi2 = "";
  let key2 = "";

  before(async () => {
    stripeMock = await ensureStripeMock({ quiet: true, log: () => {} });
    server = await startServer({ port: PORT, env: baseEnv({ LICENSES: kv }), deps: { mailer, log: silentLogger } });
  });

  after(async () => {
    await server?.close();
    await stripeMock?.stop();
  });

  test("health and config", async () => {
    assert.deepEqual((await api("GET", "/api/health")).body, { ok: true });
    const config = await api("GET", "/api/config");
    assert.equal(config.body.mode, "mock");
    assert.equal(config.headers.get("access-control-allow-origin"), SITE);
  });

  test("CORS preflight over a real socket", async () => {
    const res = await fetch(`${BASE}/api/checkout`, { method: "OPTIONS", headers: { Origin: SITE, "Access-Control-Request-Method": "POST" } });
    assert.equal(res.status, 204);
    assert.equal(res.headers.get("access-control-allow-origin"), SITE);
  });

  test("checkout creates a PaymentIntent through stripe-mock (which validates the request against Stripe's OpenAPI spec)", async () => {
    const res = await api("POST", "/api/checkout", { email: "ada@example.com", name: "Ada Lovelace" });
    assert.equal(res.status, 200, JSON.stringify(res.body));
    assert.equal(res.body.mode, "mock");
    assert.equal(res.body.amountCents, 3900);
    assert.equal(res.body.currency, "usd");
    pi1 = res.body.paymentIntentId;
    secret1 = res.body.clientSecret;
    assert.match(pi1, /^pi_[A-Za-z0-9]+$/);
    assert.ok(!pi1.startsWith("pi_mock"), "the id comes from stripe-mock");
    assert.ok(secret1.startsWith(`${pi1}_secret_`));
  });

  test("the success page sees `processing` before payment", async () => {
    const res = await api("GET", licensePath(pi1, secret1));
    assert.deepEqual([res.status, res.body], [200, { status: "processing" }]);
  });

  test("a Stripe-signed payment_intent.succeeded webhook issues the license and emails it", async () => {
    const raw = JSON.stringify(succeededEvent({ id: pi1, email: "ada@example.com", name: "Ada Lovelace", created: Math.floor(Date.now() / 1000) }));
    const signature = stripeSignatureHeader(WEBHOOK_SECRET, raw, Math.floor(Date.now() / 1000));
    signedEvent = { raw, signature };
    const res = await api("POST", "/api/webhook", raw, { "Stripe-Signature": signature, Origin: "" });
    assert.equal(res.status, 200, JSON.stringify(res.body));
    assert.equal(mailer.of("purchase").length, 1);
  });

  test("/api/license returns the ready key", async () => {
    const res = await api("GET", licensePath(pi1, secret1));
    assert.equal(res.status, 200);
    assert.equal(res.body.status, "ready");
    key1 = res.body.key;
    licenseId1 = res.body.licenseId;
    assert.match(key1, /^CW1-/);
    assert.equal(res.body.activationLink, `copperwick://activate?key=${encodeURIComponent(key1)}`);
    assert.equal(res.body.email, "ada@example.com");
    assert.ok(mailer.of("purchase")[0]!.text.includes(key1), "the emailed key is the one the page shows");
  });

  test("the issued key verifies with the Rust verifier; a tampered copy does not", { skip: SKIP_RUST && "CW_SKIP_RUST_VERIFY=1" }, async () => {
    const ok = await rustVerify(key1);
    assert.equal(ok.code, 0, ok.stderr);
    assert.equal(ok.stdout.trim(), `valid: Ada Lovelace <ada@example.com> (personal), id ${licenseId1}, signed by test`);
    const lastChar = key1.slice(-2, -1) === "A" ? "B" : "A";
    const tampered = await rustVerify(`${key1.slice(0, -2)}${lastChar}${key1.slice(-1)}`);
    assert.notEqual(tampered.code, 0);
  });

  test("a duplicate webhook delivery is harmless (200, no second email, same key)", async () => {
    const res = await api("POST", "/api/webhook", signedEvent!.raw, { "Stripe-Signature": signedEvent!.signature, Origin: "" });
    assert.equal(res.status, 200);
    assert.equal(mailer.of("purchase").length, 1);
    assert.equal((await api("GET", licensePath(pi1, secret1))).body.key, key1);
    assert.equal(kv.keys().filter((k) => k.startsWith("lic:")).length, 1);
  });

  test("a wrong client secret gets the same 404 as an unknown PaymentIntent", async () => {
    const wrong = await api("GET", licensePath(pi1, `${pi1}_secret_NotTheRightSecret0000`));
    const unknown = await api("GET", licensePath("pi_NeverCreated0000", "pi_NeverCreated0000_secret_abcdefgh"));
    assert.deepEqual([wrong.status, wrong.body], [404, { error: "not_found" }]);
    assert.deepEqual([unknown.status, unknown.body], [404, { error: "not_found" }]);
  });

  test("/api/recover emails the key", async () => {
    const res = await api("POST", "/api/recover", { email: "Ada@Example.com" });
    assert.deepEqual([res.status, res.body], [202, { ok: true }]);
    await server!.ctx.drain();
    const recovery = mailer.of("recovery");
    assert.equal(recovery.length, 1);
    assert.equal(recovery[0]!.to, "ada@example.com");
    assert.ok(recovery[0]!.text.includes(key1));
  });

  test("the mock completion path (/api/mock/complete) works end to end", async () => {
    const checkout = await api("POST", "/api/checkout", { email: "ada@example.com" });
    assert.equal(checkout.status, 200);
    pi2 = checkout.body.paymentIntentId;
    assert.notEqual(pi2, pi1);
    const done = await api("POST", "/api/mock/complete", { paymentIntentId: pi2 });
    assert.deepEqual([done.status, done.body], [200, { ok: true }]);
    const lic = await api("GET", licensePath(pi2, checkout.body.clientSecret));
    assert.equal(lic.body.status, "ready");
    key2 = lic.body.key;
    assert.notEqual(lic.body.licenseId, licenseId1);
    assert.equal(mailer.of("purchase").length, 2);
    if (!SKIP_RUST) {
      const verified = await rustVerify(key2);
      assert.equal(verified.code, 0, verified.stderr);
      assert.equal(verified.stdout.trim(), `valid: ada@example.com (personal), id ${lic.body.licenseId}, signed by test`);
    }
  });

  test("charge.refunded marks the first license; recovery then sends only the other one", async () => {
    const raw = JSON.stringify(chargeRefundedEvent({ paymentIntentId: pi1, amountRefunded: 3900, chargeId: "ch_e2e_refund" }));
    const res = await api("POST", "/api/webhook", raw, { "Stripe-Signature": stripeSignatureHeader(WEBHOOK_SECRET, raw, Math.floor(Date.now() / 1000)), Origin: "" });
    assert.equal(res.status, 200);
    const record = await new KvLicenseStore(kv).getByPaymentIntent(pi1);
    assert.equal(record?.refund?.status, "full");
    assert.ok(record?.emailedAt, "the purchase-email record survives");

    await api("POST", "/api/recover", { email: "ada@example.com" });
    await server!.ctx.drain();
    const latest = mailer.of("recovery").at(-1)!;
    assert.ok(latest.text.includes(key2));
    assert.ok(!latest.text.includes(key1));
  });

  test("the Node adapter enforces the JSON body limit on a real socket", async () => {
    const res = await api("POST", "/api/checkout", JSON.stringify({ email: "ada@example.com", pad: "x".repeat(20_000) }));
    assert.equal(res.status, 413);
  });
});
