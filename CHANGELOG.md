# Changelog

## 1.2.0 — 2026-12-12

Performance, reliability, security hardening, and dependency updates across every crate, the desktop app, and the website.

### Performance
- **2.5× faster bank file imports:** Zero-copy UTF-8 decoding (`Cow<str>`), zero-allocation delimited cell parsing, stack-buffered numeric/date parsers, zero-allocation merchant prefix stripping, and stack-buffered duplicate/transfer similarity matching cut 100,000-row CSV detection and parsing from `51.8 ms` to `20.4 ms` (`12.4 ms` to `5.1 ms` for 20,000 rows).
- **Indexed ledger engine (`cw-core`):** Added O(1) lookup indices across accounts, categories, payees, and transactions; binary-searched date-range queries and running balances; incremental `apply_changes`; single-pass net-worth sweeps, cash-flow, trends, and budget calculations; pre-compiled rules; and zero-allocation Naive Bayes feature hashing.
- **Responsive desktop UI:** Eliminated per-frame filesystem and Argon2id work on the UI thread; cached computed reports, bills/goals/rules summaries, import mapping previews, theme palettes, keyboard chords, and unit-circle chart geometry; reused persistent read-only SQLite connections and HTTP clients on background workers; and switched month navigation to skip non-month recomputation.
- **Faster Ask queries & leaner website:** Cached prepared SQLite statements, added zero-copy parameter binding, shared merchant lookups across prompt and grammar generation, and added JS/CSS/HTML minification plus background-tab video pausing and safe DOM construction on the site.

### Reliability & security hardening
- Fixed edge-case bugs in `DeleteGroup` (merging budgets and preserving split-transaction categories), `DeleteTxns` (deleting both legs of a transfer cleanly), `apply_changes` duplicate transactions, `i64::MIN` CSV export formatting, tiny donut chart arc inversion, multi-byte UTF-8 truncation in Ask SQL validation, and invalid regex validation in the rule editor.
- Hardened key handling with memory zeroization (`zeroize`) across SQLCipher keys, passphrases, keychain/keyfile loaders, `cw-update` seed decoding, and `cw-keygen`; added rollback on failed rekey; switched atomic writes to `0o600` with `sync_all()`; and streamed large installer files during SHA-256 manifest generation.
- Improved on-device model downloads (`cw-llm`): cached system RAM queries, fixed free-space checks when resuming partial downloads, added immediate cancellation during SHA-256 verification, atomic temp-file imports, and empty-prompt / UTF-8 truncation guards in `llama.cpp` inference.

### Dependencies
- Updated Rune UI framework (`rune`, `rune-kit`, `rune-notify`, and workspace patches), `rusqlite 0.44` (SQLCipher), `ed25519-dalek 3.0`, `argon2 0.6`, `sha2 0.11`, `rand 0.10`, `base64 0.23`, `zeroize 1.9`, `ureq 3.6`, `sysinfo 0.40`, `chrono 0.4.46`, and GitHub Actions workflows. Removed unused workspace dependencies and regenerated [`THIRD_PARTY_NOTICES.md`](THIRD_PARTY_NOTICES.md).

## 1.1.0 — 2026-12-01

Copperwick is now **free and open source** under the [MIT License](LICENSE).

### Open source & removal of paywall
- Removed the 14-day trial, read-only lockout, license key activation, `copperwick://` deep links, and checkout/licensing service. Every feature works without limits, accounts, or activation.
- Quietly cleans up legacy `1.0.0` beta trial and license files (`license.json` and ledger `trial_clock` metadata) on upgrade while keeping your encrypted ledger intact.
- Replaced Settings → License with **Settings → About**, linking to the source repository, issue tracker, and signed update checks.
- Published normal releases directly on `nearbycoder/copperwick` with stable installer filenames (`releases/latest/download/...`), `SHA256SUMS.txt`, and Ed25519-signed `update-manifest.json`.

### Visual polish & responsive layouts
- Audited every screen in light and dark modes across `900×620`, `1280×820`, and `1680×1050` displays at `1×` and `2×` scale, plus real macOS windows.
- Improved responsive card and tile grids across Overview, Transactions, Budget, Reports, Ask, Accounts, Bills & Goals, Categories & Rules, and Import so nothing clips or overlaps down to the `900×620` minimum window size.
- Centered wide-display content (`max-width: 1180 px`), improved dark-mode elevation contrast, and enabled tabular numerals on hero figures.
- Added subtle ledger gridlines to bar charts, a dashed copper average line to Spending Trends, and a concentric copper marker to the Net Worth trajectory.
- Upgraded Ask's "How this was answered" view with a `Read-only SQL` badge, inset monospace SQL cards, and a one-click `Copy SQL` button.
- Aligned Budget column headers, group totals, and editable cells; added focus rings to interactive chips, rows, and cells; deduplicated screen-reader labels on toggles.

### Documentation & CI
- Added complete public documentation: [`README.md`](README.md), [`docs/BUILDING.md`](docs/BUILDING.md), [`docs/USER-GUIDE.md`](docs/USER-GUIDE.md), [`docs/TROUBLESHOOTING.md`](docs/TROUBLESHOOTING.md), [`CONTRIBUTING.md`](CONTRIBUTING.md), [`SECURITY.md`](SECURITY.md), [`CODE_OF_CONDUCT.md`](CODE_OF_CONDUCT.md), and refreshed [`ARCHITECTURE.md`](ARCHITECTURE.md), [`RELEASE.md`](RELEASE.md), [`PRIVACY.md`](PRIVACY.md), and [`THIRD_PARTY_NOTICES.md`](THIRD_PARTY_NOTICES.md).
- Enabled full macOS, Windows, and Linux builds, tests, clippy lints, headless render smoke tests, and Markdown link checks (`lychee`) on every push and pull request.

## 1.0.0 — 2026-12-01 (pre-release)

First pre-release.

- Import CSV, OFX, QFX and QIF files from banks and card issuers, with format detection, saved layouts per bank, duplicate detection, transfer matching and balance checks.
- On-device categorizing that learns from your corrections, plus rules with live previews.
- Monthly budgets or zero-based envelopes with carry-over.
- Reports: spending by category and merchant, trends and cash flow. Net worth with manual assets and liabilities.
- Recurring bills found automatically, with reminders; savings goals.
- Ask questions in plain English; every answer shows the read-only query and the matching transactions. Optional on-device model (Qwen3) for freer questions.
- Encrypted ledger with optional passphrase, daily encrypted backups with restore, CSV and JSON export, undo.
- Sample household to explore before importing.
- macOS (Apple silicon and Intel), Windows x64 and Linux x64. Menu-bar/tray icon, dark and light themes, keyboard navigation and screen-reader labels.
- Builds are not yet code-signed; see the README and download page for first-launch instructions.
