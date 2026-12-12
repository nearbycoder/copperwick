//! Database keys. The database is always encrypted (SQLCipher, AES-256). Where its key lives:
//!
//! - **System keychain** (default): a random 256-bit key in the OS credential store (Keychain,
//!   Windows Credential Manager, Secret Service). The app stores and fetches it; this crate only
//!   makes and formats keys.
//! - **Key file**: the same random key in a file next to the database, readable only by the user,
//!   when no credential store is available.
//! - **Passphrase**: the key is derived from a passphrase with Argon2id each launch; nothing is
//!   stored. Forgetting the passphrase means the data can't be recovered.
//!
//! `copperwick.keyinfo` (JSON, next to the database) records which mode is in use and the
//! Argon2id salt and parameters; it contains no secret.

use std::path::Path;

use base64::Engine;
use base64::engine::general_purpose::STANDARD_NO_PAD;
use serde::{Deserialize, Serialize};
use zeroize::{Zeroize, Zeroizing};

#[derive(Clone)]
pub struct DbKey([u8; 32]);

impl Drop for DbKey {
    fn drop(&mut self) {
        self.0.zeroize();
    }
}

impl std::fmt::Debug for DbKey {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("DbKey(…)")
    }
}

impl DbKey {
    pub fn random() -> DbKey {
        DbKey(rand::random())
    }
    pub fn from_bytes(bytes: [u8; 32]) -> DbKey {
        DbKey(bytes)
    }
    pub fn as_bytes(&self) -> &[u8; 32] {
        &self.0
    }
    pub fn hex(&self) -> Zeroizing<String> {
        const HEX: &[u8; 16] = b"0123456789abcdef";
        let mut s = Zeroizing::new(String::with_capacity(64));
        for b in self.0 {
            s.push(HEX[(b >> 4) as usize] as char);
            s.push(HEX[(b & 0x0f) as usize] as char);
        }
        s
    }
    /// base64 for storing in a credential store or key file.
    pub fn encode(&self) -> Zeroizing<String> {
        Zeroizing::new(STANDARD_NO_PAD.encode(self.0))
    }
    pub fn decode(s: &str) -> Option<DbKey> {
        let bytes = Zeroizing::new(STANDARD_NO_PAD.decode(s.trim().trim_end_matches('=')).ok()?);
        let arr: [u8; 32] = bytes.as_slice().try_into().ok()?;
        Some(DbKey(arr))
    }

    /// Derive a key from a passphrase with Argon2id.
    pub fn from_passphrase(passphrase: &str, kdf: &KdfParams) -> Result<DbKey, String> {
        use argon2::{Algorithm, Argon2, Params, Version};
        let salt = STANDARD_NO_PAD.decode(&kdf.salt).map_err(|e| e.to_string())?;
        let params = Params::new(kdf.m_kib, kdf.t, kdf.p, Some(32)).map_err(|e| e.to_string())?;
        let argon = Argon2::new(Algorithm::Argon2id, Version::V0x13, params);
        let mut out = [0u8; 32];
        argon.hash_password_into(passphrase.as_bytes(), &salt, &mut out).map_err(|e| e.to_string())?;
        Ok(DbKey(out))
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct KdfParams {
    pub salt: String,
    /// Memory in KiB.
    pub m_kib: u32,
    pub t: u32,
    pub p: u32,
}

impl KdfParams {
    /// 64 MiB, 3 passes: about half a second on a laptop.
    pub fn new_random() -> KdfParams {
        let salt: [u8; 16] = rand::random();
        KdfParams { salt: STANDARD_NO_PAD.encode(salt), m_kib: 64 * 1024, t: 3, p: 1 }
    }
    /// Cheap parameters for tests.
    pub fn fast_for_tests() -> KdfParams {
        let salt: [u8; 16] = rand::random();
        KdfParams { salt: STANDARD_NO_PAD.encode(salt), m_kib: 64, t: 1, p: 1 }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum KeyMode {
    Keychain,
    KeyFile,
    Passphrase,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct KeyInfo {
    pub mode: KeyMode,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub kdf: Option<KdfParams>,
    /// Hex of the first 8 bytes of SHA-256(key) for keychain/key-file modes, to tell a stale
    /// keychain entry from the right one without trying to open the database. Not secret.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub check: Option<String>,
}

impl KeyInfo {
    pub fn read(path: &Path) -> Option<KeyInfo> {
        let text = std::fs::read_to_string(path).ok()?;
        serde_json::from_str(&text).ok()
    }
    pub fn write(&self, path: &Path) -> std::io::Result<()> {
        let json = serde_json::to_string_pretty(self).map_err(std::io::Error::other)?;
        write_atomic(path, json.as_bytes(), false)
    }
}

pub fn key_check(key: &DbKey) -> String {
    use sha2::{Digest, Sha256};
    let digest = Sha256::digest(key.as_bytes());
    digest[..8].iter().map(|b| format!("{b:02x}")).collect()
}

/// Write `bytes` to `path` via a temporary file and rename, optionally readable by the owner only.
pub fn write_atomic(path: &Path, bytes: &[u8], private: bool) -> std::io::Result<()> {
    use std::io::Write;
    let dir = path.parent().unwrap_or(Path::new("."));
    std::fs::create_dir_all(dir)?;
    let tmp = dir.join(format!(".{}.tmp", path.file_name().and_then(|n| n.to_str()).unwrap_or("file")));
    let mut opts = std::fs::OpenOptions::new();
    opts.create(true).write(true).truncate(true);
    #[cfg(unix)]
    if private {
        use std::os::unix::fs::OpenOptionsExt;
        // Remove any stale tmp file first so O_CREAT applies mode 0600 before any secret is written.
        let _ = std::fs::remove_file(&tmp);
        opts.mode(0o600);
    }
    #[cfg(not(unix))]
    let _ = private;
    let mut file = opts.open(&tmp)?;
    file.write_all(bytes)?;
    file.sync_all()?;
    drop(file);
    #[cfg(unix)]
    if private {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&tmp, std::fs::Permissions::from_mode(0o600))?;
    }
    std::fs::rename(&tmp, path)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keys_encode_and_derive() {
        let k = DbKey::random();
        let again = DbKey::decode(&k.encode()).unwrap();
        assert_eq!(k.as_bytes(), again.as_bytes());
        assert_eq!(k.hex().len(), 64);

        let kdf = KdfParams::fast_for_tests();
        let a = DbKey::from_passphrase("correct horse", &kdf).unwrap();
        let b = DbKey::from_passphrase("correct horse", &kdf).unwrap();
        let c = DbKey::from_passphrase("wrong horse", &kdf).unwrap();
        assert_eq!(a.as_bytes(), b.as_bytes());
        assert_ne!(a.as_bytes(), c.as_bytes());
        assert_eq!(key_check(&a).len(), 16);
    }
}
