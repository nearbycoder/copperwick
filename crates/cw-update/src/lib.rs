//! Signed update manifests for Copperwick, verified offline with Ed25519.

#![forbid(unsafe_code)]

mod keys;
mod update;

use base64::Engine;
use base64::engine::general_purpose::{URL_SAFE, URL_SAFE_NO_PAD};

pub const PRODUCT: &str = "copperwick";

pub use keys::{TrustedKey, decode_public_key, decode_signing_seed, trusted_update_keys};
pub use update::{
    UpdateArtifact, UpdateError, UpdateManifest, compare_versions, sign_manifest, verify_manifest, verify_manifest_with,
};

pub(crate) fn decode_b64(s: &str) -> Option<Vec<u8>> {
    URL_SAFE_NO_PAD.decode(s).or_else(|_| URL_SAFE.decode(s)).ok()
}
