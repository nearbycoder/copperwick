//! Which public keys this build trusts.
//!
//! Release builds trust the keys named at build time in `CW_LICENSE_PUBKEYS` / `CW_UPDATE_PUBKEYS`
//! (comma-separated `id:base64url` pairs, see `RELEASE.md`), falling back to the pre-release
//! "staging" keys below whose private halves never leave the maintainer's machine. Debug builds,
//! tests and `--features dev-keys` also trust the throwaway test keys in `testdata/`, which are
//! public and must never be trusted by a shipped build.

use std::sync::OnceLock;

use ed25519_dalek::{SigningKey, VerifyingKey};

use crate::key::decode_b64;

#[derive(Clone, Debug)]
pub struct TrustedKey {
    pub id: &'static str,
    pub key: VerifyingKey,
}

/// Pre-release staging keys (public halves). Replace via `CW_LICENSE_PUBKEYS` for production.
const STAGING_LICENSE_PUB: &str = "ZlOX1uXX2aFM1r3mfPwKt2laiDZ0vGldNNBV4_F3Q5s";
const STAGING_UPDATE_PUB: &str = "x9foBM-00zwVB1ZXTPlIIEbLlXnA3oddjA1SU0DY6Z4";

/// Throwaway test keys (public halves of `testdata/test_*_signing.key`).
#[allow(dead_code)]
const TEST_LICENSE_PUB: &str = "_O1QEqgirqblrvcYG6b9OF-8tIMqp84t0FEDAMyNCzU";
#[allow(dead_code)]
const TEST_UPDATE_PUB: &str = "waMN7bbVQxsa71sfjlj3puxpO98juhJiF3blOhzWqxQ";

const DEV_KEYS: bool = cfg!(any(test, debug_assertions, feature = "dev-keys"));

pub fn decode_public_key(b64: &str) -> Option<VerifyingKey> {
    let bytes = decode_b64(b64.trim())?;
    let arr: [u8; 32] = bytes.as_slice().try_into().ok()?;
    VerifyingKey::from_bytes(&arr).ok()
}

/// A 32-byte Ed25519 seed, base64url.
pub fn decode_signing_seed(b64: &str) -> Option<SigningKey> {
    let bytes = decode_b64(b64.trim())?;
    let arr: [u8; 32] = bytes.as_slice().try_into().ok()?;
    Some(SigningKey::from_bytes(&arr))
}

fn parse_list(spec: Option<&'static str>, fallback: &'static str, test: &'static str) -> Vec<TrustedKey> {
    let mut out = Vec::new();
    match spec.map(str::trim).filter(|s| !s.is_empty()) {
        Some(list) => {
            for entry in list.split(',') {
                let (id, b64) = entry.split_once(':').unwrap_or(("prod", entry));
                // `id` borrows from a 'static env string, so it can be 'static too.
                if let Some(key) = decode_public_key(b64) {
                    out.push(TrustedKey { id: id.trim(), key });
                }
            }
        }
        None => {
            if let Some(key) = decode_public_key(fallback) {
                out.push(TrustedKey { id: "staging", key });
            }
        }
    }
    if DEV_KEYS && let Some(key) = decode_public_key(test) {
        out.push(TrustedKey { id: "test", key });
    }
    out
}

pub fn trusted_license_keys() -> &'static [TrustedKey] {
    static KEYS: OnceLock<Vec<TrustedKey>> = OnceLock::new();
    KEYS.get_or_init(|| parse_list(option_env!("CW_LICENSE_PUBKEYS"), STAGING_LICENSE_PUB, TEST_LICENSE_PUB))
}

pub fn trusted_update_keys() -> &'static [TrustedKey] {
    static KEYS: OnceLock<Vec<TrustedKey>> = OnceLock::new();
    KEYS.get_or_init(|| parse_list(option_env!("CW_UPDATE_PUBKEYS"), STAGING_UPDATE_PUB, TEST_UPDATE_PUB))
}

/// The throwaway test signing key (tests and debug tooling only).
#[cfg(any(test, debug_assertions, feature = "dev-keys"))]
pub fn test_license_signing_key() -> SigningKey {
    decode_signing_seed(include_str!("../testdata/test_license_signing.key")).expect("test key")
}

#[cfg(any(test, debug_assertions, feature = "dev-keys"))]
pub fn test_update_signing_key() -> SigningKey {
    decode_signing_seed(include_str!("../testdata/test_update_signing.key")).expect("test key")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_key_constants_match_the_committed_seeds() {
        let pk = test_license_signing_key().verifying_key();
        assert_eq!(decode_public_key(TEST_LICENSE_PUB).unwrap(), pk);
        let pk = test_update_signing_key().verifying_key();
        assert_eq!(decode_public_key(TEST_UPDATE_PUB).unwrap(), pk);
    }

    #[test]
    fn staging_and_test_keys_are_trusted_in_tests() {
        let ids: Vec<_> = trusted_license_keys().iter().map(|k| k.id).collect();
        assert!(ids.contains(&"test"));
        assert!(ids.contains(&"staging") || option_env!("CW_LICENSE_PUBKEYS").is_some());
    }
}
