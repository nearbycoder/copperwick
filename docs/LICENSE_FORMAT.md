# Copperwick license key format (v1)

Copperwick verifies license keys **offline** with Ed25519 public keys embedded in the app.
The license service (`service/`) signs keys with the matching private key. This document is the
contract between the two. The Rust reference implementation is `crates/cw-license/src/key.rs`;
`crates/cw-license/testdata/vectors.json` holds test vectors signed with a throwaway test key.

## Key text

```
CW1-<base64url(payload bytes)>.<base64url(signature)>
```

- `base64url` is RFC 4648 §5 without padding (`=`). Verifiers also accept padded input.
- `payload bytes` are UTF-8 JSON (see below). They are signed **as is**: the verifier checks the
  signature over the exact decoded bytes before parsing, so no JSON canonicalisation is needed.
- `signature` is the 64-byte Ed25519 signature (RFC 8032, pure Ed25519, no prehash, no context)
  of the payload bytes.
- Verifiers strip all whitespace and the characters `" ' < > \`` before parsing, so keys survive
  line-wrapping in email clients.

## Payload

```json
{"v":1,"p":"copperwick","id":"lic_7Q2M9X4K1D8F3B6N0P5R2T7V","e":"ada@example.com","n":"Ada Lovelace","ed":"personal","mv":1,"iat":"2026-11-30"}
```

| Field | Type | Meaning |
| --- | --- | --- |
| `v` | integer | Format version. Always `1`. |
| `p` | string | Product. Always `"copperwick"`. |
| `id` | string | License id: `lic_` + random characters (Crockford base32 recommended, ≥ 16 chars). Unique per purchase. |
| `e` | string | Purchaser email, shown in the app as "Licensed to …". |
| `n` | string, optional | Purchaser name. Omit the key when unknown (don't send `null`). |
| `ed` | string | Edition. `"personal"`. |
| `mv` | integer | Highest **major** app version the license unlocks. `1` unlocks every 1.x release. |
| `iat` | string | Issue date, `YYYY-MM-DD`, UTC. |

The app rejects a key when the signature does not verify against a trusted public key, when
`v != 1`, when `p != "copperwick"`, or when `mv` is lower than the app's major version.

## Activation link

```
copperwick://activate?key=<percent-encoded key>
```

Percent-encode everything except `A–Z a–z 0–9 - _ . ~` (JavaScript's `encodeURIComponent`
leaves `! * ( ) '` alone; none of those can appear in a key, so either encoder works). The app
also accepts `copperwick:activate?key=…` and extra query parameters.

## Keys

| Key | Private half | Trusted by |
| --- | --- | --- |
| Test (`testdata/test_license_signing.key`) | **Committed. Public. Never secret.** | Debug builds, tests, builds with `--features dev-keys` |
| Staging | `.secrets/staging_license_signing.key` on the maintainer's machine (gitignored) | Pre-release builds made without `CW_LICENSE_PUBKEYS` |
| Production | The license service's `LICENSE_SIGNING_KEY` secret only | Release builds made with `CW_LICENSE_PUBKEYS=prod:<public key>` |

Generate a production keypair with `cargo run -p cw-keygen -- keypair` (see `PAYMENTS.md`).
Several public keys can be trusted at once (`CW_LICENSE_PUBKEYS=prod2:<new>,prod:<old>`), so a
key can be rotated without invalidating licenses already sold.

## Update manifests

Releases carry `update-manifest.json`, a JSON envelope `{"payload": "<base64url JSON>",
"signature": "<base64url Ed25519>"}` signed with a separate update key (`CW_UPDATE_PUBKEYS`).
See `crates/cw-license/src/update.rs`.
