// Stripe webhook signatures, implemented with Web Crypto (no SDK).
//
// Header: `Stripe-Signature: t=<unix seconds>,v1=<hex>[,v1=<hex>…][,v0=<hex>]`
// Signed payload: `${t}.${rawBody}` (the exact bytes Stripe sent), HMAC-SHA256 keyed with the
// endpoint secret (`whsec_…`, used as-is). Any matching v1 is accepted (Stripe sends several while
// a secret is being rolled); v0 and unknown schemes are ignored. Timestamps more than
// `toleranceSeconds` away from now — in either direction — are rejected to limit replays.

import { concatBytes, hexDecode, hexEncode, timingSafeEqual, utf8 } from "./encoding.ts";

export const DEFAULT_TOLERANCE_SECONDS = 300;
const MAX_HEADER_LENGTH = 4096;
const MAX_SIGNATURES = 16;

export type SignatureCheck =
  | { ok: true; timestamp: number }
  | { ok: false; reason: "missing_header" | "malformed_header" | "no_v1_signature" | "signature_mismatch" | "timestamp_out_of_tolerance" };

const hmacKeys = new Map<string, Promise<CryptoKey>>();

function hmacKey(secret: string): Promise<CryptoKey> {
  let key = hmacKeys.get(secret);
  if (!key) {
    key = crypto.subtle.importKey("raw", utf8(secret), { name: "HMAC", hash: "SHA-256" }, false, ["sign"]);
    if (hmacKeys.size > 8) hmacKeys.clear();
    hmacKeys.set(secret, key);
  }
  return key;
}

async function computeSignature(secret: string, timestamp: number, payload: Uint8Array): Promise<Uint8Array<ArrayBuffer>> {
  const signed = concatBytes(utf8(`${timestamp}.`), payload);
  return new Uint8Array(await crypto.subtle.sign("HMAC", await hmacKey(secret), signed));
}

/** Produce a `Stripe-Signature` header value exactly as Stripe does (used by /api/mock/complete and tests). */
export async function signStripePayload(secret: string, payload: Uint8Array, timestamp: number): Promise<string> {
  return `t=${timestamp},v1=${hexEncode(await computeSignature(secret, timestamp, payload))}`;
}

export function parseSignatureHeader(header: string): { timestamp: number; v1: Uint8Array<ArrayBuffer>[] } | null {
  if (header.length > MAX_HEADER_LENGTH) return null;
  let timestamp: number | undefined;
  const v1: Uint8Array<ArrayBuffer>[] = [];
  const items = header.split(",");
  if (items.length > MAX_SIGNATURES + 2) return null;
  for (const item of items) {
    const eq = item.indexOf("=");
    if (eq <= 0) return null;
    const key = item.slice(0, eq).trim();
    const value = item.slice(eq + 1).trim();
    if (key === "t") {
      if (timestamp !== undefined || !/^\d{1,12}$/.test(value)) return null;
      timestamp = Number(value);
    } else if (key === "v1") {
      const bytes = value.length === 64 ? hexDecode(value) : null;
      if (bytes) v1.push(bytes); // malformed v1 values can never match; skip them
    }
    // v0 and future schemes are ignored, as Stripe's libraries do.
  }
  if (timestamp === undefined) return null;
  return { timestamp, v1 };
}

export async function verifyStripeSignature(
  header: string | null,
  payload: Uint8Array,
  secret: string,
  nowSeconds: number,
  toleranceSeconds: number = DEFAULT_TOLERANCE_SECONDS,
): Promise<SignatureCheck> {
  if (!header) return { ok: false, reason: "missing_header" };
  const parsed = parseSignatureHeader(header);
  if (!parsed) return { ok: false, reason: "malformed_header" };
  if (parsed.v1.length === 0) return { ok: false, reason: "no_v1_signature" };
  const expected = await computeSignature(secret, parsed.timestamp, payload);
  let matched = false;
  for (const candidate of parsed.v1) {
    const equal = timingSafeEqual(expected, candidate); // no short-circuit: compare every candidate
    matched = matched || equal;
  }
  if (!matched) return { ok: false, reason: "signature_mismatch" };
  if (Math.abs(nowSeconds - parsed.timestamp) > toleranceSeconds) return { ok: false, reason: "timestamp_out_of_tolerance" };
  return { ok: true, timestamp: parsed.timestamp };
}
