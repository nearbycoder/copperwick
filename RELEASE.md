# Releasing Copperwick

Installers are built by CI (`.github/workflows/ci.yml`) on every push to `main` and every `v*` tag, for macOS (universal `.dmg`), Windows x64 (NSIS installer + portable zip) and Linux x64 (AppImage + `.deb`). Releases are published on the **public** site repo, `nearbycoder/copperwick-site`, so downloads are free and public while the source stays private.

## Checklist

1. Bump `version` in the root `Cargo.toml`, add the release to `CHANGELOG.md` and `site/data/changelog.json`.
2. `cargo test --workspace && scripts/smoke.sh` locally; `scripts/package-macos.sh` and try the `.dmg`.
3. Push to `main`; wait for CI to go green on all three OSes.
4. Tag: `git tag v1.0.1 && git push origin v1.0.1`. CI builds again and, when `SITE_REPO_TOKEN` and `UPDATE_SIGNING_KEY` are set, drafts a pre-release on the site repo with every installer and a signed `update-manifest.json`. Otherwise publish by hand (below).
5. Review the draft release, then publish it. Update `site/data/release.json` (sizes and SHA-256s), put the release's signed `update-manifest.json` in `site/src/static/` (`publish-release.sh` does this for you), and redeploy the site. The app's update check reads `https://nearbycoder.github.io/copperwick-site/update-manifest.json`: GitHub's `releases/latest` link skips pre-releases, so the website serves the manifest instead. Only its Ed25519 signature is trusted, not the host.

### Publishing by hand

```sh
gh run download <run-id> --repo nearbycoder/copperwick --dir artifacts      # CI installers
scripts/publish-release.sh 1.0.1 artifacts                                     # signs the manifest, creates the release
cargo run -q -p cw-keygen -- verify-manifest site/src/static/update-manifest.json   # check it as the app will
site/scripts/publish.sh ../copperwick-site                                       # then commit + push there
```

`scripts/publish-release.sh` collects the installers, writes `update-manifest.json` with `cw-keygen manifest`, signs it with the update key (`.secrets/staging_update_signing.key` by default, or `UPDATE_SIGNING_KEY_FILE`), copies it to `site/src/static/` for the website, and runs `gh release create … --prerelease` on the site repo. Then publish the site (`site/scripts/publish.sh`).

## Keys

| Key | Where the private half lives | Public half |
| --- | --- | --- |
| License signing (Ed25519) | The license service's `LICENSE_SIGNING_KEY` secret (+ an offline backup) | `CW_LICENSE_PUBKEYS` repository variable → compiled into the app |
| Update signing (Ed25519) | `UPDATE_SIGNING_KEY` secret (+ an offline backup) | `CW_UPDATE_PUBKEYS` repository variable → compiled into the app |

Generate each with `cargo run -p cw-keygen -- keypair`. Set the public keys as **repository variables** (they are public; `prod:<base64url>`), the private seeds as **secrets**. Builds without the variables trust the pre-release "staging" keys whose private halves are in `.secrets/` on the maintainer's machine (never committed). Debug builds also trust the throwaway test keys in `crates/cw-license/testdata/`; release builds never do.

To rotate: add the new public key in front (`prod2:<new>,prod:<old>`), ship that build, then switch the service to the new private key. Old licenses keep working.

## macOS: Developer ID signing and notarization

Needs an Apple Developer Program membership ($99/year, the owner's account).

1. In Xcode or the developer portal, create a **Developer ID Application** certificate. Export it with its private key as a `.p12`.
2. Create an **App Store Connect API key** (Users and Access → Integrations) with the Developer role; download the `.p8`.
3. Add repository secrets:
   - `MACOS_CERT_P12_BASE64` (`base64 -i cert.p12`), `MACOS_CERT_PASSWORD`
   - `MACOS_SIGN_IDENTITY` (e.g. `Developer ID Application: Jane Doe (ABCDE12345)`)
   - `APPLE_API_KEY_P8_BASE64` (`base64 -i AuthKey_XXXX.p8`), `APPLE_API_KEY_ID`, `APPLE_API_ISSUER`
4. CI then signs the app with the hardened runtime (`packaging/macos/entitlements.plist`, no exceptions), signs the `.dmg`, submits it with `notarytool`, and staples the ticket. Locally the same script works with `MACOS_SIGN_IDENTITY` and `APPLE_API_KEY_PATH`.

Without these, builds are ad-hoc signed: Gatekeeper asks first-time users to right-click → Open (the download page explains this).

## Windows: code signing

Either option works with `scripts/package-windows.sh`:

- **A code-signing certificate** (OV/EV from a CA): add `WINDOWS_SIGN_CERT_PFX_BASE64` and `WINDOWS_SIGN_CERT_PASSWORD` secrets. The script signs `Copperwick.exe` and the installer with `signtool` and RFC 3161 timestamps.
- **Azure Trusted Signing**: create a Trusted Signing account and certificate profile in the owner's Azure subscription, then replace the `sign()` function in `scripts/package-windows.sh` with the `azure/trusted-signing-action` step (endpoint, account name, profile name, and an `AZURE_CLIENT_ID/SECRET/TENANT_ID` service principal as secrets).

Unsigned builds show SmartScreen's "Windows protected your PC" (More info → Run anyway) until the certificate builds reputation.

## Linux

AppImage and `.deb` need no signing. To publish to Flathub later, a manifest can wrap the same release binary (not set up yet).

## Pre-releases

Until code signing is configured, mark every release as a **pre-release** and keep the download page's "unsigned build" notes visible.
