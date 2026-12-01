import assert from "node:assert/strict";
import { describe, test } from "node:test";
import { base64UrlDecode, base64UrlEncode, crockfordBase32, fromUtf8, utf8 } from "../../src/encoding.ts";
import {
  activationLink,
  decodeSeed,
  deriveLicenseId,
  importSigningKey,
  isoDate,
  type LicensePayload,
  publicKeyForSeed,
  serializePayload,
  signLicense,
} from "../../src/license.ts";
import { TEST_PUBLIC_KEY, TEST_SEED, VECTORS } from "../helpers.ts";

describe("license keys match the Rust reference (crates/cw-license/testdata/vectors.json)", () => {
  test("the vectors file has the expected test key and cases", () => {
    assert.equal(VECTORS.test_public_key, TEST_PUBLIC_KEY);
    assert.equal(VECTORS.licenses.length, 3);
  });

  for (const vector of VECTORS.licenses) {
    const payload = vector.payload as unknown as LicensePayload;
    test(`${payload.id}: signs to the exact key and activation link`, async () => {
      const key = await signLicense(payload, await importSigningKey(TEST_SEED));
      assert.equal(key, vector.key);
      assert.equal(activationLink(key), vector.activation_link);
    });

    test(`${payload.id}: payload bytes are the reference serialisation`, () => {
      const encoded = vector.key.slice("CW1-".length, vector.key.lastIndexOf("."));
      const bytes = base64UrlDecode(encoded)!;
      assert.equal(serializePayload(payload), fromUtf8(bytes));
      assert.equal(base64UrlEncode(utf8(serializePayload(payload))), encoded);
    });

    test(`${payload.id}: signature verifies with the published test public key`, async () => {
      const [, body] = vector.key.split("CW1-");
      const [p, s] = body!.split(".");
      const pub = await crypto.subtle.importKey("raw", base64UrlDecode(TEST_PUBLIC_KEY)!, { name: "Ed25519" }, false, ["verify"]);
      assert.equal(await crypto.subtle.verify({ name: "Ed25519" }, pub, base64UrlDecode(s!)!, base64UrlDecode(p!)!), true);
    });
  }

  test("field order is v,p,id,e,n,ed,mv,iat and `n` is omitted (not null) when there is no name", () => {
    const base = { v: 1 as const, p: "copperwick", id: "lic_X", e: "a@b.co", ed: "personal", mv: 1, iat: "2026-11-30" };
    assert.equal(serializePayload({ ...base, n: "N" }), '{"v":1,"p":"copperwick","id":"lic_X","e":"a@b.co","n":"N","ed":"personal","mv":1,"iat":"2026-11-30"}');
    assert.equal(serializePayload(base), '{"v":1,"p":"copperwick","id":"lic_X","e":"a@b.co","ed":"personal","mv":1,"iat":"2026-11-30"}');
  });

  test("strings are escaped like serde_json (raw UTF-8, short escapes)", () => {
    const p = { v: 1 as const, p: "copperwick", id: "lic_X", e: "a@b.co", n: 'Zoë "Q" \\ / Ōta', ed: "personal", mv: 1, iat: "2026-11-30" };
    assert.equal(serializePayload(p), '{"v":1,"p":"copperwick","id":"lic_X","e":"a@b.co","n":"Zoë \\"Q\\" \\\\ / Ōta","ed":"personal","mv":1,"iat":"2026-11-30"}');
  });

  test("the test seed's public key is the one the app trusts in debug builds", async () => {
    assert.equal(await publicKeyForSeed(TEST_SEED), TEST_PUBLIC_KEY);
  });

  test("activation links percent-encode with encodeURIComponent", () => {
    assert.equal(activationLink("CW1-ab_c-d.e"), "copperwick://activate?key=CW1-ab_c-d.e");
    assert.equal(activationLink("a+b/c="), "copperwick://activate?key=a%2Bb%2Fc%3D");
  });
});

describe("signing key decoding", () => {
  test("accepts a base64url 32-byte seed, padded or not", () => {
    assert.equal(decodeSeed(TEST_SEED)?.length, 32);
    assert.equal(decodeSeed(`${TEST_SEED}=`)?.length, 32);
    assert.equal(decodeSeed(`  ${TEST_SEED}\n`)?.length, 32);
  });
  test("rejects wrong lengths and non-base64url input", () => {
    assert.equal(decodeSeed(""), null);
    assert.equal(decodeSeed(TEST_SEED.slice(0, -2)), null);
    assert.equal(decodeSeed(`${TEST_SEED}AAAA`), null);
    assert.equal(decodeSeed("mNbKN3TitF6usyTaeTccnlGDtxj4rRbG3dEpfAGuQ7w!"), null);
    assert.equal(decodeSeed("mNbKN3TitF6usyTaeTccnlGDtxj4rRbG3dEpfAGu+7w"), null);
  });
  test("importSigningKey refuses garbage", async () => {
    await assert.rejects(importSigningKey("not-a-key"), /32-byte Ed25519 seed/);
  });
});

describe("license ids", () => {
  const CROCKFORD_26 = /^lic_[0-9A-HJKMNP-TV-Z]{26}$/;

  test("lic_ + 26 Crockford base32 characters, deterministic per PaymentIntent", async () => {
    const a = await deriveLicenseId("salt-0123456789abcdef", "pi_123");
    assert.match(a, CROCKFORD_26);
    assert.equal(await deriveLicenseId("salt-0123456789abcdef", "pi_123"), a);
  });

  test("different PaymentIntents and different salts give different ids", async () => {
    const ids = new Set<string>();
    for (let i = 0; i < 500; i++) ids.add(await deriveLicenseId("salt-0123456789abcdef", `pi_${i}`));
    assert.equal(ids.size, 500);
    assert.notEqual(await deriveLicenseId("salt-A-0123456789abcdef", "pi_1"), await deriveLicenseId("salt-B-0123456789abcdef", "pi_1"));
  });

  test("Crockford base32 encoding", () => {
    assert.equal(crockfordBase32(new Uint8Array([0x66])), "CR");
    assert.equal(crockfordBase32(new Uint8Array([0xff])), "ZW");
    assert.equal(crockfordBase32(new Uint8Array(16)), "0".repeat(26));
    assert.equal(crockfordBase32(new Uint8Array(16).fill(0xff)), `${"Z".repeat(25)}W`);
    assert.equal(crockfordBase32(utf8("foobar")), "CSQPYRK1E8");
  });

  test("isoDate is the UTC calendar date", () => {
    assert.equal(isoDate(Date.UTC(2026, 10, 30, 23, 59, 59) / 1000), "2026-11-30");
    assert.equal(isoDate(Date.UTC(2026, 11, 1, 0, 0, 0) / 1000), "2026-12-01");
  });
});
