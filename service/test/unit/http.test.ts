import assert from "node:assert/strict";
import { describe, test } from "node:test";
import worker from "../../src/index.ts";
import { MemoryKV } from "../../src/store.ts";
import { baseEnv, harness, SITE, stripeMockLikeFetch, TestContext } from "../helpers.ts";

describe("routing", () => {
  test("health", async () => {
    const res = await harness().call("GET", "/api/health");
    assert.equal(res.status, 200);
    assert.equal(res.text, '{"ok":true}');
    assert.equal(res.headers.get("cache-control"), "no-store");
    assert.equal(res.headers.get("content-type"), "application/json; charset=utf-8");
  });

  test("unknown paths → 404, wrong methods → 405 with Allow", async () => {
    const h = harness();
    assert.equal((await h.call("GET", "/api/nope")).status, 404);
    assert.equal((await h.call("GET", "/")).status, 404);
    const res = await h.call("DELETE", "/api/checkout");
    assert.equal(res.status, 405);
    assert.equal(res.headers.get("allow"), "POST, OPTIONS");
    assert.equal((await h.call("GET", "/api/webhook")).headers.get("allow"), "POST");
  });

  test("methods that are Object.prototype names are just unknown methods", async () => {
    const h = harness();
    for (const method of ["constructor", "toString", "__proto__", "hasOwnProperty"]) {
      for (const path of ["/api/webhook", "/api/checkout"]) {
        const res = await h.call(method, path);
        assert.equal(res.status, 405, `${method} ${path}`);
        assert.equal(res.text, '{"error":"method_not_allowed"}');
      }
    }
  });

  test("a trailing slash is tolerated", async () => {
    assert.equal((await harness().call("GET", "/api/health/")).status, 200);
  });

  test("/api/mock/complete does not exist unless MOCK_PAYMENTS=1", async () => {
    for (const mock of [undefined, "0", "false", ""]) {
      const h = harness({ env: { MOCK_PAYMENTS: mock, STRIPE_SECRET_KEY: "sk_test_abc", STRIPE_API_BASE: "https://api.stripe.test" } });
      const res = await h.call("POST", "/api/mock/complete", { body: { paymentIntentId: "pi_RnSyfkEeYxvUCBv" } });
      assert.equal(res.status, 404);
      assert.equal(res.text, '{"error":"not_found"}');
      assert.equal((await h.call("OPTIONS", "/api/mock/complete")).status, 404);
    }
  });

  test("the Workers default export serves requests", async () => {
    const res = await worker.fetch(new Request("https://license.example/api/health"), baseEnv({ LICENSES: new MemoryKV() }), new TestContext());
    assert.equal(res.status, 200);
    assert.deepEqual(await res.json(), { ok: true });
  });
});

describe("CORS", () => {
  test("allowed origin gets Access-Control-Allow-Origin; others get none", async () => {
    const h = harness();
    const ok = await h.call("GET", "/api/config", { origin: SITE });
    assert.equal(ok.headers.get("access-control-allow-origin"), SITE);
    assert.equal(ok.headers.get("vary"), "Origin");
    const other = await h.call("GET", "/api/config", { origin: "https://evil.example" });
    assert.equal(other.status, 200);
    assert.equal(other.headers.get("access-control-allow-origin"), null);
    const none = await h.call("GET", "/api/config", { origin: null });
    assert.equal(none.headers.get("access-control-allow-origin"), null);
  });

  test("error responses carry CORS headers too, so the page can read them", async () => {
    const res = await harness().call("POST", "/api/checkout", { body: { email: "nope" } });
    assert.equal(res.status, 400);
    assert.equal(res.headers.get("access-control-allow-origin"), SITE);
  });

  test("preflight: 204 for allowed origins, 403 otherwise", async () => {
    const h = harness();
    const ok = await h.call("OPTIONS", "/api/checkout", { headers: { "Access-Control-Request-Method": "POST", "Access-Control-Request-Headers": "content-type" } });
    assert.equal(ok.status, 204);
    assert.equal(ok.headers.get("access-control-allow-origin"), SITE);
    assert.equal(ok.headers.get("access-control-allow-methods"), "POST, OPTIONS");
    assert.equal(ok.headers.get("access-control-allow-headers"), "Content-Type");
    assert.equal(ok.headers.get("access-control-max-age"), "86400");
    const license = await h.call("OPTIONS", "/api/license");
    assert.equal(license.headers.get("access-control-allow-methods"), "GET, OPTIONS");
    const bad = await h.call("OPTIONS", "/api/checkout", { origin: "https://evil.example" });
    assert.equal(bad.status, 403);
    assert.equal(bad.headers.get("access-control-allow-origin"), null);
    const noOrigin = await h.call("OPTIONS", "/api/checkout", { origin: null });
    assert.equal(noOrigin.status, 403);
  });

  test("POSTs from a disallowed origin are refused before doing anything", async () => {
    const fetch = stripeMockLikeFetch();
    const h = harness({ fetch });
    for (const path of ["/api/checkout", "/api/recover", "/api/mock/complete"]) {
      const res = await h.call("POST", path, { origin: "https://evil.example", body: { email: "ada@example.com" } });
      assert.equal(res.status, 403, path);
      assert.equal(res.body.error, "origin_not_allowed");
    }
    assert.equal(fetch.calls.length, 0);
    await h.ctx.drain();
    assert.equal(h.mailer.sent.length, 0);
  });

  test("requests without an Origin (curl, servers) are allowed", async () => {
    const res = await harness({ fetch: stripeMockLikeFetch() }).call("POST", "/api/checkout", { origin: null, body: { email: "ada@example.com" } });
    assert.equal(res.status, 200);
    assert.equal(res.headers.get("access-control-allow-origin"), null);
  });

  test("several origins and the * wildcard", async () => {
    const h = harness({ env: { ALLOWED_ORIGINS: "https://a.example, https://b.example/" } });
    assert.equal((await h.call("GET", "/api/config", { origin: "https://b.example" })).headers.get("access-control-allow-origin"), "https://b.example");
    assert.equal((await h.call("GET", "/api/config", { origin: "https://c.example" })).headers.get("access-control-allow-origin"), null);
    const any = harness({ env: { ALLOWED_ORIGINS: "*" } });
    assert.equal((await any.call("GET", "/api/config", { origin: "https://c.example" })).headers.get("access-control-allow-origin"), "*");
  });

  test("the Stripe webhook never gets CORS headers", async () => {
    const res = await harness().call("POST", "/api/webhook", { origin: SITE, rawBody: "{}", headers: { "Content-Type": "application/json" } });
    assert.equal(res.status, 400);
    assert.equal(res.headers.get("access-control-allow-origin"), null);
  });
});

describe("unexpected failures", () => {
  test("a store outage is a generic 500 without internals", async () => {
    const kv = new MemoryKV();
    kv.get = async () => {
      throw new Error("KV exploded: secret internals");
    };
    const h = harness({ env: { LICENSES: kv }, fetch: stripeMockLikeFetch() });
    const res = await h.call("POST", "/api/mock/complete", { body: { paymentIntentId: "pi_RnSyfkEeYxvUCBv" } });
    assert.equal(res.status, 500);
    assert.deepEqual(res.body, { error: "internal_error", message: "Something went wrong on our side. Please try again in a minute." });
    assert.equal(res.headers.get("access-control-allow-origin"), SITE);
  });

  test("a missing LICENSES binding is reported as misconfiguration", async () => {
    const h = harness({ env: { LICENSES: undefined }, fetch: stripeMockLikeFetch() });
    const res = await h.call("POST", "/api/checkout", { body: { email: "ada@example.com" } });
    assert.equal(res.status, 500);
    assert.equal(res.body.error, "server_misconfigured");
    assert.match(res.body.message, /LICENSES KV namespace binding is missing/);
  });
});
