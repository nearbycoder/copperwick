//! Signed update manifests: `update-manifest.json` published with each release.
//!
//! ```json
//! { "payload": "<base64url(JSON)>", "signature": "<base64url(Ed25519 over payload bytes)>" }
//! ```

use std::cmp::Ordering;

use base64::Engine;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use ed25519_dalek::{Signature, Signer, SigningKey, Verifier};
use serde::{Deserialize, Serialize};

use crate::keys::{TrustedKey, trusted_update_keys};
use crate::{PRODUCT, decode_b64};

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct UpdateArtifact {
    /// `macos-universal-dmg`, `windows-x64-setup`, `windows-x64-zip`, `linux-x64-appimage`, `linux-x64-deb`.
    pub platform: String,
    pub url: String,
    pub sha256: String,
    pub size: u64,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct UpdateManifest {
    pub product: String,
    pub version: String,
    pub published: String,
    #[serde(default)]
    pub notes: String,
    #[serde(default)]
    pub notes_url: String,
    #[serde(default)]
    pub download_page: String,
    #[serde(default)]
    pub artifacts: Vec<UpdateArtifact>,
}

#[derive(Debug, thiserror::Error, PartialEq, Eq)]
pub enum UpdateError {
    #[error("the update manifest is not valid JSON")]
    Malformed,
    #[error("the update manifest's signature does not verify")]
    BadSignature,
    #[error("the update manifest is for another product")]
    WrongProduct,
}

#[derive(Serialize, Deserialize)]
struct Envelope {
    payload: String,
    signature: String,
}

pub fn sign_manifest(manifest: &UpdateManifest, signing: &SigningKey) -> String {
    let bytes = serde_json::to_vec(manifest).expect("manifest serialises");
    let sig = signing.sign(&bytes);
    let env = Envelope { payload: URL_SAFE_NO_PAD.encode(&bytes), signature: URL_SAFE_NO_PAD.encode(sig.to_bytes()) };
    serde_json::to_string_pretty(&env).expect("envelope serialises")
}

pub fn verify_manifest(json: &str) -> Result<UpdateManifest, UpdateError> {
    verify_manifest_with(json, trusted_update_keys())
}

pub fn verify_manifest_with(json: &str, trusted: &[TrustedKey]) -> Result<UpdateManifest, UpdateError> {
    let env: Envelope = serde_json::from_str(json).map_err(|_| UpdateError::Malformed)?;
    let payload = decode_b64(&env.payload).ok_or(UpdateError::Malformed)?;
    let sig = decode_b64(&env.signature).ok_or(UpdateError::Malformed)?;
    let sig: [u8; 64] = sig.as_slice().try_into().map_err(|_| UpdateError::Malformed)?;
    let sig = Signature::from_bytes(&sig);
    if !trusted.iter().any(|k| k.key.verify(&payload, &sig).is_ok()) {
        return Err(UpdateError::BadSignature);
    }
    let manifest: UpdateManifest = serde_json::from_slice(&payload).map_err(|_| UpdateError::Malformed)?;
    if manifest.product != PRODUCT {
        return Err(UpdateError::WrongProduct);
    }
    Ok(manifest)
}

/// Compare `1.2.3`, `1.2.3-beta.1` style versions (semver precedence, numeric identifiers
/// compared as numbers). A leading `v` is ignored; build metadata (`+...`) is ignored.
pub fn compare_versions(a: &str, b: &str) -> Ordering {
    fn split(v: &str) -> (&str, Option<&str>) {
        let v = v.trim().trim_start_matches('v');
        let v = v.split('+').next().unwrap_or(v);
        match v.split_once('-') {
            Some((c, p)) => (c, Some(p)),
            None => (v, None),
        }
    }
    let (ac, ap) = split(a);
    let (bc, bp) = split(b);
    let mut ai = ac.split('.');
    let mut bi = bc.split('.');
    loop {
        match (ai.next(), bi.next()) {
            (None, None) => break,
            (x, y) => {
                let xn = x.and_then(|s| s.parse::<u64>().ok()).unwrap_or(0);
                let yn = y.and_then(|s| s.parse::<u64>().ok()).unwrap_or(0);
                match xn.cmp(&yn) {
                    Ordering::Equal => {}
                    o => return o,
                }
            }
        }
    }
    match (ap, bp) {
        (None, None) => Ordering::Equal,
        (None, Some(_)) => Ordering::Greater,
        (Some(_), None) => Ordering::Less,
        (Some(x), Some(y)) => {
            let mut xi = x.split('.');
            let mut yi = y.split('.');
            loop {
                match (xi.next(), yi.next()) {
                    (None, None) => return Ordering::Equal,
                    (None, Some(_)) => return Ordering::Less,
                    (Some(_), None) => return Ordering::Greater,
                    (Some(p), Some(q)) => {
                        let o = match (p.parse::<u64>(), q.parse::<u64>()) {
                            (Ok(m), Ok(n)) => m.cmp(&n),
                            (Ok(_), Err(_)) => Ordering::Less,
                            (Err(_), Ok(_)) => Ordering::Greater,
                            (Err(_), Err(_)) => p.cmp(q),
                        };
                        if o != Ordering::Equal {
                            return o;
                        }
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::keys::test_update_signing_key;

    fn manifest() -> UpdateManifest {
        UpdateManifest {
            product: PRODUCT.into(),
            version: "1.1.0".into(),
            published: "2026-12-01".into(),
            notes: "Free and open source release".into(),
            notes_url: "https://example.com/changelog".into(),
            download_page: "https://example.com/download".into(),
            artifacts: vec![UpdateArtifact {
                platform: "macos-universal-dmg".into(),
                url: "https://example.com/Copperwick-macos-universal.dmg".into(),
                sha256: "00".repeat(32),
                size: 1234,
            }],
        }
    }

    fn trusted() -> Vec<TrustedKey> {
        vec![TrustedKey { id: "test", key: test_update_signing_key().verifying_key() }]
    }

    #[test]
    fn signed_manifests_verify_and_tampered_ones_do_not() {
        let json = sign_manifest(&manifest(), &test_update_signing_key());
        assert_eq!(verify_manifest_with(&json, &trusted()).unwrap(), manifest());
        let mut env: serde_json::Value = serde_json::from_str(&json).unwrap();
        let mut m = manifest();
        m.artifacts[0].url = "https://evil.example/Copperwick.dmg".into();
        env["payload"] = URL_SAFE_NO_PAD.encode(serde_json::to_vec(&m).unwrap()).into();
        assert_eq!(verify_manifest_with(&env.to_string(), &trusted()), Err(UpdateError::BadSignature));
        assert_eq!(verify_manifest_with("not json", &trusted()), Err(UpdateError::Malformed));
    }

    #[test]
    fn versions_compare_like_semver() {
        assert_eq!(compare_versions("1.0.0", "1.0.0"), Ordering::Equal);
        assert_eq!(compare_versions("1.0.0+build.1", "1.0.0+build.2"), Ordering::Equal);
        assert_eq!(compare_versions("v1.1.0", "1.0.0"), Ordering::Greater);
        assert_eq!(compare_versions("1.0.0", "1.0.0-beta.2"), Ordering::Greater);
        assert_eq!(compare_versions("1.0.0-beta.10", "1.0.0-beta.2"), Ordering::Greater);
        assert_eq!(compare_versions("1.0.0-alpha.1", "1.0.0-alpha"), Ordering::Greater);
        assert_eq!(compare_versions("1.0.0-alpha.beta", "1.0.0-alpha.1"), Ordering::Greater);
        assert_eq!(compare_versions("1.10.0", "1.9.9"), Ordering::Greater);
        assert_eq!(compare_versions("2.0", "1.99.99"), Ordering::Greater);
    }
}
