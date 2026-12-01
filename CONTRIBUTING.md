# Contributing to Copperwick

Thank you for helping make Copperwick better. Copperwick is free, open-source software under the [MIT License](LICENSE), and contributions of bug reports, documentation, bank-format fixtures, tests, and code are all welcome.

## Development setup

Follow [docs/BUILDING.md](docs/BUILDING.md) to install the Rust toolchain (pinned in [`rust-toolchain.toml`](rust-toolchain.toml)), C/C++ build tools, CMake, and OS-specific dependencies on macOS, Windows, or Linux.

Quick check once prerequisites are installed:

```sh
git clone https://github.com/nearbycoder/copperwick.git
cd copperwick
scripts/check.sh
```

## Before opening a pull request

Run the exact same checks that CI runs:

```sh
# 1. Format check, Clippy (-D warnings), and all unit/integration/UI tests
scripts/check.sh

# 2. Headless render smoke test across all screens (light and dark)
scripts/smoke.sh
```

If you changed Rust code, format it first with:

```sh
cargo fmt --all
```

If you changed Cargo dependencies (added, removed, or upgraded a crate), regenerate [`THIRD_PARTY_NOTICES.md`](THIRD_PARTY_NOTICES.md) and confirm every new dependency permits free public redistribution:

```sh
python3 scripts/gen-notices.py
```

If you edited Markdown documentation, verify links and anchors with [lychee](https://lychee.cli.rs/) (also checked in CI):

```sh
lychee --offline --include-fragments README.md ARCHITECTURE.md RELEASE.md PRIVACY.md CHANGELOG.md CONTRIBUTING.md SECURITY.md CODE_OF_CONDUCT.md docs/*.md
```

## Adding a UI test or screenshot

Copperwick uses [Rune](https://github.com/anomalyco/rune) for deterministic headless testing and screenshot capture:

1. **Headless UI tests** live in [`app/src/tests.rs`](app/src/tests.rs). They drive the real `App` state through Rune's headless runtime (clicking element keys, typing into fields, asserting on the accessibility/layout tree and ledger state) with an inline worker so tests are fast and deterministic. Add a test whenever you add a screen, dialog, or user flow, and ensure every interactive control has an accessible label (enforced by the accessibility audit test).
2. **Named scenes** live in [`app/src/scenes.rs`](app/src/scenes.rs). To render any scene to a PNG locally:
   ```sh
   cargo run -p copperwick -- --scene overview --snap /tmp/overview.png --size 1280x820 --scale 1 --theme light --settle
   ```
   Check new or modified screens in both `light` and `dark` themes, and at both the minimum supported window size (`900x620`) and standard laptop width (`1280x820`).
3. **Regenerating documentation and website screenshots:** run `scripts/screenshots.sh` (requires `ffmpeg` for PNG optimization and `workflow.gif` / hero video generation). Every image in [`docs/images/`](docs/images/) must come from the real app using fictional sample data only and stay at or under 300 KB.

## Adding bank-import fixtures

If your bank exports a CSV, OFX, QFX, or QIF layout that Copperwick misreads:

1. Strip all personal data (names, real account numbers, real balances, addresses) and replace transactions with synthetic ones that preserve the delimiter, encoding, date/number format, and quirks.
2. Add the fixture pair (`<name>.csv` + `<name>.expect.json`) under `crates/cw-import/fixtures/`.
3. Run `cargo test -p cw-import` to verify the corpus.

## Privacy and security guidelines

- Never commit secrets, signing keys, real bank statements, or personal email addresses.
- Keep Copperwick local-first: do not introduce telemetry, analytics, or unrequested network calls.
- Never allow the Ask engine (`cw-ask`) or the on-device LLM (`cw-llm`) to execute write SQL or bypass the read-only authorizer.
- To report a security issue privately, follow [SECURITY.md](SECURITY.md).

## Code of conduct

This project follows the [Contributor Covenant Code of Conduct](CODE_OF_CONDUCT.md).
