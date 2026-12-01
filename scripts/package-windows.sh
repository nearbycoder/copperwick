#!/usr/bin/env bash
# Build the Windows installer (NSIS) and portable zip. Runs in Git Bash on a Windows runner.
# Signing runs when WINDOWS_SIGN_* is set (see RELEASE.md).
# Usage: scripts/package-windows.sh [--skip-build]
set -euo pipefail
cd "$(dirname "$0")/.."
VERSION=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)
# Build for the host (x64) without --target, and let CI point CARGO_TARGET_DIR somewhere short:
# llama.cpp's Vulkan shader generator nests CMake builds deep enough to pass Windows' 260-character
# path limit under target\x86_64-pc-windows-msvc\dist\build\….
TARGET_DIR=${CARGO_TARGET_DIR:-target}
if [[ "${1:-}" != "--skip-build" ]]; then
  # Build in parallel first so all Rust crates compile at full speed. Visual Studio 18 MSBuild
  # intermittently races ExternalProject_Add(vulkan-shaders-gen) configure vs install when
  # NUM_JOBS > 1; if that happens, wipe llama-cpp-sys-2's out dir and finish cleanly with -j 1
  # (which sets NUM_JOBS=1 -> cmake --build --parallel 1).
  if ! cargo build --profile dist -p copperwick --features "${COPPERWICK_FEATURES:-}"; then
    echo "Initial parallel build failed; cleaning llama-cpp-sys-2 out dir and retrying with -j 1..."
    rm -rf "$TARGET_DIR"/dist/build/llama-cpp-sys-2-*/out
    cargo build --profile dist -p copperwick --features "${COPPERWICK_FEATURES:-}" -j 1
  fi
fi
BIN=$TARGET_DIR/dist
STAGE=dist/windows/stage
rm -rf dist/windows && mkdir -p "$STAGE"
cp "$BIN/copperwick.exe" "$STAGE/Copperwick.exe"
cp "$BIN"/*.dll "$STAGE/" 2>/dev/null || true
BACKENDS=$(find "$TARGET_DIR/dist/build" -type d -path '*llama-cpp-sys-2*/out/backends' | head -1)
if [[ -n "$BACKENDS" ]]; then mkdir -p "$STAGE/llama-backends" && cp "$BACKENDS"/* "$STAGE/llama-backends/"; fi
cp packaging/icons/Copperwick.ico "$STAGE/Copperwick.ico"
cp THIRD_PARTY_NOTICES.md "$STAGE/" 2>/dev/null || true
cp LICENSE "$STAGE/LICENSE.txt"

sign() {
  local f="$1"
  if [[ -n "${WINDOWS_SIGN_CERT_PFX_BASE64:-}" ]]; then
    echo "$WINDOWS_SIGN_CERT_PFX_BASE64" | base64 -d > /tmp/cert.pfx
    signtool sign /fd SHA256 /tr http://timestamp.digicert.com /td SHA256 /f /tmp/cert.pfx /p "$WINDOWS_SIGN_CERT_PASSWORD" "$f"
    rm -f /tmp/cert.pfx
  fi
}
sign "$STAGE/Copperwick.exe"

SETUP="dist/Copperwick-windows-x64-setup.exe"
makensis -V2 -DVERSION="$VERSION" -DSTAGE="$(cygpath -w "$PWD/$STAGE")" -DOUTFILE="$(cygpath -w "$PWD/$SETUP")" packaging/windows/copperwick.nsi
sign "$SETUP"

PORTABLE="dist/windows/Copperwick"
mkdir -p "$PORTABLE" && cp -r "$STAGE"/* "$PORTABLE/"
echo "Copperwick keeps its data in the Data folder next to this file while it exists." > "$PORTABLE/portable.txt"
(cd dist/windows && 7z a -tzip "../Copperwick-windows-x64-portable.zip" Copperwick >/dev/null)
ls -la dist/
