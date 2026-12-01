import assert from "node:assert/strict";
import { describe, test } from "node:test";
import { normalizeEmail, normalizeName } from "../../src/validate.ts";
import { harness, licensePath, stripeMockLikeFetch } from "../helpers.ts";

const ch = (code: number) => String.fromCharCode(code);

describe("email validation", () => {
  test("accepts ordinary addresses (trimmed, case kept)", () => {
    for (const email of [
      "ada@example.com",
      "Ada.Lovelace@Example.COM",
      "o'brien+copperwick@mail.example.co.uk",
      "x_y-z@sub-domain.example.io",
      "a@b.co",
      "user@xn--bcher-kva.example",
      `${"a".repeat(64)}@example.com`,
    ]) {
      assert.equal(normalizeEmail(email), email, email);
    }
    assert.equal(normalizeEmail("  ada@example.com \n"), "ada@example.com");
  });

  test("rejects malformed, oversized and non-string input", () => {
    for (const email of [
      "",
      "ada",
      "ada@",
      "@example.com",
      "ada@example",
      "ada@example.c",
      "ada@@example.com",
      "ada@exa mple.com",
      "ada lovelace@example.com",
      "ada..l@example.com",
      ".ada@example.com",
      "ada.@example.com",
      "ada@-example.com",
      "ada@example-.com",
      "ada@example..com",
      "ada@example.com.",
      "ada@example.123",
      '"ada"@example.com',
      "ada<x>@example.com",
      "ada@example.com\r\nBcc: eve@example.com",
      `ada@example.com${ch(0)}`,
      "zoë@example.com",
      "ada@exämple.com",
      `${"a".repeat(65)}@example.com`,
      `a@${"b".repeat(250)}.com`,
      `${"a".repeat(1000)}@example.com`,
    ]) {
      assert.equal(normalizeEmail(email), null, JSON.stringify(email).slice(0, 60));
    }
    for (const v of [undefined, null, 42, {}, ["ada@example.com"], true]) assert.equal(normalizeEmail(v), null);
  });
});

describe("name validation", () => {
  test("absent or blank → null", () => {
    for (const v of [undefined, null, "", "   ", "\n\t"]) assert.deepEqual(normalizeName(v), { ok: true, name: null });
  });

  test("trims, collapses whitespace, NFC-normalises; keeps any script and emoji", () => {
    assert.deepEqual(normalizeName("  Ada   Lovelace "), { ok: true, name: "Ada Lovelace" });
    assert.deepEqual(normalizeName("Ada\nLovelace"), { ok: true, name: "Ada Lovelace" });
    assert.deepEqual(normalizeName("Zoë"), { ok: true, name: "Zoë" });
    assert.deepEqual(normalizeName("山田 太郎"), { ok: true, name: "山田 太郎" });
    assert.deepEqual(normalizeName("Ada 👩🏽‍💻"), { ok: true, name: "Ada 👩🏽‍💻" });
    const hundred = "é".repeat(100);
    assert.deepEqual(normalizeName(hundred), { ok: true, name: hundred });
  });

  test("rejects too long, control characters, bidi overrides, lone surrogates, non-strings", () => {
    for (const v of [
      "a".repeat(101),
      "😀".repeat(101),
      `Ada${ch(0)}`,
      `Ada${ch(0x1b)}[31m`,
      `Ada${ch(0x7f)}`,
      `Ada${ch(0x202e)}ecalevoL`,
      `Ada${ch(0x2066)}x`,
      `Ada${ch(0x200f)}`,
      `Ada${ch(0xd800)}`,
      `Ada${ch(0xdc00)}x`,
      42,
      {},
      ["Ada"],
    ]) {
      assert.deepEqual(normalizeName(v), { ok: false }, JSON.stringify(v).slice(0, 40));
    }
  });
});

describe("POST /api/checkout input handling", () => {
  test("invalid email → 400 invalid_email with a message", async () => {
    const h = harness({ fetch: stripeMockLikeFetch() });
    for (const body of [{}, { email: "nope" }, { email: 42 }, { email: "ada@example.com\r\n" + "Bcc: x@y.z" }]) {
      const res = await h.call("POST", "/api/checkout", { body });
      assert.equal(res.status, 400);
      assert.equal(res.body.error, "invalid_email");
      assert.equal(typeof res.body.message, "string");
    }
  });

  test("invalid name → 400 invalid_name", async () => {
    const res = await harness({ fetch: stripeMockLikeFetch() }).call("POST", "/api/checkout", { body: { email: "ada@example.com", name: "x".repeat(101) } });
    assert.equal(res.status, 400);
    assert.equal(res.body.error, "invalid_name");
  });

  test("non-JSON, wrong content type, arrays, oversized bodies", async () => {
    const h = harness({ fetch: stripeMockLikeFetch() });
    const notJson = await h.call("POST", "/api/checkout", { rawBody: "email=ada@example.com", headers: { "Content-Type": "application/x-www-form-urlencoded" } });
    assert.equal(notJson.status, 415);
    assert.equal(notJson.body.error, "unsupported_media_type");
    const textPlain = await h.call("POST", "/api/checkout", { rawBody: '{"email":"ada@example.com"}', headers: { "Content-Type": "text/plain" } });
    assert.equal(textPlain.status, 415);
    const broken = await h.call("POST", "/api/checkout", { rawBody: '{"email":', headers: { "Content-Type": "application/json" } });
    assert.equal(broken.status, 400);
    assert.equal(broken.body.error, "invalid_json");
    const array = await h.call("POST", "/api/checkout", { body: ["ada@example.com"] });
    assert.equal(array.status, 400);
    const huge = await h.call("POST", "/api/checkout", { body: { email: "ada@example.com", pad: "x".repeat(9000) } });
    assert.equal(huge.status, 413);
    assert.equal(huge.body.error, "payload_too_large");
    const declared = await h.call("POST", "/api/checkout", { rawBody: "{}", headers: { "Content-Type": "application/json", "Content-Length": "999999" } });
    assert.equal(declared.status, 413);
    assert.equal(h.kv.size, 0);
  });

  test("charset parameter on the content type is fine; unknown fields are ignored", async () => {
    const h = harness({ fetch: stripeMockLikeFetch() });
    const res = await h.call("POST", "/api/checkout", {
      rawBody: JSON.stringify({ email: "ada@example.com", name: "Ada", amount: 1, admin: true }),
      headers: { "Content-Type": "application/json; charset=utf-8" },
    });
    assert.equal(res.status, 200);
    assert.equal(res.body.amountCents, 3900);
  });
});

describe("GET /api/license input handling", () => {
  test("malformed or missing parameters get the same 404 as an unknown PaymentIntent", async () => {
    const h = harness();
    const expected = '{"error":"not_found"}';
    for (const path of [
      "/api/license",
      "/api/license?payment_intent=pi_RnSyfkEeYxvUCBv",
      licensePath("pi_RnSyfkEeYxvUCBv", "nope"),
      licensePath("ch_123", "ch_123_secret_abc"),
      licensePath("pi_RnSyfkEeYxvUCBv", `pi_RnSyfkEeYxvUCBv_secret_${"a".repeat(500)}`),
      licensePath("pi_RnSyfkEeYxvUCBv", "pi_RnSyfkEeYxvUCBv_secret_abcdefghij"),
      licensePath("pi_../../etc", "pi_x_secret_y"),
    ]) {
      const res = await h.call("GET", path);
      assert.equal(res.status, 404, path);
      assert.equal(res.text, expected, path);
    }
  });
});
