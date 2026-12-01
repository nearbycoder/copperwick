#!/usr/bin/env bash
# Publish installers as a pre-release on the public site repo, with a signed update manifest.
# Usage: scripts/publish-release.sh <version> <dir-with-installers>
# Then publish the website (site/scripts/publish.sh): it serves the signed manifest and the
# installer sizes/SHA-256s this script writes into site/.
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
  --notes-url "https://nearbycoder.github.io/copperwick-site/changelog/" --notes "${RELEASE_NOTES:-See the changelog for the details.}" > "$OUT/manifest.json"
cargo run -q -p cw-keygen -- sign-manifest --seed-file "$KEY" "$OUT/manifest.json" > "$OUT/update-manifest.json"
rm "$OUT/manifest.json"
# The app reads the manifest from the website (GitHub's releases/latest skips pre-releases):
# publish the site afterwards so it serves this copy.
cp "$OUT/update-manifest.json" site/src/static/update-manifest.json
# The download page lists every installer with its size and SHA-256.
node - "$OUT" "$VERSION" <<'NODE'
const fs = require('node:fs'), path = require('node:path'), crypto = require('node:crypto');
const [dir, version] = process.argv.slice(2);
const file = 'site/data/release.json';
const rel = JSON.parse(fs.readFileSync(file, 'utf8'));
rel.version = version;
for (const a of rel.assets) {
  a.name = a.name.replace(/\d+\.\d+\.\d+/, version);
  const p = path.join(dir, a.name);
  if (!fs.existsSync(p)) throw new Error(`missing installer ${a.name}`);
  const bytes = fs.readFileSync(p);
  a.size = bytes.length;
  a.sha256 = crypto.createHash('sha256').update(bytes).digest('hex');
}
fs.writeFileSync(file, JSON.stringify(rel, null, 2) + '\n');
console.log(`updated ${file}`);
NODE
gh release create "v$VERSION" "$OUT"/* --repo "$REPO" --prerelease --title "Copperwick $VERSION" --notes-file CHANGELOG.md
