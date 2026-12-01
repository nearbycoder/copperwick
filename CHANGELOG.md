# Changelog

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
