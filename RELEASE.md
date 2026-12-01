# Releasing Copperwick

Copperwick builds and publishes cross-platform installers automatically on free standard GitHub-hosted runners (`macos-15`, `windows-2025`, `ubuntu-22.04`) via [`.github/workflows/ci.yml`](.github/workflows/ci.yml). Normal (non-prerelease) releases are published directly to **`nearbycoder/copperwick` Releases** using stable, unversioned asset filenames so `https://github.com/nearbycoder/copperwick/releases/latest/download/<file>` always serves the newest version.

## Release artifacts

| Platform | Stable asset filename | Built by |
| --- | --- | --- |
| macOS (Apple silicon + Intel universal) | `Copperwick-macos-universal.dmg` | `scripts/package-macos.sh` |
| Windows x64 (NSIS installer) | `Copperwick-windows-x64-setup.exe` | `scripts/package-windows.sh` |
| Windows x64 (Portable ZIP) | `Copperwick-windows-x64-portable.zip` | `scripts/package-windows.sh` |
| Linux x86_64 (AppImage) | `Copperwick-linux-x86_64.AppImage` | `scripts/package-linux.sh` |
| Linux x86_64 (Debian/Ubuntu) | `copperwick_amd64.deb` | `scripts/package-linux.sh` |
| Checksums | `SHA256SUMS.txt` | CI `release` job |
| Signed update manifest | `update-manifest.json` | `cw-keygen` + `UPDATE_SIGNING_KEY` |

## Cutting a release from a version tag

1. **Bump the version** in root [`Cargo.toml`](Cargo.toml) (`[workspace.package] version = "X.Y.Z"`), and add the release notes to [`CHANGELOG.md`](CHANGELOG.md) and [`site/data/changelog.json`](site/data/changelog.json).
2. **Verify locally:**
   ```sh
   scripts/check.sh
   scripts/smoke.sh
   scripts/package-macos.sh    # optional local macOS .dmg check
   ```
3. **Commit and push to `main`** (always using the GitHub noreply email). Wait for CI (`.github/workflows/ci.yml`) to pass across macOS, Windows, Linux, and the `lychee` Markdown link check.
4. **Create and push an annotated version tag:**
   ```sh
   git tag -a vX.Y.Z -m "Copperwick X.Y.Z"
   git push origin vX.Y.Z
   ```
5. **Wait for the `release` job in CI:**
   - The `build` matrix builds and smoke-tests all 3 platforms.
   - The `release` job (which only runs on `push` to `refs/tags/v*`, never on pull requests or forks) downloads all 5 installers, generates `SHA256SUMS.txt`, signs `update-manifest.json` with `UPDATE_SIGNING_KEY`, verifies the signature with `cw-keygen verify-manifest`, and publishes a **normal** GitHub Release on `nearbycoder/copperwick` using the repository's `GITHUB_TOKEN`.
6. **Sync the website & live update manifest:**
   - Existing `1.0.0` and `1.1.0+` installs check `https://nearbycoder.github.io/copperwick-site/update-manifest.json`.
   - Download the signed `update-manifest.json` and `SHA256SUMS.txt` from the new GitHub Release (or run `scripts/publish-release.sh X.Y.Z <artifacts-dir>`), update `site/src/static/update-manifest.json` and `site/data/release.json` (sizes and SHA-256 digests), verify with:
     ```sh
     cargo run -q -p cw-keygen -- verify-manifest site/src/static/update-manifest.json
     ```
   - Deploy the website with `site/scripts/publish.sh <path-to-copperwick-site-checkout>`, commit, and push.

## Update signing keys

Copperwick uses a single Ed25519 keypair to sign `update-manifest.json`:

| Half | Where it lives |
| --- | --- |
| Private seed (32 bytes, base64url) | `UPDATE_SIGNING_KEY` repository secret in `nearbycoder/copperwick` (+ maintainer offline backup; never committed) |
| Public verifying key | Compiled into `crates/cw-update/src/keys.rs` (`DEFAULT_UPDATE_PUB`), or overridden at build time with the `CW_UPDATE_PUBKEYS` repository variable (`keyid:<base64url>`) |

Generate a new keypair with `cargo run -p cw-keygen -- keypair`. To rotate keys without breaking updates for existing users, list both the new and old public keys in `CW_UPDATE_PUBKEYS` (`new:<pub2>,old:<pub1>`), ship a release trusting both, and then switch `UPDATE_SIGNING_KEY` to the new private seed. Debug builds and `--features dev-keys` also trust the throwaway test key in `crates/cw-update/testdata/`; release builds never do.

## Code signing hooks (optional)

Releases currently ship **unsigned** (ad-hoc signed on macOS), with clear first-launch instructions on the README and download page. All packaging scripts already wire up optional signing secrets so signing turns on automatically once configured:

### macOS — Developer ID signing & notarization
Requires an Apple Developer Program membership. Add these repository secrets to `nearbycoder/copperwick`:
- `MACOS_CERT_P12_BASE64` (`base64 -i cert.p12`) and `MACOS_CERT_PASSWORD`
- `MACOS_SIGN_IDENTITY` (for example, `Developer ID Application: Your Name (TEAMID)`)
- `APPLE_API_KEY_P8_BASE64` (`base64 -i AuthKey_XXXX.p8`), `APPLE_API_KEY_ID`, `APPLE_API_ISSUER`

When present, `scripts/package-macos.sh` signs `Copperwick.app` with the hardened runtime (`packaging/macos/entitlements.plist`), signs the `.dmg`, submits it to Apple's notary service (`xcrun notarytool`), and staples the ticket.

### Windows — Authenticode signing
Add these repository secrets to `nearbycoder/copperwick`:
- `WINDOWS_SIGN_CERT_PFX_BASE64` and `WINDOWS_SIGN_CERT_PASSWORD`

When present, `scripts/package-windows.sh` signs both `Copperwick.exe` and `Copperwick-windows-x64-setup.exe` using `signtool` with SHA-256 and an RFC 3161 timestamp. (For Azure Trusted Signing, replace the `sign()` helper in `scripts/package-windows.sh` with `azure/trusted-signing-action`.)

### Linux
AppImage and `.deb` packages do not require OS-level code signing. Users can verify integrity against `SHA256SUMS.txt`.

## CI security for public repositories

- `.github/workflows/ci.yml` triggers only on `push`, `pull_request`, and `workflow_dispatch` — never `pull_request_target`.
- Signing secrets (`UPDATE_SIGNING_KEY`, macOS/Windows code-signing certs) are **only** passed on tag pushes (`github.event_name == 'push' && startsWith(github.ref, 'refs/tags/v')`), never on pull requests from forks.
