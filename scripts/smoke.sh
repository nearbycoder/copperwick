#!/usr/bin/env bash
# Smoke-test the app on this OS: render every screen headlessly (real renderer, real fonts) in
# light and dark, and check each PNG came out. CI runs it on macOS, Windows and Linux.
set -euo pipefail
cd "$(dirname "$0")/.."
if [[ -n "${VCToolsInstallDir:-}" ]]; then
  export PATH="$(cygpath -u "$VCToolsInstallDir")bin/Hostx64/x64:$PATH"
fi
cargo build -q -p copperwick
BIN=target/debug/copperwick
[[ -f "$BIN.exe" ]] && BIN="$BIN.exe"
OUT=dist/smoke
mkdir -p "$OUT"
export COPPERWICK_HOME="$(mktemp -d)"
if [[ "$(uname -s)" == Linux* ]]; then
  # Software Vulkan (lavapipe) when there's no GPU.
  for icd in /usr/share/vulkan/icd.d/lvp_icd.x86_64.json /usr/share/vulkan/icd.d/lvp_icd.json; do
    [[ -f "$icd" ]] && export VK_ICD_FILENAMES="$icd" && break
  done
fi
fail=0
for scene in welcome unlock failed overview transactions review budget envelope reports reports-trends reports-merchants reports-cashflow ask accounts bills organize import import-review import-empty settings edit-txn; do
  for theme in light dark; do
    f="$OUT/$scene-$theme.png"
    if ! "$BIN" --scene "$scene" --snap "$f" --size 1280x820 --scale 1 --theme "$theme" --settle >/dev/null 2>"$OUT/$scene-$theme.log"; then
      echo "FAILED: $scene ($theme)"; tail -5 "$OUT/$scene-$theme.log"; fail=1; continue
    fi
    size=$(wc -c < "$f" | tr -d ' ')
    if [[ "$size" -lt 20000 ]]; then echo "SUSPICIOUSLY SMALL: $f ($size bytes)"; fail=1; fi
  done
done
ls "$OUT"/*.png | wc -l
exit $fail
