// License keys: `CW1-<base64url(payload JSON)>.<base64url(Ed25519 signature)>`.
//
// This must match crates/cw-license/src/key.rs byte for byte (spec: docs/LICENSE_FORMAT.md).
// test/unit/license.test.ts signs every payload in crates/cw-license/testdata/vectors.json and
// compares the exact key and activation-link strings.

import { base64UrlDecode, base64UrlEncode, concatBytes, crockfordBase32, hexDecode, utf8 } from "./encoding.ts";

export const KEY_PREFIX = "CW1-";
export const PRODUCT_ID = "copperwick";
export const PRODUCT_NAME = "Copperwick";
export const EDITION = "personal";
/** Highest major app version a license sold today unlocks. */
export const MAJOR_VERSION = 1;

/** What gets signed. Field order matters: it is the JSON byte order the Rust reference produces. */
export interface LicensePayload {
  v: 1;
  p: string;
  id: string;
  e: string;
  n?: string;
  ed: string;
  mv: number;
  iat: string;
}

/**
 * Serialise in the reference field order `v,p,id,e,n?,ed,mv,iat` (serde_json, compact).
 * `JSON.stringify` escapes strings exactly like serde_json for well-formed strings (both emit raw
 * UTF-8, short escapes for \b \t \n \f \r " \\, and lowercase \u00XX for other controls); inputs
 * are validated to be well-formed and control-free before they get here anyway.
 */
export function serializePayload(p: LicensePayload): string {
  const s = JSON.stringify;
  if (!Number.isSafeInteger(p.v) || !Number.isSafeInteger(p.mv)) throw new Error("v and mv must be integers");
  let json = `{"v":${p.v},"p":${s(p.p)},"id":${s(p.id)},"e":${s(p.e)}`;
  if (p.n !== undefined) json += `,"n":${s(p.n)}`;
  json += `,"ed":${s(p.ed)},"mv":${p.mv},"iat":${s(p.iat)}}`;
  return json;
}

/** PKCS#8 DER header for a raw 32-byte Ed25519 private key (RFC 8410). */
const PKCS8_ED25519_PREFIX = hexDecode("302e020100300506032b657004220420")!;

/** Decode the base64url 32-byte seed printed by `cargo run -p cw-keygen -- keypair`. */
export function decodeSeed(seedBase64Url: string): Uint8Array<ArrayBuffer> | null {
  const bytes = base64UrlDecode(seedBase64Url.trim());
  return bytes && bytes.length === 32 ? bytes : null;
}

export async function importSigningKey(seedBase64Url: string, extractable = false): Promise<CryptoKey> {
  const seed = decodeSeed(seedBase64Url);
  if (!seed) throw new Error("license signing key must be a base64url-encoded 32-byte Ed25519 seed");
  return crypto.subtle.importKey("pkcs8", concatBytes(PKCS8_ED25519_PREFIX, seed), { name: "Ed25519" }, extractable, ["sign"]);
}

/** base64url public key for a seed (what the app's CW_LICENSE_PUBKEYS needs). */
export async function publicKeyForSeed(seedBase64Url: string): Promise<string> {
  const key = await importSigningKey(seedBase64Url, true);
  const jwk = await crypto.subtle.exportKey("jwk", key);
  if (typeof jwk.x !== "string") throw new Error("could not derive the public key");
  return jwk.x;
}

export async function signLicense(payload: LicensePayload, signingKey: CryptoKey): Promise<string> {
  const bytes = utf8(serializePayload(payload));
  const signature = new Uint8Array(await crypto.subtle.sign({ name: "Ed25519" }, signingKey, bytes));
  return `${KEY_PREFIX}${base64UrlEncode(bytes)}.${base64UrlEncode(signature)}`;
}

/** `copperwick://activate?key=<percent-encoded key>`. */
export function activationLink(key: string): string {
  return `copperwick://activate?key=${encodeURIComponent(key)}`;
}

/**
 * Deterministic license id for a PaymentIntent: `lic_` + Crockford base32 of the first 16 bytes of
 * HMAC-SHA256(LICENSE_ID_SALT, paymentIntentId) — 26 characters, 128 bits. The webhook and the
 * success page can race to issue the same purchase; both derive the same id (and the same key).
 */
export async function deriveLicenseId(salt: string, paymentIntentId: string): Promise<string> {
  const key = await crypto.subtle.importKey("raw", utf8(salt), { name: "HMAC", hash: "SHA-256" }, false, ["sign"]);
  const mac = new Uint8Array(await crypto.subtle.sign("HMAC", key, utf8(paymentIntentId)));
  return `lic_${crockfordBase32(mac.subarray(0, 16))}`;
}

/** `YYYY-MM-DD` (UTC) for a Unix timestamp in seconds. */
export function isoDate(unixSeconds: number): string {
  return new Date(unixSeconds * 1000).toISOString().slice(0, 10);
}
