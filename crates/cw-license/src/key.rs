//! License key format: `CW1-<base64url(payload)>.<base64url(signature)>`.
//!
//! The payload is UTF-8 JSON; the signature is Ed25519 over the exact payload bytes, so no JSON
//! canonicalisation is needed on either side.

use base64::Engine;
use base64::engine::general_purpose::{URL_SAFE, URL_SAFE_NO_PAD};
use ed25519_dalek::{Signature, Signer, SigningKey, Verifier, VerifyingKey};
use serde::{Deserialize, Serialize};

use crate::keys::{TrustedKey, trusted_license_keys};

pub const KEY_PREFIX: &str = "CW1-";
pub const PRODUCT: &str = "copperwick";

/// What the service signs.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct LicensePayload {
    /// Format version, always 1.
    pub v: u32,
    /// Product id, always `copperwick`.
    pub p: String,
    /// License id, `lic_` followed by random characters.
    pub id: String,
    /// Purchaser email, shown in the app ("Licensed to …").
    pub e: String,
    /// Purchaser name, optional.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub n: Option<String>,
    /// Edition, `personal` for now.
    pub ed: String,
    /// Highest major version this license unlocks.
    pub mv: u32,
    /// Issue date, `YYYY-MM-DD` (UTC).
    pub iat: String,
}

/// A verified license.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct License {
    pub payload: LicensePayload,
    /// The normalised key text, as stored.
    pub key: String,
    /// Which trusted key verified it.
    pub key_id: &'static str,
}

impl License {
    pub fn id(&self) -> &str {
        &self.payload.id
    }
    pub fn email(&self) -> &str {
        &self.payload.e
    }
    pub fn name(&self) -> Option<&str> {
        self.payload.n.as_deref()
    }
    /// "Ada Lovelace <ada@example.com>" or just the email.
    pub fn holder(&self) -> String {
        match self.name() {
            Some(n) if !n.trim().is_empty() => format!("{} <{}>", n.trim(), self.email()),
            _ => self.email().to_string(),
        }
    }
}

#[derive(Debug, thiserror::Error, PartialEq, Eq)]
pub enum LicenseError {
    #[error("That doesn't look like a Copperwick license key. Keys start with \"CW1-\".")]
    BadPrefix,
    #[error("The license key is incomplete. Copy the whole key, including the part after the dot.")]
    Malformed,
    #[error("This license key isn't valid. Check that it was copied completely.")]
    BadSignature,
    #[error("This key is for a different product.")]
    WrongProduct,
    #[error("This key uses a newer format. Update Copperwick to use it.")]
    UnsupportedVersion,
    #[error(
        "This license covers Copperwick {license_major}.x; this is version {app_major}. Upgrade pricing is on the website."
    )]
    WrongMajor { license_major: u32, app_major: u32 },
}

/// Strip whitespace, line breaks, quotes and `<`/`>` an email client may wrap a key in.
pub fn normalize_key(input: &str) -> String {
    input.chars().filter(|c| !c.is_whitespace() && !matches!(c, '"' | '\'' | '<' | '>' | '`')).collect()
}

/// Verify `input` against the keys this build trusts, for app major version `app_major`.
pub fn verify_license(input: &str, app_major: u32) -> Result<License, LicenseError> {
    verify_license_with(input, app_major, trusted_license_keys())
}

pub fn verify_license_with(input: &str, app_major: u32, trusted: &[TrustedKey]) -> Result<License, LicenseError> {
    let key = normalize_key(input);
    let body = key.strip_prefix(KEY_PREFIX).ok_or(LicenseError::BadPrefix)?;
    let (payload_b64, sig_b64) = body.rsplit_once('.').ok_or(LicenseError::Malformed)?;
    let payload = decode_b64(payload_b64).ok_or(LicenseError::Malformed)?;
    let sig_bytes = decode_b64(sig_b64).ok_or(LicenseError::Malformed)?;
    let sig_arr: [u8; 64] = sig_bytes.as_slice().try_into().map_err(|_| LicenseError::Malformed)?;
    let signature = Signature::from_bytes(&sig_arr);

    let key_id = trusted
        .iter()
        .find(|k| k.key.verify(&payload, &signature).is_ok())
        .map(|k| k.id)
        .ok_or(LicenseError::BadSignature)?;

    let parsed: LicensePayload = serde_json::from_slice(&payload).map_err(|_| LicenseError::Malformed)?;
    if parsed.v != 1 {
        return Err(LicenseError::UnsupportedVersion);
    }
    if parsed.p != PRODUCT {
        return Err(LicenseError::WrongProduct);
    }
    if parsed.mv < app_major {
        return Err(LicenseError::WrongMajor { license_major: parsed.mv, app_major });
    }
    Ok(License { payload: parsed, key, key_id })
}

/// Sign a payload (used by tests, the `cw-keygen` tool and as the reference for the service).
pub fn sign_license(payload: &LicensePayload, signing: &SigningKey) -> String {
    let bytes = serde_json::to_vec(payload).expect("payload serialises");
    let sig = signing.sign(&bytes);
    format!("{KEY_PREFIX}{}.{}", URL_SAFE_NO_PAD.encode(&bytes), URL_SAFE_NO_PAD.encode(sig.to_bytes()))
}

/// `copperwick://activate?key=<key>`
pub fn activation_link(key: &str) -> String {
    let mut out = String::from("copperwick://activate?key=");
    for b in normalize_key(key).bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => out.push(b as char),
            _ => out.push_str(&format!("%{b:02X}")),
        }
    }
    out
}

/// Parse a `copperwick://activate?key=…` link (as handed to the app by the OS) into the key text.
/// Returns `None` for anything else. The result still has to pass [`verify_license`].
pub fn parse_activation_link(url: &str) -> Option<String> {
    let url = url.trim();
    let rest = url.strip_prefix("copperwick://").or_else(|| url.strip_prefix("copperwick:"))?;
    let rest = rest.trim_start_matches('/');
    let (path, query) = rest.split_once('?')?;
    if !path.trim_end_matches('/').eq_ignore_ascii_case("activate") {
        return None;
    }
    for pair in query.split('&') {
        let (k, v) = pair.split_once('=').unwrap_or((pair, ""));
        if k == "key" {
            let decoded = percent_decode(v)?;
            if decoded.len() > 4096 {
                return None;
            }
            return Some(normalize_key(&decoded));
        }
    }
    None
}

fn percent_decode(s: &str) -> Option<String> {
    let bytes = s.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        match bytes[i] {
            b'%' => {
                let hex = s.get(i + 1..i + 3)?;
                out.push(u8::from_str_radix(hex, 16).ok()?);
                i += 3;
            }
            b'+' => {
                out.push(b' ');
                i += 1;
            }
            b => {
                out.push(b);
                i += 1;
            }
        }
    }
    String::from_utf8(out).ok()
}

pub(crate) fn decode_b64(s: &str) -> Option<Vec<u8>> {
    URL_SAFE_NO_PAD.decode(s).ok().or_else(|| URL_SAFE.decode(s).ok())
}

#[allow(dead_code)]
pub(crate) fn verifying_key_from_bytes(bytes: &[u8]) -> Option<VerifyingKey> {
    let arr: [u8; 32] = bytes.try_into().ok()?;
    VerifyingKey::from_bytes(&arr).ok()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::keys::{TrustedKey, decode_signing_seed, test_license_signing_key};

    fn payload() -> LicensePayload {
        LicensePayload {
            v: 1,
            p: PRODUCT.into(),
            id: "lic_TESTVECTOR0001".into(),
            e: "ada@example.com".into(),
            n: Some("Ada Lovelace".into()),
            ed: "personal".into(),
            mv: 1,
            iat: "2026-11-30".into(),
        }
    }

    fn trusted() -> Vec<TrustedKey> {
        vec![TrustedKey { id: "test", key: test_license_signing_key().verifying_key() }]
    }

    #[test]
    fn round_trip_signs_and_verifies() {
        let key = sign_license(&payload(), &test_license_signing_key());
        assert!(key.starts_with(KEY_PREFIX));
        let lic = verify_license_with(&key, 1, &trusted()).unwrap();
        assert_eq!(lic.payload, payload());
        assert_eq!(lic.holder(), "Ada Lovelace <ada@example.com>");
        assert_eq!(lic.key_id, "test");
    }

    #[test]
    fn tolerates_whitespace_quotes_and_line_wraps() {
        let key = sign_license(&payload(), &test_license_signing_key());
        let (a, b) = key.split_at(40);
        let messy = format!("  \"{a}\n  {b}\"  ");
        assert!(verify_license_with(&messy, 1, &trusted()).is_ok());
    }

    #[test]
    fn rejects_tampering() {
        let key = sign_license(&payload(), &test_license_signing_key());
        // Swap the payload for another one, keeping the signature.
        let mut other = payload();
        other.e = "mallory@example.com".into();
        let forged_payload = URL_SAFE_NO_PAD.encode(serde_json::to_vec(&other).unwrap());
        let sig = key.rsplit_once('.').unwrap().1;
        let forged = format!("{KEY_PREFIX}{forged_payload}.{sig}");
        assert_eq!(verify_license_with(&forged, 1, &trusted()), Err(LicenseError::BadSignature));
    }

    #[test]
    fn rejects_untrusted_signer() {
        let other = decode_signing_seed("AAECAwQFBgcICQoLDA0ODxAREhMUFRYXGBkaGxwdHh8").unwrap();
        let key = sign_license(&payload(), &other);
        assert_eq!(verify_license_with(&key, 1, &trusted()), Err(LicenseError::BadSignature));
    }

    #[test]
    fn rejects_wrong_prefix_and_truncation() {
        assert_eq!(verify_license_with("hello", 1, &trusted()), Err(LicenseError::BadPrefix));
        let key = sign_license(&payload(), &test_license_signing_key());
        let truncated = &key[..key.rfind('.').unwrap()];
        assert_eq!(verify_license_with(truncated, 1, &trusted()), Err(LicenseError::Malformed));
        let short_sig = &key[..key.len() - 10];
        assert_eq!(verify_license_with(short_sig, 1, &trusted()), Err(LicenseError::Malformed));
    }

    #[test]
    fn enforces_product_and_major_version() {
        let signer = test_license_signing_key();
        let mut p = payload();
        p.p = "otherapp".into();
        assert_eq!(verify_license_with(&sign_license(&p, &signer), 1, &trusted()), Err(LicenseError::WrongProduct));
        let p = payload();
        assert_eq!(
            verify_license_with(&sign_license(&p, &signer), 2, &trusted()),
            Err(LicenseError::WrongMajor { license_major: 1, app_major: 2 })
        );
        let mut p = payload();
        p.v = 2;
        assert_eq!(
            verify_license_with(&sign_license(&p, &signer), 1, &trusted()),
            Err(LicenseError::UnsupportedVersion)
        );
    }

    #[test]
    fn activation_links_round_trip() {
        let key = sign_license(&payload(), &test_license_signing_key());
        let link = activation_link(&key);
        assert!(link.starts_with("copperwick://activate?key=CW1-"));
        assert_eq!(parse_activation_link(&link).as_deref(), Some(key.as_str()));
        // Percent-encoded and with extra params.
        let enc = format!("copperwick://activate?utm=x&key={}", key.replace('-', "%2D"));
        assert_eq!(parse_activation_link(&enc).as_deref(), Some(key.as_str()));
        assert_eq!(parse_activation_link("copperwick://open?key=abc"), None);
        assert_eq!(parse_activation_link("https://example.com/activate?key=abc"), None);
        assert_eq!(parse_activation_link("copperwick://activate"), None);
    }

    /// The published test vectors the TypeScript service is checked against.
    #[test]
    fn test_vectors_match() {
        let raw = include_str!("../testdata/vectors.json");
        let vectors: serde_json::Value = serde_json::from_str(raw).unwrap();
        let signer = test_license_signing_key();
        for v in vectors["licenses"].as_array().unwrap() {
            let payload: LicensePayload = serde_json::from_value(v["payload"].clone()).unwrap();
            let key = v["key"].as_str().unwrap();
            // Ed25519 is deterministic, so signing the same bytes gives the same key.
            assert_eq!(sign_license(&payload, &signer), key);
            let lic = verify_license_with(key, 1, &trusted()).unwrap();
            assert_eq!(lic.payload, payload);
            assert_eq!(activation_link(key), v["activation_link"].as_str().unwrap());
        }
    }
}
