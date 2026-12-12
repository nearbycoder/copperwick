//! `cw-keygen` — update signing keys and signed update manifests for Copperwick.
//!
//! ```text
//! cw-keygen keypair                                  # new Ed25519 keypair (seed + public key, base64url)
//! cw-keygen manifest --version V --dir D --base-url U [--notes TEXT]  # unsigned manifest from release files
//! cw-keygen sign-manifest --seed-file F <manifest.json>   # prints the signed envelope
//! cw-keygen verify-manifest <update-manifest.json>   # checks a signed manifest as the app does
//! ```

use std::process::ExitCode;

use base64::Engine;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use cw_update::{PRODUCT, UpdateArtifact, UpdateManifest, decode_signing_seed, sign_manifest};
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

fn run(args: Vec<String>) -> Result<(), String> {
    match args.first().map(String::as_str) {
        Some("keypair") => {
            let mut seed = [0u8; 32];
            rand::TryRng::try_fill_bytes(&mut rand::rngs::SysRng, &mut seed)
                .map_err(|e| format!("OS RNG failed: {e}"))?;
            let key = SigningKey::from_bytes(&seed);
            println!("private seed (keep secret): {}", URL_SAFE_NO_PAD.encode(key.to_bytes()));
            println!("public key:                 {}", URL_SAFE_NO_PAD.encode(key.verifying_key().to_bytes()));
            Ok(())
        }
        Some("verify-manifest") => {
            let path = args.get(1).ok_or("usage: cw-keygen verify-manifest <update-manifest.json>")?;
            let text = std::fs::read_to_string(path).map_err(|e| e.to_string())?;
            match cw_update::verify_manifest(&text) {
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
                let sha256: String = Sha256::digest(&bytes).iter().map(|b| format!("{b:02x}")).collect();
                artifacts.push(UpdateArtifact {
                    platform: platform.into(),
                    url: format!("{}/{}", base.trim_end_matches('/'), name),
                    sha256,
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
        _ => Err("usage: cw-keygen keypair | manifest | sign-manifest | verify-manifest (see source header)".into()),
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
