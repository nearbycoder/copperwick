#!/usr/bin/env bash
# Regenerate every documentation and website screenshot (plus the animated workflow GIF and
# website hero video) from Copperwick's deterministic sample household.
#
# Usage: scripts/screenshots.sh [--skip-build]
#
# Requirements:
#   - Rust toolchain (see rust-toolchain.toml)
#   - ffmpeg (for optimizing PNGs under 300 KB and building workflow.gif / hero.{mp4,webm})
set -euo pipefail
cd "$(dirname "$0")/.."

if [[ "${1:-}" != "--skip-build" ]]; then
  echo "==> Building Copperwick"
  cargo build -q -p copperwick
fi

BIN="target/debug/copperwick"
[[ -f "$BIN.exe" ]] && BIN="$BIN.exe"

OUT="docs/images"
SITE_MEDIA="site/src/media"
mkdir -p "$OUT" "$SITE_MEDIA"

TMP="$(mktemp -d)"
trap 'rm -rf "$TMP"' EXIT

if [[ "$(uname -s)" == Linux* ]]; then
  for icd in /usr/share/vulkan/icd.d/lvp_icd.x86_64.json /usr/share/vulkan/icd.d/lvp_icd.json; do
    [[ -f "$icd" ]] && export VK_ICD_FILENAMES="$icd" && break
  done
fi

# Optimize a PNG so it stays crisp and under ~300 KB.
optimize_png() {
  local src="$1" dst="$2"
  if command -v oxipng >/dev/null 2>&1; then
    cp "$src" "$dst"
    oxipng -q -o 3 --strip safe "$dst"
  elif command -v ffmpeg >/dev/null 2>&1; then
    ffmpeg -loglevel error -y -i "$src" -compression_level 9 -pred mixed "$dst"
  else
    cp "$src" "$dst"
  fi
  local bytes
  bytes=$(wc -c < "$dst" | tr -d ' ')
  if [[ "$bytes" -gt 307200 ]] && command -v ffmpeg >/dev/null 2>&1; then
    # Quantize with a high-quality 256-color palette only if a screenshot still exceeds 300 KB.
    ffmpeg -loglevel error -y -i "$src" -vf "split[s0][s1];[s0]palettegen=max_colors=256:stats_mode=single[p];[s1][p]paletteuse=dither=floyd_steinberg" "$dst"
  fi
}

snap_pair() {
  local scene="$1" name="$2" demo="$3"
  for theme in light dark; do
    local raw="$TMP/${name}-${theme}.png"
    local dst="$OUT/${name}-${theme}.png"
    local home="$TMP/home-${name}-${theme}"
    mkdir -p "$home"
    if [[ "$demo" == "1" ]]; then
      COPPERWICK_HOME="$home" COPPERWICK_DEMO=1 \
        "$BIN" --scene "$scene" --snap "$raw" --size 1280x820 --scale 1 --theme "$theme" --settle >/dev/null 2>&1
    else
      COPPERWICK_HOME="$home" \
        "$BIN" --scene "$scene" --snap "$raw" --size 1280x820 --scale 1 --theme "$theme" --settle >/dev/null 2>&1
    fi
    optimize_png "$raw" "$dst"
    printf "  %-34s %6d KB\n" "$dst" "$(( $(wc -c < "$dst") / 1024 ))"
  done
}

echo "==> Capturing documentation & website screenshots (light and dark)"
# Clean sample-household views (banner hidden via COPPERWICK_DEMO=1) for hero and feature showcases
snap_pair overview         overview         1
snap_pair transactions     transactions     1
snap_pair import           import-layout    1
snap_pair import-review    import-review    1
snap_pair budget           budget-monthly   1
snap_pair envelope         budget-envelope  1
snap_pair reports          reports-spending 1
snap_pair reports-trends   reports-trends   1
snap_pair reports-cashflow reports-cashflow 1
snap_pair ask              ask              1
snap_pair accounts         accounts         1
snap_pair bills            bills            1
snap_pair organize         organize         1
snap_pair settings         settings         1

# First-run, passphrase lock, and sample-mode banner views
snap_pair welcome          welcome          0
snap_pair unlock           unlock           0
snap_pair sample           sample-banner    0

echo "==> Syncing shared screenshots to $SITE_MEDIA"
cp "$OUT/overview-light.png"         "$SITE_MEDIA/screen-overview-light.png"
cp "$OUT/overview-dark.png"          "$SITE_MEDIA/screen-overview-dark.png"
cp "$OUT/import-review-light.png"    "$SITE_MEDIA/screen-import-light.png"
cp "$OUT/import-review-dark.png"     "$SITE_MEDIA/screen-import-dark.png"
cp "$OUT/budget-monthly-light.png"   "$SITE_MEDIA/screen-budget-light.png"
cp "$OUT/budget-monthly-dark.png"    "$SITE_MEDIA/screen-budget-dark.png"
cp "$OUT/ask-light.png"              "$SITE_MEDIA/screen-ask-light.png"
cp "$OUT/ask-dark.png"               "$SITE_MEDIA/screen-ask-dark.png"
cp "$OUT/reports-spending-light.png" "$SITE_MEDIA/screen-reports-light.png"
cp "$OUT/reports-spending-dark.png"  "$SITE_MEDIA/screen-reports-dark.png"
cp "$OUT/unlock-light.png"           "$SITE_MEDIA/screen-unlock-light.png"
cp "$OUT/unlock-dark.png"            "$SITE_MEDIA/screen-unlock-dark.png"
cp "$OUT/overview-light.png"         "$SITE_MEDIA/hero-poster.png"
# Keep legacy aliases for compatibility during site migration
cp "$OUT/import-review-light.png"    "$SITE_MEDIA/screen-import.png"
cp "$OUT/budget-monthly-light.png"   "$SITE_MEDIA/screen-budget.png"
cp "$OUT/ask-light.png"              "$SITE_MEDIA/screen-ask.png"
cp "$OUT/reports-spending-light.png" "$SITE_MEDIA/screen-reports.png"

if command -v ffmpeg >/dev/null 2>&1; then
  echo "==> Building animated workflow GIF ($OUT/workflow.gif) and hero videos"
  # 5-step main workflow: Import Layout -> Review & Dedupe -> Transactions -> Budget -> Ask (Read-only SQL) -> Overview
  ffmpeg -loglevel error -y \
    -loop 1 -t 1.6 -i "$OUT/import-layout-light.png" \
    -loop 1 -t 1.8 -i "$OUT/import-review-light.png" \
    -loop 1 -t 1.6 -i "$OUT/budget-monthly-light.png" \
    -loop 1 -t 2.0 -i "$OUT/ask-light.png" \
    -loop 1 -t 1.8 -i "$OUT/overview-light.png" \
    -filter_complex "\
      [0:v]scale=960:-2:flags=lanczos,format=rgba[v0];\
      [1:v]scale=960:-2:flags=lanczos,format=rgba[v1];\
      [2:v]scale=960:-2:flags=lanczos,format=rgba[v2];\
      [3:v]scale=960:-2:flags=lanczos,format=rgba[v3];\
      [4:v]scale=960:-2:flags=lanczos,format=rgba[v4];\
      [v0][v1]xfade=transition=fade:duration=0.35:offset=1.25[x01];\
      [x01][v2]xfade=transition=fade:duration=0.35:offset=2.70[x02];\
      [x02][v3]xfade=transition=fade:duration=0.35:offset=3.95[x03];\
      [x03][v4]xfade=transition=fade:duration=0.35:offset=5.60[xf];\
      [xf]fps=12,split[s0][s1];\
      [s0]palettegen=max_colors=192:stats_mode=diff[p];\
      [s1][p]paletteuse=dither=bayer:bayer_scale=3[out]" \
    -map "[out]" "$OUT/workflow.gif"
  printf "  %-34s %6d KB\n" "$OUT/workflow.gif" "$(( $(wc -c < "$OUT/workflow.gif") / 1024 ))"

  # Smooth 30fps hero MP4 + WebM for the website from the same 5 screens
  ffmpeg -loglevel error -y \
    -loop 1 -t 1.8 -i "$OUT/overview-light.png" \
    -loop 1 -t 1.8 -i "$OUT/import-review-light.png" \
    -loop 1 -t 1.8 -i "$OUT/budget-monthly-light.png" \
    -loop 1 -t 2.2 -i "$OUT/ask-light.png" \
    -loop 1 -t 1.8 -i "$OUT/reports-trends-light.png" \
    -filter_complex "\
      [0:v]format=yuv420p[v0];\
      [1:v]format=yuv420p[v1];\
      [2:v]format=yuv420p[v2];\
      [3:v]format=yuv420p[v3];\
      [4:v]format=yuv420p[v4];\
      [v0][v1]xfade=transition=fade:duration=0.4:offset=1.4[x01];\
      [x01][v2]xfade=transition=fade:duration=0.4:offset=2.8[x02];\
      [x02][v3]xfade=transition=fade:duration=0.4:offset=4.2[x03];\
      [x03][v4]xfade=transition=fade:duration=0.4:offset=6.0[out]" \
    -map "[out]" -r 30 -c:v libx264 -crf 22 -pix_fmt yuv420p -movflags +faststart "$SITE_MEDIA/hero.mp4"

  ffmpeg -loglevel error -y -i "$SITE_MEDIA/hero.mp4" \
    -c:v libvpx-vp9 -crf 32 -b:v 0 -row-mt 1 -an "$SITE_MEDIA/hero.webm"
  printf "  %-34s %6d KB\n" "$SITE_MEDIA/hero.mp4" "$(( $(wc -c < "$SITE_MEDIA/hero.mp4") / 1024 ))"
  printf "  %-34s %6d KB\n" "$SITE_MEDIA/hero.webm" "$(( $(wc -c < "$SITE_MEDIA/hero.webm") / 1024 ))"
else
  echo "Note: ffmpeg not found; skipped workflow.gif and hero video generation."
fi

if command -v node >/dev/null 2>&1; then
  node scripts/social-preview.mjs || true
fi

echo "==> Done."
