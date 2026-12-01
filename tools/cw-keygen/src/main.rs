//! `cw-keygen` — license and update keys for Copperwick.
//!
//! ```text
//! cw-keygen keypair                                  # new Ed25519 keypair (seed + public key, base64url)
//! cw-keygen mint --seed-file F --email E [--name N] [--id ID] [--date YYYY-MM-DD]
//! cw-keygen verify <key>                             # against the keys this build trusts
//! cw-keygen sign-manifest --seed-file F <manifest.json>   # prints the signed envelope
//! cw-keygen verify-manifest <update-manifest.json>   # checks a signed manifest as the app does
//! cw-keygen manifest --version V --dir D --base-url U [--notes TEXT]  # unsigned manifest from release files
//! ```

use std::process::ExitCode;

use base64::Engine;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use cw_license::{
    LicensePayload, PRODUCT, UpdateArtifact, UpdateManifest, decode_signing_seed, sign_license, sign_manifest,
    verify_license,
};
use ed25519_dalek::SigningKey;
use sha2::{Digest, Sha256};

fn arg(args: &[String], name: &str) -> Option<String> {
    args.iter().position(|a| a == name).and_then(|i| args.get(i + 1).cloned())
}

fn seed_from(args: &[String]) -> Result<SigningKey, String> {
    let path = arg(args, "--seed-file").ok_or("--seed-file is required")?;
    let text = std::fs::read_to_string(&path).map_err(|e| format!("{path}: {e}"))?;
    decode_signing_seed(&text).ok_or_else(|| format!("{path}: not a base64url 32-byte Ed25519 seed"))
}

fn random_id() -> String {
    const ALPHABET: &[u8] = b"0123456789ABCDEFGHJKMNPQRSTVWXYZ";
    let bytes: [u8; 16] = rand::random();
    let s: String = bytes.iter().map(|b| ALPHABET[(*b as usize) % 32] as char).collect();
    format!("lic_{s}")
}

fn run(args: Vec<String>) -> Result<(), String> {
    match args.first().map(String::as_str) {
        Some("keypair") => {
            let key = SigningKey::generate(&mut rand::rngs::OsRng);
            println!("private seed (keep secret): {}", URL_SAFE_NO_PAD.encode(key.to_bytes()));
            println!("public key:                 {}", URL_SAFE_NO_PAD.encode(key.verifying_key().to_bytes()));
            Ok(())
        }
        Some("mint") => {
            let key = seed_from(&args)?;
            let payload = LicensePayload {
                v: 1,
                p: PRODUCT.into(),
                id: arg(&args, "--id").unwrap_or_else(random_id),
                e: arg(&args, "--email").ok_or("--email is required")?,
                n: arg(&args, "--name"),
                ed: "personal".into(),
                mv: arg(&args, "--major").and_then(|m| m.parse().ok()).unwrap_or(cw_license::APP_MAJOR),
                iat: arg(&args, "--date").unwrap_or_else(|| chrono::Utc::now().format("%Y-%m-%d").to_string()),
            };
            let lic = sign_license(&payload, &key);
            println!("{lic}");
            eprintln!("{}", cw_license::activation_link(&lic));
            Ok(())
        }
        Some("verify") => {
            let key = args.get(1).ok_or("usage: cw-keygen verify <key>")?;
            match verify_license(key, cw_license::APP_MAJOR) {
                Ok(l) => {
                    println!("valid: {} ({}), id {}, signed by {}", l.holder(), l.payload.ed, l.id(), l.key_id);
                    Ok(())
                }
                Err(e) => Err(e.to_string()),
            }
        }
        Some("verify-manifest") => {
            let path = args.get(1).ok_or("usage: cw-keygen verify-manifest <update-manifest.json>")?;
            let text = std::fs::read_to_string(path).map_err(|e| e.to_string())?;
            match cw_license::verify_manifest(&text) {
                Ok(m) => {
                    println!(
                        "valid: {} {} ({} installers), published {}",
                        m.product,
                        m.version,
                        m.artifacts.len(),
                        m.published
                    );
                    Ok(())
                }
                Err(e) => Err(e.to_string()),
            }
        }
        Some("sign-manifest") => {
            let key = seed_from(&args)?;
            let path = args.iter().skip(1).find(|a| a.ends_with(".json")).ok_or("pass the manifest .json path")?;
            let text = std::fs::read_to_string(path).map_err(|e| e.to_string())?;
            let manifest: UpdateManifest = serde_json::from_str(&text).map_err(|e| e.to_string())?;
            println!("{}", sign_manifest(&manifest, &key));
            Ok(())
        }
        Some("manifest") => {
            let version = arg(&args, "--version").ok_or("--version is required")?;
            let dir = arg(&args, "--dir").ok_or("--dir is required")?;
            let base = arg(&args, "--base-url").ok_or("--base-url is required")?;
            let mut artifacts = Vec::new();
            let mut entries: Vec<_> = std::fs::read_dir(&dir).map_err(|e| e.to_string())?.flatten().collect();
            entries.sort_by_key(|e| e.file_name());
            for e in entries {
                let name = e.file_name().to_string_lossy().to_string();
                let platform = if name.ends_with(".dmg") {
                    "macos-universal-dmg"
                } else if name.ends_with("-setup.exe") {
                    "windows-x64-setup"
                } else if name.contains("windows") && name.ends_with(".zip") {
                    "windows-x64-zip"
                } else if name.ends_with(".AppImage") {
                    "linux-x64-appimage"
                } else if name.ends_with(".deb") {
                    "linux-x64-deb"
                } else {
                    continue;
                };
                let bytes = std::fs::read(e.path()).map_err(|e| e.to_string())?;
                artifacts.push(UpdateArtifact {
                    platform: platform.into(),
                    url: format!("{}/{}", base.trim_end_matches('/'), name),
                    sha256: format!("{:x}", Sha256::digest(&bytes)),
                    size: bytes.len() as u64,
                });
            }
            let m = UpdateManifest {
                product: PRODUCT.into(),
                version,
                published: chrono::Utc::now().format("%Y-%m-%d").to_string(),
                notes: arg(&args, "--notes").unwrap_or_default(),
                notes_url: arg(&args, "--notes-url").unwrap_or_default(),
                download_page: arg(&args, "--download-page").unwrap_or_default(),
                artifacts,
            };
            println!("{}", serde_json::to_string_pretty(&m).map_err(|e| e.to_string())?);
            Ok(())
        }
        _ => Err(
            "usage: cw-keygen keypair | mint | verify | verify-manifest | sign-manifest | manifest (see source header)"
                .into(),
        ),
    }
}

fn main() -> ExitCode {
    match run(std::env::args().skip(1).collect()) {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("cw-keygen: {e}");
            ExitCode::FAILURE
        }
    }
}
