#!/usr/bin/env bash
# Build the site and copy it, with the Pages workflow, into a checkout of the public site repo.
#
#   site/scripts/publish.sh ../copperwick-site
#
# It only writes files: review the result, then commit and push in the target checkout yourself.
# Environment: BASE_PATH and SITE_ORIGIN are passed to the build (see README.md).
# Pass --allow-placeholders to publish while src/media still holds the placeholder captures.
set -euo pipefail

usage() {
  echo "usage: $0 <path-to-public-repo-checkout> [--allow-placeholders]" >&2
  exit 2
}

[[ $# -ge 1 ]] || usage
target="$1"
allow_placeholders=false
[[ "${2:-}" == "--allow-placeholders" ]] && allow_placeholders=true

site_dir="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
repo_root="$(cd "$site_dir/.." && pwd)"

[[ -d "$target" ]] || { echo "error: $target is not a directory" >&2; exit 1; }
target="$(cd "$target" && pwd)"
[[ -d "$target/.git" ]] || { echo "error: $target is not a git checkout (no .git directory)" >&2; exit 1; }
case "$target" in
  "$repo_root"|"$repo_root"/*) echo "error: the target must be a separate checkout, not inside this repository" >&2; exit 1 ;;
esac

cd "$site_dir"
build_log="$(mktemp)"
trap 'rm -f "$build_log"' EXIT
node scripts/build.mjs | tee "$build_log"
node scripts/check.mjs

if grep -q "still placeholders" "$build_log" && [[ "$allow_placeholders" != true ]]; then
  echo "error: src/media still contains placeholder captures. Replace them, or pass --allow-placeholders." >&2
  exit 1
fi

# Mirror dist/ into the target, keeping the target's own repository files.
# --checksum ensures equal-size files (e.g. update-manifest.json) always update regardless of mtime.
rsync -a --checksum --delete \
  --exclude '.git/' --exclude '.github/' \
  --exclude 'README.md' --exclude 'LICENSE*' --exclude 'CNAME' \
  dist/ "$target/"
mkdir -p "$target/.github/workflows"
cp deploy/pages.yml "$target/.github/workflows/pages.yml"

echo
echo "Copied the site into $target"
echo "Next: cd \"$target\" && git status && git add -A && git commit -m \"Update site\" && git push"
