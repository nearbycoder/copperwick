//! Which update-signing public keys this build trusts.
//!
//! Release builds trust the keys named at build time in `CW_UPDATE_PUBKEYS`
//! (comma-separated `id:base64url` pairs, see `RELEASE.md`), falling back to the
//! default release key below whose private half stays off the repository. Debug builds,
//! tests and `--features dev-keys` also trust the throwaway test key in `testdata/`,
//! which is public and must never be trusted by a shipped build.

use std::sync::OnceLock;

use ed25519_dalek::{SigningKey, VerifyingKey};
use zeroize::Zeroize;

use crate::decode_b64;

#[derive(Clone, Debug)]
pub struct TrustedKey {
    pub id: &'static str,
    pub key: VerifyingKey,
}

/// Default release update-signing public key (same key trusted by 1.0.0 installs so
/// existing installs can verify updates cleanly). Override via `CW_UPDATE_PUBKEYS`.
const DEFAULT_UPDATE_PUB: &str = "x9foBM-00zwVB1ZXTPlIIEbLlXnA3oddjA1SU0DY6Z4";

/// Throwaway test key (public half of `testdata/test_update_signing.key`).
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
    let mut bytes = decode_b64(b64.trim())?;
    let mut arr: [u8; 32] = match bytes.as_slice().try_into() {
        Ok(arr) => arr,
        Err(_) => {
            bytes.zeroize();
            return None;
        }
    };
    bytes.zeroize();
    let key = SigningKey::from_bytes(&arr);
    arr.zeroize();
    Some(key)
}

fn parse_list(spec: Option<&'static str>, fallback: &'static str, test: &'static str) -> Vec<TrustedKey> {
    let mut out = Vec::new();
    match spec.map(str::trim).filter(|s| !s.is_empty()) {
        Some(list) => {
            for entry in list.split(',') {
                let (id, b64) = entry.split_once(':').unwrap_or(("prod", entry));
                if let Some(key) = decode_public_key(b64) {
                    out.push(TrustedKey { id: id.trim(), key });
                }
            }
        }
        None => {
            if let Some(key) = decode_public_key(fallback) {
                out.push(TrustedKey { id: "default", key });
            }
        }
    }
    if DEV_KEYS && let Some(key) = decode_public_key(test) {
        out.push(TrustedKey { id: "test", key });
    }
    out
}

pub fn trusted_update_keys() -> &'static [TrustedKey] {
    static KEYS: OnceLock<Vec<TrustedKey>> = OnceLock::new();
    KEYS.get_or_init(|| parse_list(option_env!("CW_UPDATE_PUBKEYS"), DEFAULT_UPDATE_PUB, TEST_UPDATE_PUB))
}

/// The throwaway test signing key (unit tests only).
#[cfg(test)]
pub fn test_update_signing_key() -> SigningKey {
    decode_signing_seed(include_str!("../testdata/test_update_signing.key")).expect("test key")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_key_constant_matches_committed_seed() {
        let pk = test_update_signing_key().verifying_key();
        assert_eq!(decode_public_key(TEST_UPDATE_PUB).unwrap(), pk);
    }

    #[test]
    fn default_and_test_keys_are_trusted_in_tests() {
        let ids: Vec<_> = trusted_update_keys().iter().map(|k| k.id).collect();
        assert!(ids.contains(&"test"));
        assert!(ids.contains(&"default") || option_env!("CW_UPDATE_PUBKEYS").is_some());
    }
}
