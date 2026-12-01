<img src="packaging/icons/icon-1024.png" width="96" height="96" alt="">

# Copperwick

**A private budget that lives on your computer. Pay once.**

Copperwick imports the files your bank already gives you (CSV, OFX, QFX, QIF), categorizes them on your computer, and lets you budget, see where the money goes and ask questions in plain English, such as "What did I spend on groceries in October vs September?". Every answer shows the read-only query it ran and the transactions it counted. Your financial data never leaves your machine: no account, no bank login, no telemetry.

Native on **macOS (Apple silicon and Intel), Windows x64 and Linux x64**, built with [Rune](https://github.com/anomalyco/rune). One-time purchase: $39 launch price ($59 regular), with a 14-day full trial; after the trial the app is read-only until activated.

## What's in it

- **Import wizard**: detects common bank and card formats and encodings, remembers each bank's column layout, skips duplicates, matches transfers between accounts, checks the stated balance.
- **On-device categorizer** that learns from every correction (merchant memory plus a naive Bayes text model), and **rules** with live previews.
- **Budgets**: monthly limits or zero-based envelopes with carry-over.
- **Reports**: spending by category and merchant, trends, cash flow; **net worth** with manual assets; **recurring bills** found automatically with reminders; **goals**.
- **Ask**: plain-English questions become a small query plan (by a deterministic parser, or an optional on-device Qwen3 model with grammar-constrained output), compiled to parameterised `SELECT`s over read-only views and run on a connection that can't write.
- **Safety**: SQLCipher-encrypted ledger (key in the system keychain, or a passphrase via Argon2id), daily encrypted backups with restore, CSV/JSON export, undo for every change, a sample household to explore first.
- **Native touches**: menu-bar/tray icon, native menus and shortcuts on macOS, file dialogs and drag-and-drop, notifications for bills, dark and light themes, keyboard navigation and screen-reader labels throughout.

## Repository layout

| Path | What |
| --- | --- |
| `app/` | The desktop app (Rune UI, state, worker threads, tray, licensing, UI tests) |
| `crates/cw-core` | Ledger: encrypted SQLite, domain model, commands with undo, budgets, reports, categorizer, recurring bills, net worth, backups, export, sample data |
| `crates/cw-import` | Bank file detection and parsing (CSV/TSV/OFX/QFX/QIF), merchant clean-up, duplicates, transfers, fixture corpus |
| `crates/cw-ask` | Plain-English Q&A: plan language, rule parser, model prompt and grammar, SQL compiler, read-only executor |
| `crates/cw-llm` | Model catalogue, checksum-verified downloads, llama.cpp engine (Metal / Vulkan / CPU) |
| `crates/cw-license` | Ed25519 license keys (offline verification), trial clock, signed update manifests |
| `tools/cw-keygen` | Key generation, license minting for tests, manifest signing |
| `service/` | Checkout and license service (TypeScript, Cloudflare Workers-compatible) — see `PAYMENTS.md` |
| `site/` | Marketing site source (static) |
| `packaging/` | Icons, macOS bundle files, NSIS installer, Linux desktop entry, license texts |
| `scripts/` | Packaging, smoke tests, notices, release publishing |

## Build and run

Needs Rust 1.99.1, a C/C++ toolchain and CMake (llama.cpp, SQLCipher). Linux also needs `libxkbcommon-dev libwayland-dev libfontconfig-dev`.

```sh
cargo run -p copperwick                      # the app (debug)
cargo test --workspace                       # all tests, including the headless UI tests
scripts/smoke.sh                             # render every screen headlessly, light and dark
cargo run -p copperwick -- --scene overview --snap overview.png --theme dark   # one screen to PNG
scripts/package-macos.sh                     # Copperwick.app + .dmg (universal)
node scripts/e2e-purchase.mjs --app dist/macos/Copperwick.app   # buy on the site → license service → deep link → app licensed
```

`COPPERWICK_HOME=/some/dir` keeps the ledger somewhere other than the usual data folder; `COPPERWICK_KEYSTORE=file` keeps the ledger key in a file instead of the keychain; `COPPERWICK_TODAY=2026-11-28` fixes the date. Headless runs (`--snap`, `--tree`, `--script`) use a temporary folder unless `COPPERWICK_HOME` is set. `COPPERWICK_DEMO=1` hides the sample-data banner in scene captures (the website's screenshots); `COPPERWICK_DEMO=import` also sets up the demo video's transfer match.

Pinned Rune revision and patches are in `Cargo.toml`; check them with the matching CLI: `cargo install --git https://github.com/anomalyco/rune --rev b36eb8295e3dba066c8423f263064e3f64cf36f8 rune-cli && rune check`.

## Documents

- `ARCHITECTURE.md` — how it fits together
- `PAYMENTS.md` — checkout, license service, Stripe setup, keys, deploy
- `RELEASE.md` — signing, notarization, packaging and publishing
- `PRIVACY.md` — what the app does and doesn't do with your data
- `THIRD_PARTY_NOTICES.md` — every third-party component and its license
- `docs/LICENSE_FORMAT.md` — the license key format

Copperwick is proprietary software (see `EULA.md`, a draft pending review).
