<p align="center">
  <img src="packaging/icons/icon-1024.png" width="96" height="96" alt="Copperwick app icon">
</p>

<h1 align="center">Copperwick</h1>

<p align="center">
  <strong>A private budget that lives on your computer. Free, open source, and no account required.</strong>
</p>

<p align="center">
  <a href="https://github.com/nearbycoder/copperwick/actions/workflows/ci.yml"><img src="https://github.com/nearbycoder/copperwick/actions/workflows/ci.yml/badge.svg" alt="CI status"></a>
  <a href="https://github.com/nearbycoder/copperwick/releases/latest"><img src="https://img.shields.io/github/v/release/nearbycoder/copperwick?color=a45324&label=release" alt="Latest release"></a>
  <a href="LICENSE"><img src="https://img.shields.io/badge/license-MIT-47724f" alt="MIT License"></a>
  <img src="https://img.shields.io/badge/platforms-macOS%20%7C%20Windows%20%7C%20Linux-574b40" alt="Platforms: macOS, Windows, Linux">
</p>

Copperwick is a native Rust desktop budgeting app built with [Rune](https://github.com/anomalyco/rune). Import the statement files your bank already gives you (CSV, OFX, QFX, or QIF), categorize transactions locally with a classifier that learns from your edits, plan with monthly or zero-based envelope budgets, inspect spending reports and net worth, and ask questions in plain English — where every answer shows the exact read-only SQL query and transactions it counted. Your ledger is encrypted at rest with SQLCipher (AES-256), with no accounts, no bank logins, no cloud sync, and no telemetry.

---

<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/images/overview-dark.png">
    <img src="docs/images/overview-light.png" alt="Copperwick Overview screen showing monthly spending, income, savings, net worth, spending donut, 6-month cash flow, budget progress bars, and upcoming bills">
  </picture>
</p>

<p align="center">
  <img src="docs/images/workflow.gif" alt="Animated walkthrough of Copperwick: bank import layout, duplicate and transfer review, monthly budget, plain-English Ask with read-only SQL, and Overview">
</p>

---

## Download

Free, open-source builds for macOS, Windows, and Linux — no sign-up or payment required. Verify any download with [`SHA256SUMS.txt`](https://github.com/nearbycoder/copperwick/releases/latest/download/SHA256SUMS.txt).

| Platform | Download | File type | Size | Minimum OS | Checksums |
| --- | --- | --- | --- | --- | --- |
| **macOS** (Apple silicon & Intel) | [Copperwick-macos-universal.dmg](https://github.com/nearbycoder/copperwick/releases/latest/download/Copperwick-macos-universal.dmg) | Universal `.dmg` | ~35 MB | macOS 12 Monterey | [SHA256SUMS.txt](https://github.com/nearbycoder/copperwick/releases/latest/download/SHA256SUMS.txt) |
| **Windows** (x64 installer) | [Copperwick-windows-x64-setup.exe](https://github.com/nearbycoder/copperwick/releases/latest/download/Copperwick-windows-x64-setup.exe) | NSIS `.exe` installer | ~16 MB | Windows 10 (64-bit) | [SHA256SUMS.txt](https://github.com/nearbycoder/copperwick/releases/latest/download/SHA256SUMS.txt) |
| **Windows** (x64 portable) | [Copperwick-windows-x64-portable.zip](https://github.com/nearbycoder/copperwick/releases/latest/download/Copperwick-windows-x64-portable.zip) | Portable `.zip` | ~29 MB | Windows 10 (64-bit) | [SHA256SUMS.txt](https://github.com/nearbycoder/copperwick/releases/latest/download/SHA256SUMS.txt) |
| **Linux** (x86_64 AppImage) | [Copperwick-linux-x86_64.AppImage](https://github.com/nearbycoder/copperwick/releases/latest/download/Copperwick-linux-x86_64.AppImage) | `.AppImage` | ~33 MB | glibc 2.35+ (Ubuntu 22.04+) | [SHA256SUMS.txt](https://github.com/nearbycoder/copperwick/releases/latest/download/SHA256SUMS.txt) |
| **Linux** (Debian / Ubuntu) | [copperwick_amd64.deb](https://github.com/nearbycoder/copperwick/releases/latest/download/copperwick_amd64.deb) | `.deb` package | ~22 MB | Ubuntu 22.04 / Debian 12+ | [SHA256SUMS.txt](https://github.com/nearbycoder/copperwick/releases/latest/download/SHA256SUMS.txt) |

**Website:** [nearbycoder.github.io/copperwick-site](https://nearbycoder.github.io/copperwick-site/) · **All releases & release notes:** [github.com/nearbycoder/copperwick/releases](https://github.com/nearbycoder/copperwick/releases)

> **Note on unsigned builds:** Releases are currently unsigned (ad-hoc signed on macOS), so macOS Gatekeeper and Windows SmartScreen show a one-time warning on first launch. See [First launch of an unsigned build](#first-launch-of-an-unsigned-build) below for the exact steps.

---

## Features

### Smart bank file import (CSV, OFX, QFX & QIF)
Drag and drop statements straight from your bank or card issuer without handing over bank credentials. Copperwick detects international encodings, date formats, and inverted credit-card signs, saves each bank's column layout, skips duplicates, and matches transfers between your accounts automatically.

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/images/import-review-dark.png">
  <img src="docs/images/import-review-light.png" alt="Copperwick Import Wizard Review step showing new rows, skipped duplicates, matched transfers, and auto-categorized transactions">
</picture>

### Monthly and zero-based envelope budgets
Choose classic monthly spending caps or zero-based envelopes with automatic carry-over into the next month. Edit any budget cell inline or seed a new month from your historical averages in one click.

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/images/budget-envelope-dark.png">
  <img src="docs/images/budget-envelope-light.png" alt="Copperwick Budget screen in zero-based Envelope mode showing Ready to assign and carry-over balances">
</picture>

### Plain-English Ask with transparent read-only SQL
Ask questions like *"What did I spend on groceries in October vs September?"* or *"Top 5 merchants this year"*. A deterministic built-in parser answers common questions immediately, and an optional on-device Qwen3 model handles freer phrasing — every answer runs through a read-only SQLite authorizer and displays the exact SQL and matching transactions.

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/images/ask-dark.png">
  <img src="docs/images/ask-light.png" alt="Copperwick Ask screen answering a plain-English spending comparison with Read-only SQL card and matching transactions">
</picture>

### Spending, trends, merchants & cash-flow reports
Inspect where your money goes across categories and merchants, compare monthly spending against your average on a clean trend chart, and track your net cash flow and savings rate over time.

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/images/reports-trends-dark.png">
  <img src="docs/images/reports-trends-light.png" alt="Copperwick Reports Trends view with monthly bars and dashed copper average line">
</picture>

### On-device categorizing & rules with live previews
Every category edit teaches merchant memory and retrains a fast local naive Bayes classifier on your machine. Write explicit rules with instant match previews before saving, and undo any edit or import with one shortcut.

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/images/organize-dark.png">
  <img src="docs/images/organize-light.png" alt="Copperwick Categories and Rules screen showing category groups, local categorizer status, and rules">
</picture>

### Accounts, net worth, recurring bills & savings goals
Track checking, savings, credit cards, multi-currency accounts, and manual assets or liabilities on a 12-month net-worth chart, while Copperwick automatically finds recurring bills with reminders and tracks your savings goals.

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/images/accounts-dark.png">
  <img src="docs/images/accounts-light.png" alt="Copperwick Accounts and Net Worth screen with 12-month trajectory chart and asset and liability lists">
</picture>

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/images/bills-dark.png">
  <img src="docs/images/bills-light.png" alt="Copperwick Bills and Goals screen with detected recurring bills and savings goals">
</picture>

### Encrypted vault, automatic backups & clean export
Your ledger is encrypted at rest with SQLCipher (AES-256), unlocked via your OS keychain or an optional Argon2id passphrase, backed up automatically every day, and exportable anytime to CSV or full JSON.

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/images/unlock-dark.png">
  <img src="docs/images/unlock-light.png" alt="Copperwick passphrase unlock screen protected with SQLCipher AES-256 and Argon2id">
</picture>

### Native across macOS, Windows & Linux
No Electron browser engine: Copperwick renders natively on Metal (macOS), DirectX/Vulkan (Windows), and Wayland/X11 (Linux) with bundled typography and crisp light and dark themes.

<table>
  <tr>
    <td align="center"><strong>macOS (real window)</strong><br>
      <picture>
        <source media="(prefers-color-scheme: dark)" srcset="docs/images/macos-window-dark.png">
        <img src="docs/images/macos-window-light.png" alt="Copperwick native window on macOS">
      </picture>
    </td>
    <td align="center"><strong>Windows x64 (CI render)</strong><br>
      <picture>
        <source media="(prefers-color-scheme: dark)" srcset="docs/images/windows-overview-dark.png">
        <img src="docs/images/windows-overview-light.png" alt="Copperwick rendered on Windows x64">
      </picture>
    </td>
    <td align="center"><strong>Linux x64 (CI render)</strong><br>
      <picture>
        <source media="(prefers-color-scheme: dark)" srcset="docs/images/linux-overview-dark.png">
        <img src="docs/images/linux-overview-light.png" alt="Copperwick rendered on Linux x64">
      </picture>
    </td>
  </tr>
</table>

---

## How it works

1. **Open Copperwick and pick sample data or your own encrypted ledger.** Try eighteen months of fictional household data immediately, or create a fresh encrypted ledger in your currency with an optional passphrase.

   <picture>
     <source media="(prefers-color-scheme: dark)" srcset="docs/images/welcome-dark.png">
     <img src="docs/images/welcome-light.png" alt="Step 1: Copperwick Welcome screen">
   </picture>

2. **Drop a CSV, OFX, QFX, or QIF statement from your bank.** Copperwick detects the layout, encoding, dates, and sign convention and remembers the mapping for that bank.

   <picture>
     <source media="(prefers-color-scheme: dark)" srcset="docs/images/import-layout-dark.png">
     <img src="docs/images/import-layout-light.png" alt="Step 2: Import Wizard Layout detection">
   </picture>

3. **Review duplicates, transfers, and auto-assigned categories, then commit.** Already-imported rows are skipped automatically, transfers between your accounts are paired, and every import can be undone.

   <picture>
     <source media="(prefers-color-scheme: dark)" srcset="docs/images/import-review-dark.png">
     <img src="docs/images/import-review-light.png" alt="Step 3: Import Wizard Review step">
   </picture>

4. **Review uncategorized transactions and set your budget.** Each choice immediately teaches the local categorizer, and your monthly or envelope budget updates live.

   <picture>
     <source media="(prefers-color-scheme: dark)" srcset="docs/images/transactions-dark.png">
     <img src="docs/images/transactions-light.png" alt="Step 4: Transactions register with inline category review">
   </picture>

   <picture>
     <source media="(prefers-color-scheme: dark)" srcset="docs/images/budget-monthly-dark.png">
     <img src="docs/images/budget-monthly-light.png" alt="Step 4b: Monthly budget progress">
   </picture>

5. **See the full picture and ask questions in plain English.** Check Overview, Reports, Net Worth, and Ask — every answer proves itself with read-only SQL and exact transactions.

   <picture>
     <source media="(prefers-color-scheme: dark)" srcset="docs/images/macos-window-dark.png">
     <img src="docs/images/macos-window-light.png" alt="Step 5: Real macOS window showing Copperwick Overview in sample-data mode">
   </picture>

---

## Getting started

### Installing Copperwick

- **macOS:** Download `Copperwick-macos-universal.dmg`, open it, and drag **Copperwick.app** into **Applications**.
- **Windows (installer):** Download and run `Copperwick-windows-x64-setup.exe` (installs per-user into `%LOCALAPPDATA%\Programs\Copperwick` with no administrator prompt required).
- **Windows (portable):** Download `Copperwick-windows-x64-portable.zip`, extract it anywhere (even a USB drive), and run `Copperwick.exe`. Because `portable.txt` sits next to the executable, your encrypted ledger stays inside the `Data\` folder beside it.
- **Linux (AppImage):**
  ```sh
  chmod +x Copperwick-linux-x86_64.AppImage
  ./Copperwick-linux-x86_64.AppImage
  ```
  *(If FUSE 2 is not installed, run `./Copperwick-linux-x86_64.AppImage --appimage-extract-and-run` or install `libfuse2`.)*
- **Linux (Debian / Ubuntu `.deb`):**
  ```sh
  sudo apt install ./copperwick_amd64.deb
  ```

### First launch of an unsigned build

Because Copperwick is currently distributed without a paid Apple Developer ID or Windows Authenticode certificate, your OS shows a one-time warning the very first time you launch a downloaded build:

- **macOS (Gatekeeper):**
  1. Copy **Copperwick.app** to **Applications** first.
  2. Double-click **Copperwick** once and dismiss the warning dialog (**Done** / **Cancel**).
  3. Open **System Settings → Privacy & Security**, scroll to **Security**, and click **Open Anyway** beside *"Copperwick was blocked to protect your Mac"*.
  4. Authenticate and click **Open**.
  *(Terminal equivalent: `xattr -dr com.apple.quarantine /Applications/Copperwick.app`.)*
- **Windows (Microsoft Defender SmartScreen):**
  1. Double-click `Copperwick-windows-x64-setup.exe` (or `Copperwick.exe`).
  2. On *"Windows protected your PC"*, click **More info**.
  3. Click **Run anyway**.

*(You only need to do this once per newly downloaded release; see [docs/TROUBLESHOOTING.md](docs/TROUBLESHOOTING.md#unsigned-app-warnings-on-first-launch) for details.)*

### Permissions Copperwick asks for

Copperwick **never** requests camera, microphone, screen recording, contacts, location, or Full Disk Access. Only two optional system features may prompt for permission:

| Permission | Why Copperwick uses it | How to grant or revoke |
| --- | --- | --- |
| **Notifications** *(optional)* | Alerts when a recurring bill is due tomorrow or a bank import finishes. | Toggle inside Copperwick (**Settings → General → Notifications**), or manage in macOS **System Settings → Notifications → Copperwick** / Windows **Settings → System → Notifications** / Linux desktop settings. |
| **OS Keychain / Credential Store** *(optional; default when no passphrase is set)* | Stores the random 256-bit SQLCipher database key under `io.github.nearbycoder.Copperwick.ledger`. | Click **Always Allow** if macOS Keychain prompts after an upgrade, or switch to a **Passphrase** in **Settings → Security** (which uses Argon2id and deletes the keychain entry). |

### First-run guide

1. Launch Copperwick and click **Explore with sample data** to test budgets, reports, and Ask immediately, **or** select your main currency and click **Create my ledger**.
2. To add passphrase protection right away (or later), toggle **Ask for a passphrase when Copperwick opens** (or visit **Settings → Security**).
3. Press `Cmd+I` / `Ctrl+I` to import your first CSV, OFX, QFX, or QIF statement.
4. When done exploring sample data, click **Start my own ledger** in the top sample banner.

### Where to find Copperwick afterwards

- **macOS:** **Applications → Copperwick**, Spotlight, Dock, and the **menu-bar icon** (closing the window keeps Copperwick in the menu bar for quick access; quit via `Cmd+Q` or the menu-bar menu).
- **Windows:** **Start menu → Copperwick** and the **system tray** notification area.
- **Linux:** Your desktop **Application Launcher** (under *Office / Finance*) or run `copperwick` in a terminal, plus the **system tray** where supported.

---

## System requirements

| Requirement | Minimum / Recommended |
| --- | --- |
| **Operating system** | **macOS 12 Monterey+** (universal Apple silicon & Intel), **Windows 10/11 (64-bit x64)**, or **Linux x86_64** (`glibc >= 2.35`, e.g., Ubuntu 22.04+, Debian 12+, Fedora 39+, Arch). |
| **CPU & architecture** | Apple silicon (`arm64`) or 64-bit x86 (`x86_64`). |
| **RAM** | **4 GB** minimum for core budgeting and built-in Ask parser; **8 GB+** recommended for Qwen3 1.7B on-device AI; **16 GB+** for optional Qwen3 4B. |
| **GPU (and CPU fallback)** | Hardware GPU acceleration uses **Metal** on Apple silicon Macs and **Vulkan** on Windows/Linux. **Without a GPU (or on Intel Macs / headless drivers):** the app UI falls back to software rendering (`lavapipe` on Linux), and `llama.cpp` automatically falls back to CPU-only inference (you can also force CPU in **Settings → On-device AI → Use the graphics card**). |
| **Disk space** | ~60–100 MB for the app and a typical multi-year ledger + daily backups; plus optional on-device AI model downloads (**639 MB** for Qwen3 0.6B, **1.83 GB** for Qwen3 1.7B, or **2.50 GB** for Qwen3 4B). |
| **Linux display & audio** | Runs on both **Wayland** and **X11**. **PipeWire / PulseAudio is not required** (Copperwick does not record or play audio). Tested automatically in CI on Ubuntu 22.04 (headless Vulkan/lavapipe); physical Linux/Windows desktop testing is community-driven. |

---

## Privacy at a glance

- **Everything stays on your device:** your SQLCipher-encrypted ledger, imported bank files, categorizer model, budgets, reports, backups, and Ask queries never leave your computer.
- **Zero accounts, zero bank logins, zero telemetry, zero crash reporting.**
- **The only network requests Copperwick can ever make (both optional):**
  1. **Signed update check** *(enabled by default; toggle off in **Settings → About** for a completely silent app)*:
     - `https://nearbycoder.github.io/copperwick-site/update-manifest.json` (Ed25519-signed version list)
     - `https://github.com/nearbycoder/copperwick/releases/...` (opened in your browser only when you click **Get the update**)
  2. **Optional on-device AI model download** *(off until you click **Download** in **Ask** or **Settings → On-device AI**)*:
     - `https://huggingface.co/Qwen/Qwen3-0.6B-GGUF/resolve/23749fefcc72300e3a2ad315e1317431b06b590a/Qwen3-0.6B-Q8_0.gguf`
     - `https://huggingface.co/Qwen/Qwen3-1.7B-GGUF/resolve/90862c4b9d2787eaed51d12237eafdfe7c5f6077/Qwen3-1.7B-Q8_0.gguf`
     - `https://huggingface.co/Qwen/Qwen3-4B-GGUF/resolve/bc640142c66e1fdd12af0bd68f40445458f3869b/Qwen3-4B-Q4_K_M.gguf`

Read [PRIVACY.md](PRIVACY.md) for the full breakdown.

---

## Build from source

Copperwick pins Rust `1.99.1` in [`rust-toolchain.toml`](rust-toolchain.toml) and requires a C/C++ compiler and CMake (plus OS libraries on Linux).

```sh
git clone https://github.com/nearbycoder/copperwick.git
cd copperwick
cargo run -p copperwick        # build and run (debug)
scripts/check.sh               # cargo fmt, clippy (-D warnings), and all workspace tests
scripts/smoke.sh               # render every screen headlessly in light and dark
```

See **[docs/BUILDING.md](docs/BUILDING.md)** for full macOS, Windows, and Linux prerequisites, GPU build flags, local installer packaging, and build troubleshooting.

---

## Documentation index

- **[User Guide](docs/USER-GUIDE.md)** — Complete illustrated manual covering every screen, bank imports, budgets, Ask, encryption, backups, settings, shortcuts, and uninstalling.
- **[Building from Source](docs/BUILDING.md)** — Prerequisites, GPU options, running from source, testing, screenshot regeneration, packaging, and build troubleshooting on macOS, Windows, and Linux.
- **[Troubleshooting & FAQ](docs/TROUBLESHOOTING.md)** — Unsigned-app warnings, permissions, HiDPI/Wayland/X11, GPU fallback, forgotten passphrases, import quirks, and collecting logs.
- **[Architecture](ARCHITECTURE.md)** — Component diagram, crate map, threading model, SQLCipher encryption, Ask read-only SQL sandbox, and model/update architecture.
- **[Privacy](PRIVACY.md)** — Exact data locations and every optional network request.
- **[Release Process](RELEASE.md)** — How releases, checksums, signed update manifests, and optional code signing work.
- **[Changelog](CHANGELOG.md)** — Version history and release notes.
- **[Contributing](CONTRIBUTING.md)** — Development workflow, formatting/lints, UI tests, and bank fixture contributions.
- **[Security Policy](SECURITY.md)** — How to report vulnerabilities privately via GitHub Security Advisories.
- **[Code of Conduct](CODE_OF_CONDUCT.md)** — Contributor Covenant v2.1.
- **[Third-Party Notices](THIRD_PARTY_NOTICES.md)** — Complete list of open-source components, fonts, models, and licenses.

---

## Contributing, license & acknowledgements

Contributions are warmly welcomed — see [CONTRIBUTING.md](CONTRIBUTING.md) to get started, or [open an issue](https://github.com/nearbycoder/copperwick/issues) to report a bug or request a bank format.

Copperwick is released under the **[MIT License](LICENSE)** (Copyright © 2026 nearbycoder and contributors).

Built with open-source foundations including [Rune](https://github.com/anomalyco/rune), [SQLCipher](https://github.com/sqlcipher/sqlcipher), [SQLite](https://sqlite.org/), [`llama.cpp`](https://github.com/ggml-org/llama.cpp), [Qwen3](https://huggingface.co/Qwen), [Fraunces](https://github.com/undercasetype/Fraunces), and [Inter](https://github.com/rsms/inter). See [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md) for every crate and license text.
