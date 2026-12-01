#!/usr/bin/env bash
# Run the full local and CI verification suite: formatting, clippy, and all workspace tests.
# Both CI (.github/workflows/ci.yml) and docs/BUILDING.md invoke this script so they stay in sync.
set -euo pipefail
cd "$(dirname "$0")/.."

echo "==> Checking formatting (cargo fmt)"
cargo fmt --all --check

echo "==> Running Clippy (cargo clippy --workspace --all-targets)"
cargo clippy --workspace --all-targets -- -D warnings

echo "==> Running all workspace tests (cargo test --workspace)"
cargo test --workspace --no-fail-fast
