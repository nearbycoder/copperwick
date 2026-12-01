import assert from "node:assert/strict";
import { describe, test } from "node:test";
import { utf8 } from "../../src/encoding.ts";
import { parseSignatureHeader, signStripePayload, verifyStripeSignature } from "../../src/stripe-signature.ts";
import { harness, stripeSignatureHeader, succeededEvent, WEBHOOK_SECRET } from "../helpers.ts";

const SECRET = WEBHOOK_SECRET;
const NOW = 1_764_504_000; // 2025-11-30T12:00:00Z
const BODY = '{"id":"evt_1","object":"event","type":"payment_intent.succeeded"}';

describe("Stripe webhook signature verification", () => {
  test("accepts a valid signature (computed independently with node:crypto)", async () => {
    const header = stripeSignatureHeader(SECRET, BODY, NOW);
    assert.deepEqual(await verifyStripeSignature(header, utf8(BODY), SECRET, NOW), { ok: true, timestamp: NOW });
  });

  test("signStripePayload produces exactly Stripe's header format", async () => {
    assert.equal(await signStripePayload(SECRET, utf8(BODY), NOW), stripeSignatureHeader(SECRET, BODY, NOW));
  });

  test("rejects a tampered body", async () => {
    const header = stripeSignatureHeader(SECRET, BODY, NOW);
    const tampered = BODY.replace("evt_1", "evt_2");
    assert.deepEqual(await verifyStripeSignature(header, utf8(tampered), SECRET, NOW), { ok: false, reason: "signature_mismatch" });
    // Even one extra byte of whitespace.
    assert.equal((await verifyStripeSignature(header, utf8(`${BODY} `), SECRET, NOW)).ok, false);
  });

  test("rejects a signature made with a different secret", async () => {
    const header = stripeSignatureHeader("whsec_someone_else_0123456789", BODY, NOW);
    assert.deepEqual(await verifyStripeSignature(header, utf8(BODY), SECRET, NOW), { ok: false, reason: "signature_mismatch" });
  });

  test("rejects a timestamp older than the 300 s tolerance, accepts the boundary", async () => {
    const old = stripeSignatureHeader(SECRET, BODY, NOW - 301);
    assert.deepEqual(await verifyStripeSignature(old, utf8(BODY), SECRET, NOW), { ok: false, reason: "timestamp_out_of_tolerance" });
    const edge = stripeSignatureHeader(SECRET, BODY, NOW - 300);
    assert.equal((await verifyStripeSignature(edge, utf8(BODY), SECRET, NOW)).ok, true);
  });

  test("rejects a timestamp too far in the future", async () => {
    const future = stripeSignatureHeader(SECRET, BODY, NOW + 301);
    assert.deepEqual(await verifyStripeSignature(future, utf8(BODY), SECRET, NOW), { ok: false, reason: "timestamp_out_of_tolerance" });
    const edge = stripeSignatureHeader(SECRET, BODY, NOW + 300);
    assert.equal((await verifyStripeSignature(edge, utf8(BODY), SECRET, NOW)).ok, true);
  });

  test("the timestamp is part of what is signed (replaying with a fresh t fails)", async () => {
    const original = stripeSignatureHeader(SECRET, BODY, NOW - 1000);
    const v1 = original.split("v1=")[1];
    assert.equal((await verifyStripeSignature(`t=${NOW},v1=${v1}`, utf8(BODY), SECRET, NOW)).ok, false);
  });

  test("accepts any matching v1 among several (secret rolling), in any position", async () => {
    const good = stripeSignatureHeader(SECRET, BODY, NOW).split("v1=")[1]!;
    const bad = stripeSignatureHeader("whsec_old_secret_0123456789", BODY, NOW).split("v1=")[1]!;
    for (const header of [`t=${NOW},v1=${bad},v1=${good}`, `t=${NOW},v1=${good},v1=${bad}`, `t=${NOW},v0=${bad},v1=${bad},v1=${good}`]) {
      assert.equal((await verifyStripeSignature(header, utf8(BODY), SECRET, NOW)).ok, true, header);
    }
    assert.deepEqual(await verifyStripeSignature(`t=${NOW},v1=${bad},v1=${bad}`, utf8(BODY), SECRET, NOW), { ok: false, reason: "signature_mismatch" });
  });

  test("v0 (or other schemes) alone is not enough", async () => {
    const sig = stripeSignatureHeader(SECRET, BODY, NOW).split("v1=")[1]!;
    assert.deepEqual(await verifyStripeSignature(`t=${NOW},v0=${sig}`, utf8(BODY), SECRET, NOW), { ok: false, reason: "no_v1_signature" });
    assert.deepEqual(await verifyStripeSignature(`t=${NOW},v2=${sig}`, utf8(BODY), SECRET, NOW), { ok: false, reason: "no_v1_signature" });
  });

  test("tolerates spaces around items; rejects missing or malformed headers", async () => {
    const sig = stripeSignatureHeader(SECRET, BODY, NOW).split("v1=")[1]!;
    assert.equal((await verifyStripeSignature(` t=${NOW} , v1=${sig} `, utf8(BODY), SECRET, NOW)).ok, true);
    assert.deepEqual(await verifyStripeSignature(null, utf8(BODY), SECRET, NOW), { ok: false, reason: "missing_header" });
    assert.deepEqual(await verifyStripeSignature("", utf8(BODY), SECRET, NOW), { ok: false, reason: "missing_header" });
    for (const header of [`v1=${sig}`, `t=abc,v1=${sig}`, `t=${NOW},t=${NOW},v1=${sig}`, "garbage", `t=${NOW},v1=${sig},${"x=1,".repeat(40)}`, `t=${NOW},v1=${"a".repeat(5000)}`]) {
      assert.deepEqual(await verifyStripeSignature(header, utf8(BODY), SECRET, NOW), { ok: false, reason: "malformed_header" }, header.slice(0, 60));
    }
  });

  test("non-hex or wrong-length v1 values never match", async () => {
    assert.equal((await verifyStripeSignature(`t=${NOW},v1=zz${"0".repeat(62)}`, utf8(BODY), SECRET, NOW)).ok, false);
    assert.equal((await verifyStripeSignature(`t=${NOW},v1=abcd`, utf8(BODY), SECRET, NOW)).ok, false);
    assert.equal(parseSignatureHeader(`t=${NOW},v1=abcd`)?.v1.length, 0);
  });

  test("works on exact bytes, including non-ASCII payloads", async () => {
    const body = '{"name":"Zoë Ångström-Ōta"}';
    const header = stripeSignatureHeader(SECRET, Buffer.from(body, "utf8"), NOW);
    assert.equal((await verifyStripeSignature(header, utf8(body), SECRET, NOW)).ok, true);
  });
});

describe("POST /api/webhook signature enforcement", () => {
  test("valid signature → 200; bad signature, wrong secret, stale timestamp → 400 and nothing issued", async () => {
    const h = harness({ env: { MOCK_PAYMENTS: "0", STRIPE_SECRET_KEY: "sk_test_abc", STRIPE_API_BASE: "https://api.stripe.test" } });
    const event = succeededEvent({ id: "pi_SigTest000001" });

    const wrongSecret = await h.webhook(event, { secret: "whsec_not_the_right_one_123" });
    assert.equal(wrongSecret.status, 400);
    assert.deepEqual(wrongSecret.body, { error: "invalid_signature", message: "Webhook signature verification failed." });

    const stale = await h.webhook(event, { timestamp: Math.floor(h.clock.now / 1000) - 600 });
    assert.equal(stale.status, 400);

    const raw = JSON.stringify(event);
    const tampered = await h.call("POST", "/api/webhook", {
      rawBody: raw.replace("ada@example.com", "eve@example.com"),
      origin: null,
      headers: { "Stripe-Signature": stripeSignatureHeader(WEBHOOK_SECRET, raw, Math.floor(h.clock.now / 1000)) },
    });
    assert.equal(tampered.status, 400);

    const unsigned = await h.call("POST", "/api/webhook", { rawBody: raw, origin: null });
    assert.equal(unsigned.status, 400);

    assert.equal(await h.store.getByPaymentIntent("pi_SigTest000001"), null);
    assert.equal(h.mailer.sent.length, 0);

    const ok = await h.webhook(event);
    assert.equal(ok.status, 200);
    assert.ok(await h.store.getByPaymentIntent("pi_SigTest000001"));
  });

  test("signed garbage → 400 invalid_payload; oversized body → 413", async () => {
    const h = harness();
    const res = await h.webhook("[1,2,3]");
    assert.equal(res.status, 400);
    assert.equal(res.body.error, "invalid_payload");
    const big = `{"pad":"${"x".repeat(300 * 1024)}"}`;
    const tooBig = await h.webhook(big);
    assert.equal(tooBig.status, 413);
  });
});
