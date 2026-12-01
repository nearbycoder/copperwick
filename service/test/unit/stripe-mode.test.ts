// Test/live mode: the service talks to Stripe's REST API (a stateful fake here; the integration
// test covers the real request format against stripe-mock).

import assert from "node:assert/strict";
import { describe, test } from "node:test";
import { formEncode } from "../../src/stripe.ts";
import { FakeStripe } from "../fake-stripe.ts";
import { chargeRefundedEvent, harness, licensePath, succeededEvent } from "../helpers.ts";

const TEST_ENV = { MOCK_PAYMENTS: undefined, STRIPE_SECRET_KEY: "sk_test_51FakeKey", STRIPE_PUBLISHABLE_KEY: "pk_test_51FakeKey", STRIPE_API_BASE: "https://api.stripe.test" };

function setup(env: Record<string, string | undefined> = {}) {
  const stripe = new FakeStripe();
  const h = harness({ env: { ...TEST_ENV, ...env }, fetch: stripe.fetch });
  return { stripe, h };
}

describe("POST /api/checkout → Stripe", () => {
  test("creates the PaymentIntent with the documented parameters", async () => {
    const { stripe, h } = setup();
    const res = await h.call("POST", "/api/checkout", { body: { email: " ada@example.com ", name: "  Ada  Lovelace " } });
    assert.equal(res.status, 200);
    const pi = stripe.intents.get(res.body.paymentIntentId)!;
    assert.deepEqual(res.body, { paymentIntentId: pi.id, clientSecret: pi.client_secret, amountCents: 3900, currency: "usd", mode: "test" });

    const [req] = stripe.requests;
    assert.equal(req!.method, "POST");
    assert.equal(req!.url, "https://api.stripe.test/v1/payment_intents");
    assert.equal(req!.headers.authorization, "Bearer sk_test_51FakeKey");
    assert.equal(req!.headers["content-type"], "application/x-www-form-urlencoded");
    assert.match(req!.headers["idempotency-key"]!, /^copperwick-checkout-[A-Za-z0-9]{32}$/);
    assert.deepEqual(req!.form, {
      amount: "3900",
      currency: "usd",
      "automatic_payment_methods[enabled]": "true",
      receipt_email: "ada@example.com",
      description: "Copperwick 1.x license",
      "metadata[product]": "copperwick",
      "metadata[email]": "ada@example.com",
      "metadata[major]": "1",
      "metadata[name]": "Ada Lovelace",
    });
    assert.equal(h.kv.size, 0, "test/live checkout stores nothing; Stripe holds the PaymentIntent");
  });

  test("no name → no metadata[name]; PRICE_CENTS sets the amount", async () => {
    const { stripe, h } = setup({ PRICE_CENTS: "4500", REGULAR_PRICE_CENTS: "5900" });
    const res = await h.call("POST", "/api/checkout", { body: { email: "ada@example.com" } });
    assert.equal(res.body.amountCents, 4500);
    assert.equal(stripe.requests[0]!.form.amount, "4500");
    assert.equal("metadata[name]" in stripe.requests[0]!.form, false);
  });

  test("each checkout gets its own Idempotency-Key; a transient failure is retried with the same key", async () => {
    const { stripe, h } = setup();
    await h.call("POST", "/api/checkout", { body: { email: "a@example.com" } });
    stripe.failures.push(500);
    const res = await h.call("POST", "/api/checkout", { body: { email: "b@example.com" } });
    assert.equal(res.status, 200);
    const keys = stripe.requests.map((r) => r.headers["idempotency-key"]);
    assert.equal(keys.length, 3);
    assert.notEqual(keys[0], keys[1]);
    assert.equal(keys[1], keys[2], "the retry reuses the key, so Stripe can't create two PaymentIntents");
    assert.equal(stripe.intents.size, 2);
  });

  test("Stripe rejecting receipt_email → 400 invalid_email; Stripe down → 502 without details", async () => {
    const { stripe, h } = setup();
    stripe.rejectParam = "receipt_email";
    const bad = await h.call("POST", "/api/checkout", { body: { email: "ada@example.com" } });
    assert.equal(bad.status, 400);
    assert.equal(bad.body.error, "invalid_email");

    stripe.down = true;
    const down = await h.call("POST", "/api/checkout", { body: { email: "ada@example.com" } });
    assert.equal(down.status, 502);
    assert.deepEqual(down.body, { error: "payment_provider_error", message: "We couldn't start checkout. Please try again in a moment." });
    assert.doesNotMatch(down.text, /sk_test/);
    assert.doesNotMatch(JSON.stringify(h.logs), /sk_test_51FakeKey/);
  });
});

describe("GET /api/license → Stripe", () => {
  async function checkout(h: ReturnType<typeof setup>["h"]) {
    const res = await h.call("POST", "/api/checkout", { body: { email: "ada@example.com", name: "Ada Lovelace" } });
    return res.body as { paymentIntentId: string; clientSecret: string };
  }

  test("status mapping: processing / requires_action → processing; declined → 402; canceled → 402; succeeded → ready", async () => {
    const { stripe, h } = setup();
    const { paymentIntentId: pi, clientSecret } = await checkout(h);
    const get = () => h.call("GET", licensePath(pi, clientSecret));

    assert.deepEqual((await get()).body, { status: "processing" }); // requires_payment_method, nothing attempted
    for (const status of ["processing", "requires_action", "requires_confirmation", "requires_capture"]) {
      stripe.set(pi, { status });
      const res = await get();
      assert.equal(res.status, 200, status);
      assert.deepEqual(res.body, { status: "processing" }, status);
    }
    stripe.set(pi, { status: "requires_payment_method", last_payment_error: { message: "Your card has insufficient funds.", code: "card_declined" } });
    const declined = await get();
    assert.equal(declined.status, 402);
    assert.deepEqual(declined.body, { status: "failed", message: "Your card has insufficient funds. You weren't charged. Please go back and try again." });

    stripe.set(pi, { status: "succeeded", last_payment_error: null });
    const ready = await get();
    assert.equal(ready.status, 200);
    assert.equal(ready.body.status, "ready");
    assert.equal(ready.body.email, "ada@example.com");
    assert.equal(ready.body.activationLink, `copperwick://activate?key=${ready.body.key}`);
    assert.equal((await get()).body.key, ready.body.key, "polling again returns the same key");
    assert.equal(h.mailer.sent.length, 0, "the page path doesn't email");

    // The webhook arrives afterwards: same key, one email.
    const created = stripe.intents.get(pi)!.created;
    assert.equal((await h.webhook(succeededEvent({ id: pi, email: "ada@example.com", name: "Ada Lovelace", created }))).status, 200);
    assert.equal(h.mailer.sent.length, 1);
    assert.ok(h.mailer.sent[0]!.text.includes(ready.body.key));

    const second = await checkout(h);
    stripe.set(second.paymentIntentId, { status: "canceled" });
    const canceled = await h.call("GET", licensePath(second.paymentIntentId, second.clientSecret));
    assert.equal(canceled.status, 402);
    assert.equal(canceled.body.status, "failed");
  });

  test("unknown PaymentIntent and wrong client secret → identical 404", async () => {
    const { stripe, h } = setup();
    const { paymentIntentId: pi } = await checkout(h);
    stripe.set(pi, { status: "succeeded" });
    const unknown = await h.call("GET", licensePath("pi_DoesNotExist00001", "pi_DoesNotExist00001_secret_abcdefghijkl"));
    const wrong = await h.call("GET", licensePath(pi, `${pi}_secret_WrongWrongWrongWrong1`));
    assert.equal(unknown.status, 404);
    assert.equal(wrong.status, 404);
    assert.equal(unknown.text, wrong.text);
    assert.deepEqual([...unknown.headers.entries()].filter(([k]) => k !== "date"), [...wrong.headers.entries()].filter(([k]) => k !== "date"));
    assert.equal(h.kv.keys().filter((k) => k.startsWith("lic:")).length, 0, "nothing issued for a wrong secret");
  });

  test("a PaymentIntent that isn't a Copperwick purchase is not found", async () => {
    const { stripe, h } = setup();
    const other = stripe.add({ id: "pi_SomeOtherProduct01", status: "succeeded", metadata: { product: "other-app", email: "ada@example.com" } });
    const res = await h.call("GET", licensePath(other.id, other.client_secret));
    assert.equal(res.status, 404);
    assert.equal(res.text, '{"error":"not_found"}');
  });

  test("Stripe unavailable while polling → 502 the page can retry", async () => {
    const { stripe, h } = setup();
    const { paymentIntentId: pi, clientSecret } = await checkout(h);
    stripe.down = true;
    const res = await h.call("GET", licensePath(pi, clientSecret));
    assert.equal(res.status, 502);
    assert.equal(res.body.error, "payment_provider_error");
  });

  test("live mode works the same against live keys", async () => {
    const { stripe, h } = setup({
      STRIPE_SECRET_KEY: "sk_live_51FakeKey",
      STRIPE_PUBLISHABLE_KEY: "pk_live_51FakeKey",
      LICENSE_SIGNING_KEY: "AAECAwQFBgcICQoLDA0ODxAREhMUFRYXGBkaGxwdHh8",
      SITE_URL: "https://copperwick.example",
      EMAIL_PROVIDER: "postmark",
      POSTMARK_TOKEN: "pm-token",
      EMAIL_FROM: "Copperwick <licenses@copperwick.example>",
    });
    const res = await h.call("POST", "/api/checkout", { body: { email: "ada@example.com" } });
    assert.equal(res.body.mode, "live");
    stripe.set(res.body.paymentIntentId, { status: "succeeded" });
    const lic = await h.call("GET", licensePath(res.body.paymentIntentId, res.body.clientSecret));
    assert.equal(lic.body.status, "ready");
    assert.equal((await h.store.getByPaymentIntent(res.body.paymentIntentId))?.mode, "live");
  });
});

describe("charge.refunded before the license exists (test mode)", () => {
  test("recorded after a Stripe lookup confirms it's a Copperwick payment; others ignored; Stripe down → 500", async () => {
    const { stripe, h } = setup();
    const ours = stripe.add({ id: "pi_RefundFirst00001", status: "succeeded", metadata: { product: "copperwick", email: "ada@example.com", major: "1" } });
    const theirs = stripe.add({ id: "pi_OtherProduct0001", status: "succeeded", metadata: { product: "other-app" } });

    assert.equal((await h.webhook(chargeRefundedEvent({ paymentIntentId: ours.id, amountRefunded: 3900 }))).status, 200);
    assert.equal((await h.store.getRefund(ours.id))?.status, "full");
    assert.equal((await h.webhook(chargeRefundedEvent({ paymentIntentId: theirs.id, amountRefunded: 3900 }))).body.ignored, "not a Copperwick payment");
    assert.equal(await h.store.getRefund(theirs.id), null);

    stripe.down = true;
    assert.equal((await h.webhook(chargeRefundedEvent({ paymentIntentId: "pi_Unreachable00001", amountRefunded: 100 }))).status, 500, "Stripe will retry");
    stripe.down = false;

    // The payment event arrives afterwards: issued already marked refunded, and no key is emailed.
    assert.equal((await h.webhook(succeededEvent({ id: ours.id, created: ours.created }))).status, 200);
    assert.equal((await h.store.getByPaymentIntent(ours.id))?.refund?.status, "full");
    assert.equal(h.mailer.sent.length, 0);
  });
});

describe("form encoding", () => {
  test("nested objects, escaping, skipped nulls", () => {
    assert.equal(
      formEncode({ amount: 3900, automatic_payment_methods: { enabled: true }, metadata: { name: "Zoë & Ōta", email: "a+b@x.co" }, skip: null, also: undefined }),
      "amount=3900&automatic_payment_methods[enabled]=true&metadata[name]=Zo%C3%AB%20%26%20%C5%8Cta&metadata[email]=a%2Bb%40x.co",
    );
  });
});
