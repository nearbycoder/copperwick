#!/usr/bin/env bash
# Sync a release's signed update manifest and installer metadata into site/ (and optionally create
# or update the GitHub Release on nearbycoder/copperwick when publishing manually).
#
# Usage: scripts/publish-release.sh <version> <dir-with-installers> [--sync-site-only]
# Then publish the website (site/scripts/publish.sh <path-to-copperwick-site>).
set -euo pipefail
cd "$(dirname "$0")/.."
VERSION="$1"; SRC="$2"; MODE="${3:-}"
REPO=${RELEASE_REPO:-nearbycoder/copperwick}
KEY=${UPDATE_SIGNING_KEY_FILE:-.secrets/staging_update_signing.key}
OUT=$(mktemp -d)
trap 'rm -rf "$OUT"' EXIT

find "$SRC" -type f \( -name '*.dmg' -o -name '*-setup.exe' -o -name '*portable.zip' -o -name '*.AppImage' -o -name '*.deb' \) -exec cp {} "$OUT/" \;
ls -lh "$OUT"
(cd "$OUT" && shasum -a 256 Copperwick-* copperwick_* > SHA256SUMS.txt)

BASE="https://github.com/$REPO/releases/download/v$VERSION"
if [[ -f "$SRC/update-manifest.json" ]]; then
  cp "$SRC/update-manifest.json" "$OUT/update-manifest.json"
else
  cargo run -q -p cw-keygen -- manifest --version "$VERSION" --dir "$OUT" --base-url "$BASE" \
    --download-page "https://nearbycoder.github.io/copperwick-site/download/" \
    --notes-url "https://github.com/$REPO/releases/tag/v$VERSION" \
    --notes "${RELEASE_NOTES:-Copperwick $VERSION — free and open source (MIT).}" > "$OUT/manifest.json"
  cargo run -q -p cw-keygen -- sign-manifest --seed-file "$KEY" "$OUT/manifest.json" > "$OUT/update-manifest.json"
  rm -f "$OUT/manifest.json"
fi
cargo run -q -p cw-keygen -- verify-manifest "$OUT/update-manifest.json"

# Existing installs check https://nearbycoder.github.io/copperwick-site/update-manifest.json
cp "$OUT/update-manifest.json" site/src/static/update-manifest.json

# Update site/data/release.json with stable filenames, sizes, and SHA-256 digests.
node - "$OUT" "$VERSION" "$REPO" <<'NODE'
const fs = require('node:fs'), path = require('node:path'), crypto = require('node:crypto');
const [dir, version, repo] = process.argv.slice(2);
const file = 'site/data/release.json';
const rel = JSON.parse(fs.readFileSync(file, 'utf8'));
rel.version = version;
rel.date = new Date().toISOString().slice(0, 10);
rel.prerelease = false;
rel.repo = repo;
const stableNames = {
  dmg: 'Copperwick-macos-universal.dmg',
  exe: 'Copperwick-windows-x64-setup.exe',
  zip: 'Copperwick-windows-x64-portable.zip',
  appimage: 'Copperwick-linux-x86_64.AppImage',
  deb: 'copperwick_amd64.deb',
};
for (const a of rel.assets) {
  a.name = stableNames[a.kind] || a.name;
  const p = path.join(dir, a.name);
  if (!fs.existsSync(p)) throw new Error(`missing installer ${a.name}`);
  const bytes = fs.readFileSync(p);
  a.size = bytes.length;
  a.sha256 = crypto.createHash('sha256').update(bytes).digest('hex');
}
fs.writeFileSync(file, JSON.stringify(rel, null, 2) + '\n');
console.log(`updated ${file}`);
NODE

if [[ "$MODE" != "--sync-site-only" ]]; then
  gh release create "v$VERSION" "$OUT"/* --repo "$REPO" --title "Copperwick $VERSION" --notes-file CHANGELOG.md --latest
fi
