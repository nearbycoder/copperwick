#!/usr/bin/env bash
# Build the Linux AppImage and .deb from a release build (run on x86_64 Linux; CI does).
# Usage: scripts/package-linux.sh [--skip-build]
set -euo pipefail
cd "$(dirname "$0")/.."
VERSION=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)
TARGET=x86_64-unknown-linux-gnu
if [[ "${1:-}" != "--skip-build" ]]; then
  # Clear broken shared-library symlinks (e.g. left by rust-cache GC) so llama-cpp-sys-2's
  # build.rs does not panic with EEXIST when hard-linking newly built .so symlinks.
  find "target/$TARGET/dist" -maxdepth 2 -xtype l -delete 2>/dev/null || true
  RUSTFLAGS="${RUSTFLAGS:-} -C link-args=-Wl,-rpath,\$ORIGIN" cargo build --profile dist -p copperwick --target "$TARGET" --features "${COPPERWICK_FEATURES:-}"
fi
BIN=target/$TARGET/dist
OUT=dist/linux
rm -rf "$OUT" && mkdir -p "$OUT"

stage_libs() { # copy llama.cpp shared libraries and loadable backends next to the binary
  local dst="$1"
  find "$BIN" -maxdepth 1 \( -name 'lib*.so' -o -name 'lib*.so.*' \) -exec cp -P {} "$dst/" \; 2>/dev/null || true
  local backends
  backends=$(find target/$TARGET/dist/build -type d -path '*llama-cpp-sys-2*/out/backends' | head -1)
  if [[ -n "$backends" ]]; then mkdir -p "$dst/llama-backends" && cp "$backends"/* "$dst/llama-backends/"; fi
}

# AppImage
APPDIR="$OUT/Copperwick.AppDir"
mkdir -p "$APPDIR/usr/lib/copperwick" "$APPDIR/usr/share/applications" "$APPDIR/usr/share/icons/hicolor/256x256/apps" "$APPDIR/usr/share/icons/hicolor/512x512/apps"
cp "$BIN/copperwick" "$APPDIR/usr/lib/copperwick/copperwick"
stage_libs "$APPDIR/usr/lib/copperwick"
cp packaging/linux/AppRun "$APPDIR/AppRun"
cp packaging/linux/copperwick.desktop "$APPDIR/copperwick.desktop"
cp packaging/linux/copperwick.desktop "$APPDIR/usr/share/applications/"
cp packaging/icons/png/256.png "$APPDIR/usr/share/icons/hicolor/256x256/apps/copperwick.png"
cp packaging/icons/png/512.png "$APPDIR/usr/share/icons/hicolor/512x512/apps/copperwick.png"
cp packaging/icons/png/256.png "$APPDIR/copperwick.png"
cp THIRD_PARTY_NOTICES.md LICENSE "$APPDIR/usr/lib/copperwick/" 2>/dev/null || true
APPIMAGETOOL=${APPIMAGETOOL:-appimagetool}
ARCH=x86_64 "$APPIMAGETOOL" --no-appstream "$APPDIR" "dist/Copperwick-linux-x86_64.AppImage"

# .deb
DEB="$OUT/deb"
mkdir -p "$DEB/DEBIAN" "$DEB/usr/lib/copperwick" "$DEB/usr/bin" "$DEB/usr/share/applications" "$DEB/usr/share/icons/hicolor/256x256/apps" "$DEB/usr/share/icons/hicolor/512x512/apps" "$DEB/usr/share/doc/copperwick"
cp "$BIN/copperwick" "$DEB/usr/lib/copperwick/copperwick"
stage_libs "$DEB/usr/lib/copperwick"
ln -s /usr/lib/copperwick/copperwick "$DEB/usr/bin/copperwick"
cp packaging/linux/copperwick.desktop "$DEB/usr/share/applications/"
cp packaging/icons/png/256.png "$DEB/usr/share/icons/hicolor/256x256/apps/copperwick.png"
cp packaging/icons/png/512.png "$DEB/usr/share/icons/hicolor/512x512/apps/copperwick.png"
cp THIRD_PARTY_NOTICES.md LICENSE "$DEB/usr/share/doc/copperwick/" 2>/dev/null || true
SIZE=$(du -sk "$DEB/usr" | cut -f1)
cat > "$DEB/DEBIAN/control" <<CONTROL
Package: copperwick
Version: $VERSION
Section: misc
Priority: optional
Architecture: amd64
Depends: libc6 (>= 2.35), libxkbcommon-x11-0, libwayland-client0, libfontconfig1
Recommends: libvulkan1, mesa-vulkan-drivers
Installed-Size: $SIZE
Maintainer: Copperwick Contributors <https://github.com/nearbycoder/copperwick>
Homepage: https://nearbycoder.github.io/copperwick-site/
Description: A private, local-first budget with on-device AI
 Import bank and card files, budget, see where your money goes and ask
 questions in plain English. Your data never leaves your computer.
CONTROL
cat > "$DEB/DEBIAN/postinst" <<'POSTINST'
#!/bin/sh
set -e
command -v update-desktop-database >/dev/null 2>&1 && update-desktop-database -q /usr/share/applications || true
command -v gtk-update-icon-cache >/dev/null 2>&1 && gtk-update-icon-cache -q /usr/share/icons/hicolor || true
POSTINST
chmod 755 "$DEB/DEBIAN/postinst"
dpkg-deb --root-owner-group --build "$DEB" "dist/copperwick_amd64.deb"
ls -la dist/
