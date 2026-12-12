//! `cw-keygen` — update signing keys and signed update manifests for Copperwick.
//!
//! ```text
//! cw-keygen keypair                                  # new Ed25519 keypair (seed + public key, base64url)
//! cw-keygen manifest --version V --dir D --base-url U [--notes TEXT]  # unsigned manifest from release files
//! cw-keygen sign-manifest --seed-file F <manifest.json>   # prints the signed envelope
//! cw-keygen verify-manifest <update-manifest.json>   # checks a signed manifest as the app does
//! ```

use std::io::Read;
use std::path::Path;
use std::process::ExitCode;

use base64::Engine;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use cw_update::{PRODUCT, UpdateArtifact, UpdateManifest, decode_signing_seed, sign_manifest};
use ed25519_dalek::SigningKey;
use sha2::{Digest, Sha256};
use zeroize::Zeroize;

fn hex_sha256(bytes: &[u8]) -> String {
    const HEX: &[u8; 16] = b"0123456789abcdef";
    let mut out = String::with_capacity(bytes.len() * 2);
    for &b in bytes {
        out.push(HEX[(b >> 4) as usize] as char);
        out.push(HEX[(b & 0x0f) as usize] as char);
    }
    out
}

fn sha256_and_size(path: &Path) -> Result<(String, u64), String> {
    let mut f = std::fs::File::open(path).map_err(|e| format!("{}: {e}", path.display()))?;
    let mut h = Sha256::new();
    let mut buf = vec![0u8; 1 << 20];
    let mut size = 0u64;
    loop {
        let n = f.read(&mut buf).map_err(|e| format!("{}: {e}", path.display()))?;
        if n == 0 {
            break;
        }
        h.update(&buf[..n]);
        size += n as u64;
    }
    Ok((hex_sha256(&h.finalize()), size))
}

fn arg(args: &[String], name: &str) -> Option<String> {
    args.iter().position(|a| a == name).and_then(|i| args.get(i + 1).cloned())
}

fn seed_from(args: &[String]) -> Result<SigningKey, String> {
    let path = arg(args, "--seed-file").ok_or("--seed-file is required")?;
    let mut text = std::fs::read_to_string(&path).map_err(|e| format!("{path}: {e}"))?;
    let key = decode_signing_seed(&text);
    text.zeroize();
    key.ok_or_else(|| format!("{path}: not a base64url 32-byte Ed25519 seed"))
}

fn run(args: Vec<String>) -> Result<(), String> {
    match args.first().map(String::as_str) {
        Some("keypair") => {
            let mut seed = [0u8; 32];
            rand::TryRng::try_fill_bytes(&mut rand::rngs::SysRng, &mut seed)
                .map_err(|e| format!("OS RNG failed: {e}"))?;
            let key = SigningKey::from_bytes(&seed);
            let mut seed_b64 = URL_SAFE_NO_PAD.encode(seed);
            seed.zeroize();
            println!("private seed (keep secret): {seed_b64}");
            seed_b64.zeroize();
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
                let (sha256, size) = sha256_and_size(&e.path())?;
                artifacts.push(UpdateArtifact {
                    platform: platform.into(),
                    url: format!("{}/{}", base.trim_end_matches('/'), name),
                    sha256,
                    size,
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn streaming_sha256_matches_single_shot() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("Copperwick-macos-universal.dmg");
        let data: Vec<u8> = (0..1_500_000u32).map(|i| (i.wrapping_mul(31) & 0xff) as u8).collect();
        std::fs::write(&file, &data).unwrap();
        let (got, size) = sha256_and_size(&file).unwrap();
        let expected = hex_sha256(&Sha256::digest(&data));
        assert_eq!(got, expected);
        assert_eq!(size, data.len() as u64);
    }

    #[test]
    fn sign_and_verify_manifest_roundtrip() {
        let dir = tempfile::tempdir().unwrap();
        let seed_path = dir.path().join("seed.key");
        let seed = include_str!("../../../crates/cw-update/testdata/test_update_signing.key");
        std::fs::write(&seed_path, seed).unwrap();
        let key = seed_from(&["--seed-file".into(), seed_path.display().to_string()]).unwrap();
        let manifest = UpdateManifest {
            product: PRODUCT.into(),
            version: "1.2.0".into(),
            published: "2026-12-12".into(),
            notes: "Test".into(),
            notes_url: String::new(),
            download_page: String::new(),
            artifacts: vec![],
        };
        let signed = sign_manifest(&manifest, &key);
        let signed_path = dir.path().join("update-manifest.json");
        std::fs::write(&signed_path, signed).unwrap();
        run(vec!["verify-manifest".into(), signed_path.display().to_string()]).unwrap();
    }
}
