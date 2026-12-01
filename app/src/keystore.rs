//! Where the ledger's key lives (runs on the database worker; keychain calls may block or prompt).

use cw_core::keys::{KdfParams, KeyInfo, KeyMode, key_check, write_atomic};
use cw_core::{Db, DbKey};
use rune::credentials::Credentials;

use crate::paths::Paths;
use crate::worker::OpenError;

pub const SERVICE: &str = "io.github.nearbycoder.Copperwick.ledger";
const ACCOUNT: &str = "ledger-key";

fn store_random(paths: &Paths, key: &DbKey, use_keychain: bool) -> Result<KeyMode, String> {
    if use_keychain && Credentials::system().write(SERVICE, ACCOUNT, key.encode().as_bytes()).is_ok() {
        let _ = std::fs::remove_file(paths.keyfile());
        return Ok(KeyMode::Keychain);
    }
    // No credential store (or the person declined): a key file only they can read.
    write_atomic(&paths.keyfile(), key.encode().as_bytes(), true)
        .map_err(|e| format!("Couldn't save the key file: {e}"))?;
    Ok(KeyMode::KeyFile)
}

pub fn create_key(paths: &Paths, passphrase: Option<&str>, use_keychain: bool) -> Result<DbKey, String> {
    std::fs::create_dir_all(&paths.root).map_err(|e| e.to_string())?;
    let (key, info) = match passphrase.filter(|p| !p.is_empty()) {
        Some(p) => {
            let kdf = KdfParams::new_random();
            let key = DbKey::from_passphrase(p, &kdf)?;
            let check = key_check(&key);
            (key, KeyInfo { mode: KeyMode::Passphrase, kdf: Some(kdf), check: Some(check) })
        }
        None => {
            let key = DbKey::random();
            let mode = store_random(paths, &key, use_keychain)?;
            let check = key_check(&key);
            (key, KeyInfo { mode, kdf: None, check: Some(check) })
        }
    };
    info.write(&paths.keyinfo()).map_err(|e| e.to_string())?;
    Ok(key)
}

pub fn stored_key(paths: &Paths) -> Result<DbKey, String> {
    let info = KeyInfo::read(&paths.keyinfo()).ok_or("The ledger's key information is missing.")?;
    let key = match info.mode {
        KeyMode::Keychain => {
            let cred = Credentials::system()
                .read(SERVICE)
                .map_err(|e| format!("Couldn't read the ledger key from the system keychain: {e}"))?
                .ok_or("The ledger key isn't in the system keychain. Restore it from a backup of your keychain, or start a new ledger.")?;
            let text = std::str::from_utf8(cred.secret()).map_err(|_| "The stored key is damaged.")?.to_string();
            DbKey::decode(&text).ok_or("The stored key is damaged.")?
        }
        KeyMode::KeyFile => {
            let text =
                std::fs::read_to_string(paths.keyfile()).map_err(|e| format!("Couldn't read the key file: {e}"))?;
            DbKey::decode(&text).ok_or("The key file is damaged.")?
        }
        KeyMode::Passphrase => return Err("This ledger needs its passphrase.".into()),
    };
    if let Some(check) = &info.check
        && &key_check(&key) != check
    {
        return Err("The stored key doesn't match this ledger.".into());
    }
    Ok(key)
}

pub fn passphrase_key(paths: &Paths, passphrase: &str) -> Result<DbKey, OpenError> {
    let info =
        KeyInfo::read(&paths.keyinfo()).ok_or(OpenError::Other("The ledger's key information is missing.".into()))?;
    let kdf = info.kdf.ok_or(OpenError::Other("The ledger's key information is damaged.".into()))?;
    let key = DbKey::from_passphrase(passphrase, &kdf).map_err(OpenError::Other)?;
    if let Some(check) = &info.check
        && &key_check(&key) != check
    {
        return Err(OpenError::WrongKey);
    }
    Ok(key)
}

/// Re-encrypt the ledger under a new key and record the new mode.
pub fn change_key(
    paths: &Paths,
    db: &Db,
    new_passphrase: Option<&str>,
    use_keychain: bool,
) -> Result<(DbKey, KeyMode), String> {
    let (key, info) = match new_passphrase.filter(|p| !p.is_empty()) {
        Some(p) => {
            let kdf = KdfParams::new_random();
            let key = DbKey::from_passphrase(p, &kdf)?;
            let check = key_check(&key);
            (key, KeyInfo { mode: KeyMode::Passphrase, kdf: Some(kdf), check: Some(check) })
        }
        None => {
            let key = DbKey::random();
            let mode = store_random(paths, &key, use_keychain)?;
            let check = key_check(&key);
            (key, KeyInfo { mode, kdf: None, check: Some(check) })
        }
    };
    db.rekey(&key).map_err(|e| e.to_string())?;
    info.write(&paths.keyinfo()).map_err(|e| e.to_string())?;
    if info.mode == KeyMode::Passphrase {
        // Nothing stored any more.
        let _ = Credentials::system().delete(SERVICE);
        let _ = std::fs::remove_file(paths.keyfile());
    }
    Ok((key, info.mode))
}
