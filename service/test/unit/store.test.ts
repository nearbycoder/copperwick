import assert from "node:assert/strict";
import { describe, test } from "node:test";
import { KvLicenseStore, type LicenseCore, MemoryKV } from "../../src/store.ts";

const record = (id: string, email: string, issuedAt: string): LicenseCore => ({
  licenseId: id,
  paymentIntentId: `pi_${id}`,
  key: `CW1-${id}`,
  email,
  emailLower: email.toLowerCase(),
  name: null,
  iat: issuedAt.slice(0, 10),
  issuedAt,
  mode: "mock",
  amountCents: 3900,
  currency: "usd",
});

describe("MemoryKV", () => {
  test("TTL expiry, prefix listing in key order, pagination", async () => {
    let now = 0;
    const kv = new MemoryKV(() => now);
    await kv.put("a:1", "x", { expirationTtl: 60 });
    await kv.put("a:3", "y");
    await kv.put("a:2", "z");
    await kv.put("b:1", "w");
    assert.deepEqual((await kv.list({ prefix: "a:" })).keys.map((k) => k.name), ["a:1", "a:2", "a:3"]);
    const page1 = await kv.list({ prefix: "a:", limit: 2 });
    assert.equal(page1.list_complete, false);
    const page2 = await kv.list({ prefix: "a:", limit: 2, cursor: page1.cursor! });
    assert.deepEqual(page2.keys.map((k) => k.name), ["a:3"]);
    assert.equal(page2.list_complete, true);
    now = 61_000;
    assert.equal(await kv.get("a:1"), null);
    assert.deepEqual((await kv.list({ prefix: "a:" })).keys.map((k) => k.name), ["a:2", "a:3"]);
    await kv.delete("a:2");
    assert.equal(await kv.get("a:2"), null);
  });
});

describe("KvLicenseStore", () => {
  test("indexes by PaymentIntent, id and lower-cased email", async () => {
    const kv = new MemoryKV();
    const store = new KvLicenseStore(kv);
    await store.insert(record("lic_B", "Ada@Example.com", "2026-11-30T10:00:00.000Z"));
    await store.insert(record("lic_A", "ada@example.com", "2026-11-29T10:00:00.000Z"));
    await store.insert(record("lic_C", "ada@example.co", "2026-11-30T11:00:00.000Z"));
    assert.equal((await store.getByPaymentIntent("pi_lic_B"))?.licenseId, "lic_B");
    assert.equal((await store.getById("lic_A"))?.email, "ada@example.com");
    assert.deepEqual((await store.listByEmail("ADA@example.COM")).map((r) => r.licenseId), ["lic_A", "lic_B"], "oldest first, prefix-safe");
    assert.deepEqual(kv.keys(), [
      "email:ada@example.co:lic_C",
      "email:ada@example.com:lic_A",
      "email:ada@example.com:lic_B",
      "lic:lic_A",
      "lic:lic_B",
      "lic:lic_C",
      "pi:pi_lic_A",
      "pi:pi_lic_B",
      "pi:pi_lic_C",
    ]);
  });

  test("emailed/refund state lives in its own keys, so a late re-insert can't erase it", async () => {
    const kv = new MemoryKV();
    const store = new KvLicenseStore(kv);
    const r = record("lic_A", "ada@example.com", "2026-11-29T10:00:00.000Z");
    await store.insert(r);
    assert.deepEqual([(await store.getById("lic_A"))?.emailedAt, (await store.getById("lic_A"))?.refund], [null, null]);
    await store.markEmailed("lic_A", "2026-11-29T10:00:01.000Z");
    await store.setRefund("pi_lic_A", { status: "partial", amountRefundedCents: 100, chargeId: "ch_1", updatedAt: "2026-11-30T00:00:00.000Z" });
    await store.insert({ ...r, issuedAt: "2026-11-29T10:00:05.000Z" }); // a racing issuer's stale write
    const after = await store.getByPaymentIntent("pi_lic_A");
    assert.equal(after?.emailedAt, "2026-11-29T10:00:01.000Z");
    assert.equal(after?.refund?.amountRefundedCents, 100);
    assert.equal(after?.key, "CW1-lic_A");
    assert.deepEqual(kv.keys(), ["email:ada@example.com:lic_A", "emailed:lic_A", "lic:lic_A", "pi:pi_lic_A", "refund:pi_lic_A"]);
  });

  test("a refund can be recorded before the license exists", async () => {
    const store = new KvLicenseStore(new MemoryKV());
    await store.setRefund("pi_lic_B", { status: "full", amountRefundedCents: 3900, chargeId: "ch_2", updatedAt: "2026-11-30T00:00:00.000Z" });
    await store.insert(record("lic_B", "ada@example.com", "2026-11-30T00:00:01.000Z"));
    assert.equal((await store.getById("lic_B"))?.refund?.status, "full");
  });

  test("sliding-window rate limit with KV TTL", async () => {
    let now = 1_000_000;
    const kv = new MemoryKV(() => now);
    const store = new KvLicenseStore(kv);
    const hit = () => store.rateLimit("t", 2, 3600, now);
    assert.equal(await hit(), true);
    now += 1000;
    assert.equal(await hit(), true);
    assert.equal(await hit(), false);
    assert.equal(await hit(), false, "refused hits are not recorded");
    now += 3600_000 - 500;
    assert.equal(await hit(), true, "first hit left the window");
    assert.equal(await hit(), false);
    now += 10 * 3600_000;
    assert.equal(await kv.get("rl:t"), null, "counter expires with the KV TTL");
  });
});
