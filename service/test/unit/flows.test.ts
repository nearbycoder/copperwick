// Purchase, webhook, issuance, refund and recovery flows in mock mode, fully in memory.

import assert from "node:assert/strict";
import { describe, test } from "node:test";
import { RECOVER_LIMIT_PER_EMAIL, RECOVER_LIMIT_PER_IP } from "../../src/app.ts";
import { KvLicenseStore, MemoryKV } from "../../src/store.ts";
import {
  chargeRefundedEvent,
  type Harness,
  harness,
  licensePath,
  mockCheckout,
  paymentIntentObject,
  stripeEvent,
  stripeMockLikeFetch,
  succeededEvent,
} from "../helpers.ts";

const KEY_RE = /^CW1-[A-Za-z0-9_-]+\.[A-Za-z0-9_-]{86}$/;
const mockHarness = () => harness({ fetch: stripeMockLikeFetch() });

async function completeAndFetch(h: Harness, pi: string, secret: string) {
  const done = await h.call("POST", "/api/mock/complete", { body: { paymentIntentId: pi } });
  assert.equal(done.status, 200, done.text);
  assert.deepEqual(done.body, { ok: true });
  const res = await h.call("GET", licensePath(pi, secret));
  assert.equal(res.status, 200, res.text);
  return res.body as { status: string; key: string; activationLink: string; email: string; licenseId: string };
}

describe("checkout (mock mode)", () => {
  test("creates a PaymentIntent via the Stripe API, remembers it, and mints a client secret", async () => {
    const fetch = stripeMockLikeFetch();
    const h = harness({ fetch });
    const res = await h.call("POST", "/api/checkout", { body: { email: "ada@example.com", name: "Ada Lovelace" } });
    assert.equal(res.status, 200);
    assert.deepEqual(Object.keys(res.body), ["paymentIntentId", "clientSecret", "amountCents", "currency", "mode"]);
    assert.match(res.body.paymentIntentId, /^pi_/);
    assert.ok(res.body.clientSecret.startsWith(`${res.body.paymentIntentId}_secret_`));
    assert.deepEqual([res.body.amountCents, res.body.currency, res.body.mode], [3900, "usd", "mock"]);
    const stored = await h.store.getMockPaymentIntent(res.body.paymentIntentId);
    assert.equal(stored?.email, "ada@example.com");
    assert.equal(stored?.status, "requires_payment_method");
    assert.equal(fetch.calls.length, 1);
  });

  test("checkout refuses (500) before creating a PaymentIntent when the order couldn't be fulfilled", async () => {
    for (const env of [
      { LICENSE_PUBLIC_KEY: "ZlOX1uXX2aFM1r3mfPwKt2laiDZ0vGldNNBV4_F3Q5s" }, // signing key doesn't match it
      { LICENSE_SIGNING_KEY: undefined },
      { LICENSE_ID_SALT: undefined },
      { STRIPE_WEBHOOK_SECRET: undefined },
      { EMAIL_PROVIDER: "resend" }, // no RESEND_API_KEY / EMAIL_FROM
      { SITE_URL: undefined },
    ]) {
      const fetch = stripeMockLikeFetch();
      const res = await harness({ env, fetch }).call("POST", "/api/checkout", { body: { email: "ada@example.com" } });
      assert.equal(res.status, 500, JSON.stringify(env));
      assert.equal(res.body.error, "server_misconfigured");
      assert.equal(fetch.calls.length, 0, `no PaymentIntent for ${JSON.stringify(env)}`);
    }
  });

  test("two checkouts never share a PaymentIntent id or secret", async () => {
    const h = mockHarness();
    const a = await mockCheckout(h);
    const b = await mockCheckout(h);
    assert.notEqual(a.paymentIntentId, b.paymentIntentId);
    assert.notEqual(a.clientSecret, b.clientSecret);
  });

  test("a PaymentIntent id stripe-mock repeats gets a fresh id instead of overwriting", async () => {
    const fixed = (async () =>
      new Response(JSON.stringify({ id: "pi_SameIdEveryTime", object: "payment_intent", amount: 3900, currency: "usd", status: "requires_payment_method", client_secret: "x", created: 1, livemode: false, metadata: {}, receipt_email: null }), {
        status: 200,
      })) as typeof fetch;
    const h = harness({ fetch: fixed });
    const a = await mockCheckout(h, "a@example.com");
    const b = await mockCheckout(h, "b@example.com");
    assert.equal(a.paymentIntentId, "pi_SameIdEveryTime");
    assert.notEqual(b.paymentIntentId, a.paymentIntentId);
    assert.equal((await h.store.getMockPaymentIntent(a.paymentIntentId))?.email, "a@example.com");
  });
});

describe("license issuance", () => {
  test("processing until paid, then ready with a valid key; email sent once", async () => {
    const h = mockHarness();
    const { paymentIntentId: pi, clientSecret } = await mockCheckout(h);
    const before = await h.call("GET", licensePath(pi, clientSecret));
    assert.equal(before.status, 200);
    assert.deepEqual(before.body, { status: "processing" });

    const lic = await completeAndFetch(h, pi, clientSecret);
    assert.deepEqual(Object.keys(lic), ["status", "key", "activationLink", "email", "licenseId"]);
    assert.equal(lic.status, "ready");
    assert.match(lic.key, KEY_RE);
    assert.equal(lic.activationLink, `copperwick://activate?key=${lic.key}`);
    assert.equal(lic.email, "ada@example.com");
    assert.match(lic.licenseId, /^lic_[0-9A-HJKMNP-TV-Z]{26}$/);

    const payload = JSON.parse(Buffer.from(lic.key.slice(4, lic.key.indexOf(".")), "base64url").toString("utf8"));
    assert.deepEqual(payload, { v: 1, p: "copperwick", id: lic.licenseId, e: "ada@example.com", n: "Ada Lovelace", ed: "personal", mv: 1, iat: "2026-11-30" });

    assert.equal(h.mailer.sent.length, 1);
    const [mail] = h.mailer.sent;
    assert.equal(mail!.to, "ada@example.com");
    assert.equal(mail!.kind, "purchase");
    assert.ok(mail!.text.includes(lic.key));
    assert.ok(mail!.text.includes(lic.activationLink));
    assert.equal(mail!.idempotencyKey, `purchase-${lic.licenseId}`);
    const record = await h.store.getByPaymentIntent(pi);
    assert.ok(record?.emailedAt);
  });

  test("no name → payload without `n`", async () => {
    const h = mockHarness();
    const { paymentIntentId: pi, clientSecret } = await mockCheckout(h, "solo@example.com", null);
    const lic = await completeAndFetch(h, pi, clientSecret);
    const payload = JSON.parse(Buffer.from(lic.key.slice(4, lic.key.indexOf(".")), "base64url").toString("utf8"));
    assert.equal("n" in payload, false);
    assert.equal(payload.e, "solo@example.com");
  });

  test("a wrong client secret is the same 404 as an unknown PaymentIntent, before and after payment", async () => {
    const h = mockHarness();
    const { paymentIntentId: pi, clientSecret } = await mockCheckout(h);
    const other = await mockCheckout(h);
    const wrong = `${pi}_secret_${"A".repeat(24)}`;
    for (const path of [licensePath(pi, wrong), licensePath(pi, other.clientSecret), licensePath("pi_NeverCreated123", "pi_NeverCreated123_secret_abcdefgh")]) {
      const res = await h.call("GET", path);
      assert.equal(res.status, 404);
      assert.equal(res.text, '{"error":"not_found"}');
    }
    await completeAndFetch(h, pi, clientSecret);
    const after = await h.call("GET", licensePath(pi, wrong));
    assert.equal(after.text, '{"error":"not_found"}');
  });

  test("duplicate webhook deliveries are harmless: one record, one key, one email", async () => {
    const h = mockHarness();
    const { paymentIntentId: pi, clientSecret } = await mockCheckout(h);
    const event = succeededEvent({ id: pi, email: "ada@example.com", name: "Ada Lovelace" });
    for (let i = 0; i < 3; i++) assert.equal((await h.webhook(event)).status, 200);
    const keysAfter = h.kv.keys();
    assert.equal(keysAfter.filter((k) => k.startsWith("lic:")).length, 1);
    assert.equal(h.mailer.sent.length, 1);
    const lic = (await h.call("GET", licensePath(pi, clientSecret))).body;
    assert.equal(lic.status, "ready");
    assert.ok(h.mailer.sent[0]!.text.includes(lic.key));
  });

  test("success page first, webhook later: same key, and the webhook still sends the email once", async () => {
    const h = mockHarness();
    const { paymentIntentId: pi, clientSecret } = await mockCheckout(h);
    // Stripe has confirmed the payment but the webhook hasn't arrived yet.
    const mock = (await h.store.getMockPaymentIntent(pi))!;
    mock.status = "succeeded";
    await h.store.putMockPaymentIntent(mock);
    const page = await h.call("GET", licensePath(pi, clientSecret));
    assert.equal(page.body.status, "ready");
    assert.equal(h.mailer.sent.length, 0, "the success page shows the key; the webhook owns the email");

    const event = succeededEvent({ id: pi, email: mock.email, name: mock.name, created: mock.createdAt });
    assert.equal((await h.webhook(event)).status, 200);
    assert.equal((await h.webhook(event)).status, 200);
    assert.equal(h.mailer.sent.length, 1);
    assert.ok(h.mailer.sent[0]!.text.includes(page.body.key));
    assert.equal((await h.call("GET", licensePath(pi, clientSecret))).body.key, page.body.key);
  });

  test("a success-page write based on a stale KV read can't undo the webhook's email record", async () => {
    const h = mockHarness();
    const { paymentIntentId: pi, clientSecret } = await mockCheckout(h);
    const mock = (await h.store.getMockPaymentIntent(pi))!;
    const event = succeededEvent({ id: pi, email: mock.email, name: mock.name, created: mock.createdAt });
    assert.equal((await h.webhook(event)).status, 200);
    assert.equal(h.mailer.of("purchase").length, 1);
    // The page is served from a location whose KV hasn't seen the pi: index yet, so it re-issues.
    const realGet = h.kv.get.bind(h.kv);
    h.kv.get = async (key: string) => (key === `pi:${pi}` ? null : realGet(key));
    const page = await h.call("GET", licensePath(pi, clientSecret));
    h.kv.get = realGet;
    assert.equal(page.body.status, "ready");
    // Stripe redelivers (or someone clicks Resend in the dashboard): still exactly one email.
    assert.equal((await h.webhook(event)).status, 200);
    assert.equal(h.mailer.of("purchase").length, 1);
    const rec = await h.store.getByPaymentIntent(pi);
    assert.ok(rec?.emailedAt, "delivery evidence kept");
    assert.equal(rec?.key, page.body.key);
  });

  test("webhook and success page racing for the same PaymentIntent produce one identical key", async () => {
    const h = mockHarness();
    const { paymentIntentId: pi, clientSecret } = await mockCheckout(h);
    // Mark it paid without issuing, as if Stripe confirmed it but the webhook is still in flight.
    const mock = (await h.store.getMockPaymentIntent(pi))!;
    mock.status = "succeeded";
    await h.store.putMockPaymentIntent(mock);
    const event = succeededEvent({ id: pi, email: mock.email, name: mock.name, created: mock.createdAt });
    const [page1, hook, page2] = await Promise.all([h.call("GET", licensePath(pi, clientSecret)), h.webhook(event), h.call("GET", licensePath(pi, clientSecret))]);
    assert.equal(hook.status, 200);
    assert.equal(page1.body.status, "ready");
    assert.equal(page1.body.key, page2.body.key);
    assert.equal((await h.store.getByPaymentIntent(pi))!.key, page1.body.key);
    assert.equal(h.kv.keys().filter((k) => k.startsWith("lic:")).length, 1);
    assert.equal(h.mailer.of("purchase").length, 1);
  });

  test("keys are deterministic per PaymentIntent even across separate stores (KV replicas that haven't synced)", async () => {
    const a = harness();
    const b = harness();
    const event = succeededEvent({ id: "pi_Replicated0001", name: "Ada Lovelace" });
    await a.webhook(event);
    await b.webhook(event);
    assert.equal((await a.store.getByPaymentIntent("pi_Replicated0001"))!.key, (await b.store.getByPaymentIntent("pi_Replicated0001"))!.key);
  });

  test("different purchases get different license ids", async () => {
    const h = mockHarness();
    const ids = new Set<string>();
    for (let i = 0; i < 5; i++) {
      const { paymentIntentId: pi, clientSecret } = await mockCheckout(h);
      ids.add((await completeAndFetch(h, pi, clientSecret)).licenseId);
    }
    assert.equal(ids.size, 5);
  });

  test("email failure → 500 so Stripe retries; the retry sends it and nothing is duplicated", async () => {
    const h = harness();
    const event = succeededEvent({ id: "pi_MailFails0001" });
    h.mailer.failing = true;
    const failed = await h.webhook(event);
    assert.equal(failed.status, 500);
    const rec = await h.store.getByPaymentIntent("pi_MailFails0001");
    assert.ok(rec, "the license is stored even though the email failed");
    assert.equal(rec.emailedAt, null);
    h.mailer.failing = false;
    assert.equal((await h.webhook(event)).status, 200);
    assert.equal((await h.webhook(event)).status, 200);
    assert.equal(h.mailer.sent.length, 1);
    assert.equal((await h.store.getByPaymentIntent("pi_MailFails0001"))!.key, rec.key);
  });

  test("events that aren't ours are acknowledged and ignored", async () => {
    const h = harness();
    assert.equal((await h.webhook(succeededEvent({ id: "pi_OtherProduct01", product: "something-else" }))).body.ignored, "not a Copperwick payment");
    assert.equal((await h.webhook(stripeEvent("customer.created", { id: "cus_1", object: "customer" }))).status, 200);
    assert.equal((await h.webhook(stripeEvent("payment_intent.created", paymentIntentObject({ id: "pi_Created000001", status: "requires_payment_method" })))).status, 200);
    assert.equal(h.kv.keys().filter((k) => k.startsWith("lic:")).length, 0);
    assert.equal(h.mailer.sent.length, 0);
  });

  test("a Copperwick PaymentIntent with no usable email → 422 (Stripe retries and flags it)", async () => {
    const h = harness();
    const pi = paymentIntentObject({ id: "pi_NoEmail000001" });
    (pi.metadata as Record<string, string>).email = "not-an-email";
    pi.receipt_email = null;
    const res = await h.webhook(stripeEvent("payment_intent.succeeded", pi));
    assert.equal(res.status, 422);
    assert.equal(res.body.error, "cannot_issue");
  });

  test("test-mode service ignores live events and vice versa", async () => {
    const test = harness({ env: { MOCK_PAYMENTS: "0", STRIPE_SECRET_KEY: "sk_test_x", STRIPE_API_BASE: "https://api.stripe.test" } });
    const res = await test.webhook(succeededEvent({ id: "pi_LiveEvent00001", livemode: true }));
    assert.equal(res.status, 200);
    assert.equal(res.body.ignored, "livemode mismatch");
    assert.equal(await test.store.getByPaymentIntent("pi_LiveEvent00001"), null);
    const live = harness({ env: { MOCK_PAYMENTS: "0", STRIPE_SECRET_KEY: "sk_live_x", STRIPE_PUBLISHABLE_KEY: "pk_live_x", STRIPE_API_BASE: undefined, LICENSE_SIGNING_KEY: "AAECAwQFBgcICQoLDA0ODxAREhMUFRYXGBkaGxwdHh8", SITE_URL: "https://copperwick.example", EMAIL_PROVIDER: "resend", RESEND_API_KEY: "re_x", EMAIL_FROM: "Copperwick <licenses@copperwick.example>" } });
    assert.equal((await live.webhook(succeededEvent({ id: "pi_TestEvent00001", livemode: false }))).body.ignored, "livemode mismatch");
    assert.equal((await live.webhook(succeededEvent({ id: "pi_LiveEvent00002", livemode: true }))).status, 200);
    assert.ok(await live.store.getByPaymentIntent("pi_LiveEvent00002"));
  });
});

describe("mock completion outcomes", () => {
  test("failed → 402 with a message; processing → processing; canceled → 402; then success still works", async () => {
    const h = mockHarness();
    const { paymentIntentId: pi, clientSecret } = await mockCheckout(h);
    const complete = (outcome: string) => h.call("POST", "/api/mock/complete", { body: { paymentIntentId: pi, outcome } });

    assert.equal((await complete("processing")).status, 200);
    assert.deepEqual((await h.call("GET", licensePath(pi, clientSecret))).body, { status: "processing" });

    assert.equal((await complete("failed")).status, 200);
    const failed = await h.call("GET", licensePath(pi, clientSecret));
    assert.equal(failed.status, 402);
    assert.equal(failed.body.status, "failed");
    assert.match(failed.body.message, /declined.*weren't charged/);

    const lic = await completeAndFetch(h, pi, clientSecret);
    assert.equal(lic.status, "ready");

    const second = await mockCheckout(h);
    assert.equal((await h.call("POST", "/api/mock/complete", { body: { paymentIntentId: second.paymentIntentId, outcome: "canceled" } })).status, 200);
    const canceled = await h.call("GET", licensePath(second.paymentIntentId, second.clientSecret));
    assert.equal(canceled.status, 402);
    assert.match(canceled.body.message, /canceled/);
    assert.equal(h.mailer.of("purchase").length, 1);
  });

  test("unknown PaymentIntent → 404; bad outcome → 400", async () => {
    const h = mockHarness();
    assert.equal((await h.call("POST", "/api/mock/complete", { body: { paymentIntentId: "pi_NeverCreated123" } })).status, 404);
    assert.equal((await h.call("POST", "/api/mock/complete", { body: {} })).status, 404);
    const { paymentIntentId } = await mockCheckout(h);
    assert.equal((await h.call("POST", "/api/mock/complete", { body: { paymentIntentId, outcome: "refunded" } })).status, 400);
  });

  test("the fabricated event is dispatched through the verified webhook path", async () => {
    const h = mockHarness();
    const { paymentIntentId } = await mockCheckout(h);
    assert.equal((await h.call("POST", "/api/mock/complete", { body: { paymentIntentId } })).status, 200);
    // webhook.received is only logged after the Stripe-Signature check has passed.
    const received = h.logs.find((l) => l.event === "webhook.received");
    assert.equal(received?.fields?.type, "payment_intent.succeeded");
    assert.match(String(received?.fields?.eventId), /^evt_mock/);
    assert.equal(h.logs.some((l) => l.event === "webhook.rejected"), false);
  });
});

describe("refunds", () => {
  test("charge.refunded marks the license (partial, then full); out-of-order events don't regress it", async () => {
    const h = harness();
    await h.webhook(succeededEvent({ id: "pi_Refund0000001" }));
    assert.equal((await h.webhook(chargeRefundedEvent({ paymentIntentId: "pi_Refund0000001", amountRefunded: 1000 }))).status, 200);
    let rec = (await h.store.getByPaymentIntent("pi_Refund0000001"))!;
    assert.deepEqual([rec.refund?.status, rec.refund?.amountRefundedCents], ["partial", 1000]);

    await h.webhook(chargeRefundedEvent({ paymentIntentId: "pi_Refund0000001", amountRefunded: 3900 }));
    rec = (await h.store.getByPaymentIntent("pi_Refund0000001"))!;
    assert.deepEqual([rec.refund?.status, rec.refund?.amountRefundedCents], ["full", 3900]);

    await h.webhook(chargeRefundedEvent({ paymentIntentId: "pi_Refund0000001", amountRefunded: 1000 })); // late, older event
    await h.webhook(chargeRefundedEvent({ paymentIntentId: "pi_Refund0000001", amountRefunded: 3900 })); // duplicate
    rec = (await h.store.getByPaymentIntent("pi_Refund0000001"))!;
    assert.deepEqual([rec.refund?.status, rec.refund?.amountRefundedCents], ["full", 3900]);
    assert.ok(rec.key.startsWith("CW1-"), "the key itself is unchanged (it verifies offline)");
  });

  test("refunds for unknown payments or charges without a PaymentIntent are acknowledged", async () => {
    const h = harness();
    assert.equal((await h.webhook(chargeRefundedEvent({ paymentIntentId: "pi_Unknown000001", amountRefunded: 3900 }))).body.ignored, "not a Copperwick payment");
    assert.equal(h.kv.keys().filter((k) => k.startsWith("refund:")).length, 0);
    const noPi = chargeRefundedEvent({ paymentIntentId: "pi_x", amountRefunded: 100 });
    ((noPi.data as { object: Record<string, unknown> }).object).payment_intent = null;
    assert.equal((await h.webhook(noPi)).body.ignored, "charge without a PaymentIntent");
  });
});

describe("refund before the payment event (Stripe doesn't order retries)", () => {
  test("the refund is kept; the license is issued already refunded, isn't emailed and isn't recoverable", async () => {
    const h = mockHarness();
    const { paymentIntentId: pi } = await mockCheckout(h);
    const mock = (await h.store.getMockPaymentIntent(pi))!;
    assert.equal((await h.webhook(chargeRefundedEvent({ paymentIntentId: pi, amountRefunded: 3900 }))).status, 200);
    assert.equal((await h.webhook(succeededEvent({ id: pi, email: mock.email, name: mock.name, created: mock.createdAt }))).status, 200);
    const rec = await h.store.getByPaymentIntent(pi);
    assert.equal(rec?.refund?.status, "full");
    assert.equal(h.mailer.of("purchase").length, 0);
    await h.call("POST", "/api/recover", { body: { email: mock.email } });
    await h.ctx.drain();
    assert.equal(h.mailer.of("recovery").length, 0);
  });
});

describe("POST /api/recover", () => {
  async function issue(h: Harness, id: string, email: string, name?: string) {
    assert.equal((await h.webhook(succeededEvent({ id, email, name: name ?? null }))).status, 200);
    return (await h.store.getByPaymentIntent(id))!;
  }

  test("always 202 {ok:true}; emails every license for the address (case-insensitive)", async () => {
    const h = harness();
    const a = await issue(h, "pi_Recover000001", "Ada@Example.com", "Ada");
    h.clock.now += 60_000;
    const b = await issue(h, "pi_Recover000002", "ada@example.com");
    await issue(h, "pi_Recover000003", "someone-else@example.com");
    h.mailer.sent.length = 0;

    const res = await h.call("POST", "/api/recover", { body: { email: "ADA@EXAMPLE.COM" } });
    assert.equal(res.status, 202);
    assert.equal(res.text, '{"ok":true}');
    await h.ctx.drain();
    assert.equal(h.mailer.sent.length, 1);
    const mail = h.mailer.sent[0]!;
    assert.equal(mail.kind, "recovery");
    assert.equal(mail.to, "ada@example.com");
    assert.ok(mail.text.includes(a.key) && mail.text.includes(b.key));
    assert.match(mail.subject, /license keys$/);
  });

  test("unknown, invalid or missing email → still 202, nothing sent", async () => {
    const h = harness();
    await issue(h, "pi_Recover000004", "ada@example.com");
    h.mailer.sent.length = 0;
    for (const body of [{ email: "nobody@example.com" }, { email: "not an email" }, {}, { email: 7 }]) {
      const res = await h.call("POST", "/api/recover", { body });
      assert.equal(res.status, 202);
      assert.deepEqual(res.body, { ok: true });
    }
    await h.ctx.drain();
    assert.equal(h.mailer.sent.length, 0);
  });

  test("fully refunded licenses are not re-sent; partially refunded ones are", async () => {
    const h = harness();
    await issue(h, "pi_Recover000005", "ada@example.com");
    await issue(h, "pi_Recover000006", "ada@example.com");
    await h.webhook(chargeRefundedEvent({ paymentIntentId: "pi_Recover000005", amountRefunded: 3900 }));
    await h.webhook(chargeRefundedEvent({ paymentIntentId: "pi_Recover000006", amountRefunded: 500 }));
    h.mailer.sent.length = 0;
    await h.call("POST", "/api/recover", { body: { email: "ada@example.com" } });
    await h.ctx.drain();
    assert.equal(h.mailer.sent.length, 1);
    assert.ok(h.mailer.sent[0]!.text.includes((await h.store.getByPaymentIntent("pi_Recover000006"))!.key));
    assert.ok(!h.mailer.sent[0]!.text.includes((await h.store.getByPaymentIntent("pi_Recover000005"))!.key));

    await h.webhook(chargeRefundedEvent({ paymentIntentId: "pi_Recover000006", amountRefunded: 3900 }));
    h.mailer.sent.length = 0;
    await h.call("POST", "/api/recover", { body: { email: "ada@example.com" } });
    await h.ctx.drain();
    assert.equal(h.mailer.sent.length, 0);
  });

  test(`rate limit: ${RECOVER_LIMIT_PER_EMAIL}/hour per email, still 202 when limited, resets after an hour`, async () => {
    const h = harness();
    await issue(h, "pi_Recover000007", "ada@example.com");
    h.mailer.sent.length = 0;
    for (let i = 0; i < RECOVER_LIMIT_PER_EMAIL + 2; i++) {
      const res = await h.call("POST", "/api/recover", { body: { email: "ada@example.com" }, ip: `198.51.100.${i}` });
      assert.equal(res.status, 202);
      h.clock.now += 60_000;
    }
    await h.ctx.drain();
    assert.equal(h.mailer.sent.length, RECOVER_LIMIT_PER_EMAIL);
    assert.ok(h.logs.some((l) => l.event === "recover.rate_limited" && l.fields?.scope === "email"));

    h.clock.now += 3600_000;
    await h.call("POST", "/api/recover", { body: { email: "Ada@Example.com" } });
    await h.ctx.drain();
    assert.equal(h.mailer.sent.length, RECOVER_LIMIT_PER_EMAIL + 1);
  });

  test("the per-email window slides (3 within any rolling hour)", async () => {
    const h = harness();
    await issue(h, "pi_Recover000008", "ada@example.com");
    h.mailer.sent.length = 0;
    const send = async () => {
      await h.call("POST", "/api/recover", { body: { email: "ada@example.com" }, ip: null });
      await h.ctx.drain();
    };
    await send(); // t=0
    h.clock.now += 20 * 60_000;
    await send(); // t=20m
    h.clock.now += 20 * 60_000;
    await send(); // t=40m
    h.clock.now += 10 * 60_000;
    await send(); // t=50m: limited
    assert.equal(h.mailer.sent.length, 3);
    h.clock.now += 11 * 60_000;
    await send(); // t=61m: the t=0 hit has left the window
    assert.equal(h.mailer.sent.length, 4);
  });

  test(`rate limit: ${RECOVER_LIMIT_PER_IP}/hour per IP across different emails`, async () => {
    const h = harness();
    const emails = Array.from({ length: RECOVER_LIMIT_PER_IP + 2 }, (_, i) => `buyer${i}@example.com`);
    for (const [i, email] of emails.entries()) await issue(h, `pi_RecoverIp${String(i).padStart(5, "0")}`, email);
    h.mailer.sent.length = 0;
    for (const email of emails) assert.equal((await h.call("POST", "/api/recover", { body: { email }, ip: "192.0.2.1" })).status, 202);
    await h.ctx.drain();
    assert.equal(h.mailer.sent.length, RECOVER_LIMIT_PER_IP);
    assert.ok(h.logs.some((l) => l.event === "recover.rate_limited" && l.fields?.scope === "ip"));
    // A different IP is unaffected.
    await h.call("POST", "/api/recover", { body: { email: emails[emails.length - 1] }, ip: "192.0.2.2" });
    await h.ctx.drain();
    assert.equal(h.mailer.sent.length, RECOVER_LIMIT_PER_IP + 1);
  });

  test("the response does not wait for the lookup or the email", async () => {
    let release!: () => void;
    const gate = new Promise<void>((resolve) => {
      release = resolve;
    });
    const sent: string[] = [];
    const slowMailer = {
      provider: "slow",
      async send(email: { kind: string }) {
        if (email.kind === "recovery") await gate;
        sent.push(email.kind);
      },
    };
    const h = harness({ deps: { mailer: slowMailer } });
    await issue(h, "pi_Recover000009", "ada@example.com");
    const res = await h.call("POST", "/api/recover", { body: { email: "ada@example.com" } });
    assert.equal(res.status, 202, "answered while the email is still being sent");
    assert.deepEqual(sent, ["purchase"]);
    release();
    await h.ctx.drain();
    assert.deepEqual(sent, ["purchase", "recovery"]);
  });

  test("only keys from this deployment's mode are sent (test-mode keys never reach a live inbox)", async () => {
    const shared = new MemoryKV();
    const testSvc = harness({ env: { LICENSES: shared, MOCK_PAYMENTS: undefined, STRIPE_SECRET_KEY: "sk_test_x", STRIPE_API_BASE: "https://api.stripe.test" } });
    const liveSvc = harness({
      env: {
        LICENSES: shared,
        MOCK_PAYMENTS: undefined,
        STRIPE_SECRET_KEY: "sk_live_x",
        STRIPE_PUBLISHABLE_KEY: "pk_live_x",
        STRIPE_API_BASE: undefined,
        LICENSE_SIGNING_KEY: "AAECAwQFBgcICQoLDA0ODxAREhMUFRYXGBkaGxwdHh8",
        SITE_URL: "https://copperwick.example",
        EMAIL_PROVIDER: "resend",
        RESEND_API_KEY: "re_x",
        EMAIL_FROM: "Copperwick <licenses@copperwick.example>",
      },
    });
    assert.equal((await testSvc.webhook(succeededEvent({ id: "pi_ModeTest000001", livemode: false }))).status, 200);
    assert.equal((await liveSvc.webhook(succeededEvent({ id: "pi_ModeLive000001", livemode: true }))).status, 200);
    const store = new KvLicenseStore(shared);
    const testKey = (await store.getByPaymentIntent("pi_ModeTest000001"))!.key;
    const liveKey = (await store.getByPaymentIntent("pi_ModeLive000001"))!.key;
    await liveSvc.call("POST", "/api/recover", { body: { email: "ada@example.com" } });
    await liveSvc.ctx.drain();
    const mail = liveSvc.mailer.of("recovery")[0]!;
    assert.ok(mail.text.includes(liveKey));
    assert.ok(!mail.text.includes(testKey));
  });

  test("rate-limit keys don't contain email addresses or IPs", async () => {
    const h = harness();
    await h.call("POST", "/api/recover", { body: { email: "ada@example.com" }, ip: "192.0.2.55" });
    await h.ctx.drain();
    const rl = h.kv.keys().filter((k) => k.startsWith("rl:"));
    assert.equal(rl.length, 2);
    assert.ok(rl.every((k) => !k.includes("ada") && !k.includes("192.0.2.55")));
  });
});
