//! Copperwick licensing: Ed25519-signed license keys verified offline, the 14-day trial clock,
//! and signed update manifests.
//!
//! The key format is specified in `docs/LICENSE_FORMAT.md`; the license service in `service/`
//! issues keys in exactly this format and is tested against `testdata/vectors.json`.

#![forbid(unsafe_code)]

mod key;
mod keys;
mod trial;
mod update;

pub use key::{
    KEY_PREFIX, License, LicenseError, LicensePayload, PRODUCT, activation_link, normalize_key, parse_activation_link,
    sign_license, verify_license, verify_license_with,
};
pub use keys::{TrustedKey, decode_public_key, decode_signing_seed, trusted_license_keys, trusted_update_keys};
pub use trial::{Entitlement, TRIAL_DAYS, TrialClock};
pub use update::{
    UpdateArtifact, UpdateError, UpdateManifest, compare_versions, sign_manifest, verify_manifest, verify_manifest_with,
};

/// The major version this build of the app belongs to. A license unlocks every release whose
/// major version is at most the license's `mv`.
pub const APP_MAJOR: u32 = 1;
