#!/usr/bin/env bash
# Build Copperwick.app (universal: Apple silicon + Intel) and a .dmg.
#
# Signing and notarization run when these are set (see RELEASE.md):
#   MACOS_SIGN_IDENTITY   "Developer ID Application: Your Name (TEAMID)" (in the keychain)
#   APPLE_API_KEY_PATH, APPLE_API_KEY_ID, APPLE_API_ISSUER   App Store Connect API key for notarytool
# Without them the app is ad-hoc signed (fine for local testing; Gatekeeper warns on other Macs).
#
# Usage: scripts/package-macos.sh [--skip-build]
set -euo pipefail
cd "$(dirname "$0")/.."
VERSION=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)
BUILD=${BUILD_NUMBER:-$(git rev-list --count HEAD 2>/dev/null || echo 1)}
OUT=dist/macos
APP="$OUT/Copperwick.app"
DMG="dist/Copperwick-$VERSION-macos-universal.dmg"

if [[ "${1:-}" != "--skip-build" ]]; then
  for t in aarch64-apple-darwin x86_64-apple-darwin; do
    MACOSX_DEPLOYMENT_TARGET=11.0 cargo build --release -p copperwick --target "$t"
  done
fi

rm -rf "$OUT" && mkdir -p "$APP/Contents/MacOS" "$APP/Contents/Resources"
lipo -create -output "$APP/Contents/MacOS/Copperwick" \
  target/aarch64-apple-darwin/release/copperwick target/x86_64-apple-darwin/release/copperwick
sed -e "s/@VERSION@/$VERSION/" -e "s/@BUILD@/$BUILD/" packaging/macos/Info.plist.in > "$APP/Contents/Info.plist"
cp packaging/icons/Copperwick.icns "$APP/Contents/Resources/Copperwick.icns"
cp THIRD_PARTY_NOTICES.md EULA.md "$APP/Contents/Resources/" 2>/dev/null || true
plutil -lint "$APP/Contents/Info.plist" >/dev/null

if [[ -n "${MACOS_SIGN_IDENTITY:-}" ]]; then
  codesign --force --options runtime --timestamp --entitlements packaging/macos/entitlements.plist \
    --sign "$MACOS_SIGN_IDENTITY" "$APP"
else
  codesign --force --sign - "$APP"
fi
codesign --verify --strict --verbose=2 "$APP"

STAGE=$(mktemp -d)
cp -R "$APP" "$STAGE/"
ln -s /Applications "$STAGE/Applications"
rm -f "$DMG"
hdiutil create -volname "Copperwick $VERSION" -srcfolder "$STAGE" -ov -format UDZO -fs HFS+ "$DMG" >/dev/null
rm -rf "$STAGE"
if [[ -n "${MACOS_SIGN_IDENTITY:-}" ]]; then
  codesign --force --timestamp --sign "$MACOS_SIGN_IDENTITY" "$DMG"
fi

if [[ -n "${APPLE_API_KEY_PATH:-}" && -n "${MACOS_SIGN_IDENTITY:-}" ]]; then
  xcrun notarytool submit "$DMG" --key "$APPLE_API_KEY_PATH" --key-id "$APPLE_API_KEY_ID" --issuer "$APPLE_API_ISSUER" --wait
  xcrun stapler staple "$DMG"
fi
echo "$DMG"
