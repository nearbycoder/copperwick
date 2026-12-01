# Privacy

Copperwick is built so your financial data never leaves your computer. It is free, open-source software (MIT) with no accounts, no bank logins, no cloud sync, and no telemetry.

## What stays on your computer — all of it

- Your ledger (accounts, transactions, budgets, rules, bills, goals, net-worth items), the files you import, your Ask questions and their answers, the categorizer's learning, and your settings are stored only in Copperwick's data folder:
  - **macOS:** `~/Library/Application Support/Copperwick`
  - **Windows:** `%APPDATA%\Copperwick` (or `Data\` beside `Copperwick.exe` in portable mode)
  - **Linux:** `$XDG_DATA_HOME/copperwick` (default `~/.local/share/copperwick`)
- The ledger (`copperwick.db`) is encrypted at rest with **SQLCipher (AES-256)**. Its 256-bit key is stored in your OS credential store (macOS Keychain, Windows Credential Manager, or Linux Secret Service), in a private `0600` key file when no keyring is available, or derived from your optional passphrase via **Argon2id** (never saved on disk).
- Automatic and manual backups (`backups/`) are encrypted the same way using `sqlcipher_export`.
- Imported bank files (CSV, OFX, QFX, QIF) are read and parsed in memory on your machine; Copperwick never uploads them or copies raw statements to any server.

## What Copperwick never does

- No user account, sign-in, license check, or subscription.
- No bank logins, Plaid/Yodlee/Finicity aggregators, or screen-scraping.
- No analytics, usage telemetry, crash reporting, or advertising identifiers.
- The optional on-device AI model (Qwen3 via `llama.cpp`) runs locally with no network access and no database connection. It only translates your question into a structured JSON query plan, which Copperwick compiles into parameterised `SELECT` statements and executes on a read-only SQLite connection.

## The only network requests Copperwick makes (both optional)

Copperwick makes zero network requests unless one of these two optional features is used:

1. **Update check** *(enabled by default; toggle in **Settings → About & updates**)*
   - **URL:** `https://nearbycoder.github.io/copperwick-site/update-manifest.json` (served by GitHub Pages).
   - **What happens:** At launch (or when you click **Check now**), Copperwick downloads a small JSON manifest and verifies its Ed25519 signature against the public key compiled into the binary.
   - **What is sent:** Standard HTTP request metadata only (your IP address to GitHub Pages and the app's version in the `User-Agent` header). Zero ledger or user data is sent.
   - **Installers:** If you click **Download update**, your browser opens the release page or asset URL on `https://github.com/nearbycoder/copperwick/releases/`.
   - Turn off **Check for updates automatically** for a completely offline app.

2. **On-device AI model download** *(off until you click **Download model** in **Ask** or **Settings → On-device AI**)*
   - **URLs:** Pinned commit URLs on Hugging Face:
     - `https://huggingface.co/Qwen/Qwen3-0.6B-GGUF/resolve/23749fefcc72300e3a2ad315e1317431b06b590a/Qwen3-0.6B-Q8_0.gguf`
     - `https://huggingface.co/Qwen/Qwen3-1.7B-GGUF/resolve/90862c4b9d2787eaed51d12237eafdfe7c5f6077/Qwen3-1.7B-Q8_0.gguf`
     - `https://huggingface.co/Qwen/Qwen3-4B-GGUF/resolve/bc640142c66e1fdd12af0bd68f40445458f3869b/Qwen3-4B-Q4_K_M.gguf`
   - **What happens:** The GGUF weights file is downloaded once into `models/` and verified against its compiled-in SHA-256 checksum before Copperwick will load it. Your data and questions are never sent to Hugging Face.
   - **Offline alternative:** You can download any of the three GGUF files elsewhere and import it offline from **Settings → On-device AI → Import model file…**.

Clicking **View source** or **Report a bug** opens `https://github.com/nearbycoder/copperwick` in your default web browser.

## Deleting everything

Quit Copperwick and delete the data folder listed above (plus, if used, the OS credential entry `io.github.nearbycoder.Copperwick.ledger`). See [docs/USER-GUIDE.md](docs/USER-GUIDE.md#uninstalling-copperwick) for per-OS uninstall instructions.
