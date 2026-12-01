#!/usr/bin/env bash
# Publish installers as a pre-release on the public site repo, with a signed update manifest.
# Usage: scripts/publish-release.sh <version> <dir-with-installers>
set -euo pipefail
cd "$(dirname "$0")/.."
VERSION="$1"; SRC="$2"
REPO=${SITE_REPO:-nearbycoder/copperwick-site}
KEY=${UPDATE_SIGNING_KEY_FILE:-.secrets/staging_update_signing.key}
OUT=$(mktemp -d)
find "$SRC" -type f \( -name '*.dmg' -o -name '*-setup.exe' -o -name '*portable.zip' -o -name '*.AppImage' -o -name '*.deb' \) -exec cp {} "$OUT/" \;
ls -la "$OUT"
BASE="https://github.com/$REPO/releases/download/v$VERSION"
cargo run -q -p cw-keygen -- manifest --version "$VERSION" --dir "$OUT" --base-url "$BASE" \
  --download-page "https://nearbycoder.github.io/copperwick-site/download/" \
  --notes-url "https://nearbycoder.github.io/copperwick-site/changelog/" --notes "First release." > "$OUT/manifest.json"
cargo run -q -p cw-keygen -- sign-manifest --seed-file "$KEY" "$OUT/manifest.json" > "$OUT/update-manifest.json"
rm "$OUT/manifest.json"
gh release create "v$VERSION" "$OUT"/* --repo "$REPO" --prerelease --title "Copperwick $VERSION" --notes-file CHANGELOG.md
