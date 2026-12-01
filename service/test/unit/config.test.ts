import assert from "node:assert/strict";
import { describe, test } from "node:test";
import { ConfigError, type Env, loadConfig, TEST_LICENSE_SEED } from "../../src/config.ts";
import { baseEnv, harness, TEST_PUBLIC_KEY, TEST_SEED } from "../helpers.ts";

const problems = (env: Env, needs: Parameters<typeof loadConfig>[1] = []): string[] => {
  try {
    loadConfig(env, needs);
    return [];
  } catch (err) {
    assert.ok(err instanceof ConfigError);
    return err.problems;
  }
};

const testMode = { MOCK_PAYMENTS: undefined, STRIPE_SECRET_KEY: "sk_test_51Abc", STRIPE_PUBLISHABLE_KEY: "pk_test_51Abc", STRIPE_API_BASE: undefined } satisfies Partial<Env>;
const liveMode = { MOCK_PAYMENTS: undefined, STRIPE_SECRET_KEY: "sk_live_51Abc", STRIPE_PUBLISHABLE_KEY: "pk_live_51Abc", STRIPE_API_BASE: undefined } satisfies Partial<Env>;

describe("mode", () => {
  test("mock only for exactly MOCK_PAYMENTS=1, else from the secret key prefix", () => {
    assert.equal(loadConfig(baseEnv(), []).mode, "mock");
    assert.equal(loadConfig(baseEnv({ MOCK_PAYMENTS: " 1 " }), []).mode, "mock");
    for (const v of ["true", "yes", "01", "0", ""]) assert.equal(loadConfig(baseEnv({ MOCK_PAYMENTS: v }), []).mode, "test", v);
    assert.equal(loadConfig(baseEnv(testMode), []).mode, "test");
    assert.equal(loadConfig(baseEnv(liveMode), []).mode, "live");
    assert.equal(loadConfig(baseEnv({ ...testMode, STRIPE_SECRET_KEY: "rk_test_51Abc" }), []).mode, "test");
    assert.equal(loadConfig(baseEnv({ ...liveMode, STRIPE_SECRET_KEY: "rk_live_51Abc" }), []).mode, "live");
    assert.equal(loadConfig(baseEnv({ ...testMode, MOCK_PAYMENTS: "0" }), []).mode, "test");
  });

  test("a missing, unrecognised or malformed secret key is a configuration error", () => {
    assert.match(problems(baseEnv({ ...testMode, STRIPE_SECRET_KEY: undefined })).join(), /STRIPE_SECRET_KEY is not set/);
    assert.match(problems(baseEnv({ ...testMode, STRIPE_SECRET_KEY: "pk_test_oops" })).join(), /must be a Stripe secret or restricted key/);
    // An embedded line break would otherwise surface in a fetch header error (and so in logs).
    for (const key of ["sk_live_abc\ndef", "sk_test_abc def", "sk_test_"]) {
      assert.match(problems(baseEnv({ ...testMode, STRIPE_SECRET_KEY: key })).join(), /no spaces or line breaks/, JSON.stringify(key));
    }
    assert.deepEqual(problems(baseEnv({ ...testMode, STRIPE_SECRET_KEY: "  sk_test_51Abc\n" })), [], "surrounding whitespace is trimmed");
  });

  test("MOCK_PAYMENTS=1 refuses a live key and any non-local Stripe API base", () => {
    assert.match(problems(baseEnv({ STRIPE_SECRET_KEY: "sk_live_abc" })).join(), /cannot be combined with a live/);
    assert.match(problems(baseEnv({ STRIPE_API_BASE: "https://api.stripe.com" }), ["stripe"]).join(), /requires STRIPE_API_BASE to point at a local stripe-mock/);
    assert.deepEqual(problems(baseEnv({ STRIPE_API_BASE: "http://127.0.0.1:4611" }), ["stripe"]), []);
  });

  test("a mock-mode service pointed at real Stripe refuses every payment path, webhook included", async () => {
    const h = harness({ env: { STRIPE_API_BASE: "https://api.stripe.com" } });
    assert.equal((await h.call("POST", "/api/checkout", { body: { email: "ada@example.com" } })).status, 500);
    assert.equal((await h.call("GET", "/api/license?payment_intent=pi_RnSyfkEeYxvUCBv&payment_intent_client_secret=pi_RnSyfkEeYxvUCBv_secret_abcdefgh")).status, 500);
    assert.equal((await h.call("POST", "/api/mock/complete", { body: { paymentIntentId: "pi_RnSyfkEeYxvUCBv" } })).status, 500);
    const hook = await h.webhook({ id: "evt_1", type: "payment_intent.succeeded", livemode: true, data: { object: {} } });
    assert.equal(hook.status, 500);
    assert.match(hook.body.message, /local stripe-mock/);
  });

  test("live mode requires https to Stripe and refuses the public test signing key", () => {
    assert.match(problems(baseEnv({ ...liveMode, STRIPE_API_BASE: "http://localhost:4611" }), ["stripe"]).join(), /https/);
    assert.match(problems(baseEnv({ ...liveMode, LICENSE_SIGNING_KEY: TEST_LICENSE_SEED }), ["license"]).join(), /public test key/);
    // Compared as bytes, so a padded spelling of the same seed is refused too.
    assert.match(problems(baseEnv({ ...liveMode, LICENSE_SIGNING_KEY: `${TEST_LICENSE_SEED}=` }), ["license"]).join(), /public test key/);
    assert.equal(TEST_LICENSE_SEED, TEST_SEED);
    assert.deepEqual(problems(baseEnv({ ...testMode, LICENSE_SIGNING_KEY: TEST_LICENSE_SEED }), ["license"]), []);
  });
});

describe("GET /api/config", () => {
  test("mock mode: contract shape, publishableKey null", async () => {
    const res = await harness().call("GET", "/api/config");
    assert.equal(res.status, 200);
    assert.equal(
      res.text,
      '{"mode":"mock","publishableKey":null,"currency":"usd","launchPriceCents":3900,"regularPriceCents":5900,"refundDays":14,"product":"Copperwick","majorVersion":1}',
    );
  });

  test("test and live modes return the matching publishable key", async () => {
    assert.equal((await harness({ env: testMode }).call("GET", "/api/config")).body.publishableKey, "pk_test_51Abc");
    const live = await harness({ env: liveMode }).call("GET", "/api/config");
    assert.equal(live.body.mode, "live");
    assert.equal(live.body.publishableKey, "pk_live_51Abc");
  });

  test("prices come from PRICE_CENTS / REGULAR_PRICE_CENTS", async () => {
    const res = await harness({ env: { PRICE_CENTS: "5900", REGULAR_PRICE_CENTS: "5900" } }).call("GET", "/api/config");
    assert.equal(res.body.launchPriceCents, 5900);
    assert.equal(res.body.regularPriceCents, 5900);
  });

  test("bad prices and mismatched keys are 500 server_misconfigured", async () => {
    for (const env of [
      { PRICE_CENTS: "39.00" },
      { PRICE_CENTS: "10" },
      { PRICE_CENTS: "6900" },
      { ...testMode, STRIPE_PUBLISHABLE_KEY: "pk_live_51Abc" },
      { ...liveMode, STRIPE_PUBLISHABLE_KEY: undefined },
      { ALLOWED_ORIGINS: "https://example.com/path" },
    ] satisfies Partial<Env>[]) {
      const res = await harness({ env }).call("GET", "/api/config");
      assert.equal(res.status, 500, JSON.stringify(env));
      assert.equal(res.body.error, "server_misconfigured");
      assert.match(res.body.message, /^Server configuration problem: /);
    }
  });
});

describe("configuration errors never leak secret values", () => {
  test("names variables, never values", async () => {
    const secretish = {
      MOCK_PAYMENTS: "1",
      STRIPE_SECRET_KEY: "sk_live_TOPSECRETVALUE123",
      LICENSE_SIGNING_KEY: "TOPSECRETVALUE-not-a-seed",
      LICENSE_ID_SALT: "short",
      STRIPE_WEBHOOK_SECRET: "TOPSECRETVALUE",
      RESEND_API_KEY: "re_TOPSECRETVALUE",
      EMAIL_PROVIDER: "resend",
    } satisfies Partial<Env>;
    const h = harness({ env: secretish });
    for (const [method, path, body] of [
      ["GET", "/api/config", undefined],
      ["POST", "/api/checkout", { email: "ada@example.com" }],
      ["POST", "/api/recover", { email: "ada@example.com" }],
      ["POST", "/api/mock/complete", { paymentIntentId: "pi_RnSyfkEeYxvUCBv" }],
    ] as const) {
      const res = await h.call(method, path, body === undefined ? {} : { body });
      assert.equal(res.status, 500, path);
      assert.equal(res.body.error, "server_misconfigured");
      assert.doesNotMatch(res.text, /TOPSECRETVALUE/, path);
      assert.match(res.body.message, /STRIPE_SECRET_KEY|LICENSE_SIGNING_KEY|MOCK_PAYMENTS/);
    }
    const webhook = await h.webhook({ id: "evt_1" }, { signature: "t=1,v1=00" });
    assert.equal(webhook.status, 500);
    assert.doesNotMatch(webhook.text, /TOPSECRETVALUE/);
    assert.doesNotMatch(JSON.stringify(h.logs), /TOPSECRETVALUE/);
  });

  test("each path checks what it needs", () => {
    const missing = baseEnv({ LICENSE_SIGNING_KEY: undefined, LICENSE_ID_SALT: undefined, SITE_URL: undefined });
    assert.deepEqual(problems(missing, ["stripe"]), []);
    assert.equal(problems(missing, ["license"]).length, 2);
    assert.match(problems(missing, ["site"]).join(), /SITE_URL is not set/);
    assert.match(problems(baseEnv({ STRIPE_WEBHOOK_SECRET: "nope" }), ["webhookSecret"]).join(), /whsec_/);
    assert.match(problems(baseEnv({ EMAIL_PROVIDER: "carrier-pigeon" }), ["mail"]).join(), /EMAIL_PROVIDER must be one of/);
    assert.match(problems(baseEnv({ EMAIL_PROVIDER: "postmark" }), ["mail"]).join(), /POSTMARK_TOKEN/);
    assert.match(problems(baseEnv({ EMAIL_PROVIDER: "webhook" }), ["mail"]).join(), /EMAIL_WEBHOOK_URL/);
    assert.match(problems(baseEnv({ ...liveMode, EMAIL_PROVIDER: "webhook", EMAIL_WEBHOOK_URL: "http://example.com/hook" }), ["mail"]).join(), /https/);
    assert.match(problems(baseEnv({ EMAIL_FROM: "Copperwick <a@b.co>\r\nBcc: x@y.z" }), ["mail"]).join(), /EMAIL_FROM/);
    assert.deepEqual(problems(baseEnv({ EMAIL_PROVIDER: "resend", RESEND_API_KEY: "re_x", EMAIL_FROM: "Copperwick <licenses@copperwick.app>" }), ["mail"]), []);
    assert.match(problems(baseEnv({ ...liveMode, EMAIL_PROVIDER: "console" }), ["mail"]).join(), /console only logs/);
    assert.match(problems(baseEnv({ ...liveMode, EMAIL_PROVIDER: undefined }), ["mail"]).join(), /console only logs/);
  });

  test("site links default to SITE_URL/recover/ unless RECOVER_URL is set", () => {
    assert.deepEqual(loadConfig(baseEnv({ SITE_URL: "https://example.com/copperwick/" }), ["site"]).site, {
      siteUrl: "https://example.com/copperwick",
      recoverUrl: "https://example.com/copperwick/recover/",
    });
    assert.equal(loadConfig(baseEnv({ RECOVER_URL: "https://example.com/lost-key" }), ["site"]).site.recoverUrl, "https://example.com/lost-key");
  });
});

describe("LICENSE_PUBLIC_KEY guard", () => {
  test("a signing key that doesn't match LICENSE_PUBLIC_KEY refuses to issue", async () => {
    const h = harness({ env: { LICENSE_PUBLIC_KEY: "ZlOX1uXX2aFM1r3mfPwKt2laiDZ0vGldNNBV4_F3Q5s" } });
    const res = await h.webhook({ id: "evt_x", type: "payment_intent.succeeded", livemode: false, data: { object: { id: "pi_GuardTest0001", object: "payment_intent", status: "succeeded", created: 1764504000, metadata: { product: "copperwick", email: "a@example.com" }, amount: 3900, currency: "usd" } } });
    assert.equal(res.status, 500);
    assert.match(res.body.message, /does not match LICENSE_PUBLIC_KEY/);
    assert.equal(await h.store.getByPaymentIntent("pi_GuardTest0001"), null);
  });

  test("a matching LICENSE_PUBLIC_KEY issues normally", async () => {
    const h = harness({ env: { LICENSE_PUBLIC_KEY: TEST_PUBLIC_KEY } });
    const res = await h.webhook({ id: "evt_y", type: "payment_intent.succeeded", livemode: false, data: { object: { id: "pi_GuardTest0002", object: "payment_intent", status: "succeeded", created: 1764504000, metadata: { product: "copperwick", email: "a@example.com" }, amount: 3900, currency: "usd" } } });
    assert.equal(res.status, 200);
    assert.ok(await h.store.getByPaymentIntent("pi_GuardTest0002"));
  });
});
