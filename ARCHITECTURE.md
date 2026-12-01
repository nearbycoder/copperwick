# Architecture

Copperwick is a native Rust desktop application built on [Rune](https://github.com/anomalyco/rune), [SQLCipher](https://github.com/sqlcipher/sqlcipher), and [`llama.cpp`](https://github.com/ggml-org/llama.cpp). Every financial record, bank import, categorizer model, and plain-English query stays on the user's computer.

## Component overview & data flow

```mermaid
flowchart TB
  subgraph UI["UI Thread — copperwick (Rune + rune-kit)"]
    Views["Screens & Dialogs\n(Overview, Transactions, Budget,\nReports, Ask, Accounts, Bills, Import, Settings)"]
    Book["In-Memory Ledger\ncw_core::Book + Undo/Redo"]
    Derived["Derived Projections\n(Totals, Budgets, Cash Flow, Net Worth)"]
    Views -->|"User actions → Command"| Book
    Book -->|"Instant state update"| Derived
    Derived -->|"Declarative El tree"| Views
  end

  subgraph DBW["Database & I/O Worker Thread"]
    Keystore["Keystore\n(OS Keychain / Key File / Argon2id)"]
    SQLCipher["cw_core::Db\n(SQLCipher AES-256 WAL)"]
    Import["cw_import\n(CSV/OFX/QFX/QIF + Dedup + Transfers)"]
    Backup["Encrypted Backups\n(sqlcipher_export + rotation)"]
    Keystore --> SQLCipher
    Import -->|"Parsed rows"| Views
    SQLCipher --> Backup
  end

  subgraph AIW["AI & Network Worker Thread"]
    RuleParser["cw_ask::parse\n(Deterministic rule parser)"]
    LLM["cw_llm::Engine\n(llama.cpp · Metal / Vulkan / CPU\nGBNF grammar-constrained JSON)"]
    Compiler["cw_ask::ground + compile\n(Parameterised SELECT over qa_* views)"]
    RO["cw_ask::run\n(Read-only SQLite + query_only + authorizer)"]
    Updater["cw_update\n(Ed25519 manifest check — optional)"]
    RuleParser -->|"confidence < 0.8 & model installed"| LLM
    RuleParser -->|"confidence >= 0.8"| Compiler
    LLM -->|"Structured JSON Plan (never SQL)"| Compiler
    Compiler --> RO
    RO -.->|"Read-only SQLCipher handle"| SQLCipher
  end

  Book -->|"Job::Persist(ChangeSet) via mpsc"| SQLCipher
  Views -->|"Job::Ask(question)"| RuleParser
  Views -->|"Job::ReadImport(path)"| Import
  Views -->|"Job::CheckUpdate / Job::DownloadModel"| Updater
  DBW -->|"Reply + Rune waker → poll()"| Views
  AIW -->|"Reply + Rune waker → poll()"| Views
```

## Crates and modules

Copperwick is organized as a Cargo workspace with five library crates, one desktop binary crate, and one maintainer CLI tool:

| Crate / Path | Responsibility | Key dependencies |
| --- | --- | --- |
| `app/` (`copperwick`) | Desktop application: Rune UI screens (`src/ui/`), state (`state.rs`), startup & settings (`boot.rs`, `settings.rs`, `paths.rs`), worker dispatch (`worker.rs`, `replies.rs`), OS keystore (`keystore.rs`), tray icon (`tray.rs`), deterministic scenes (`scenes.rs`), and headless UI tests (`tests.rs`). | `rune`, `rune-kit`, `rune-notify`, `cw-*`, `ureq` |
| `crates/cw-core` | Core domain & encrypted storage: SQLCipher schema and migrations (`PRAGMA user_version`), in-memory `Book`, undoable `Command` / `ChangeSet`, monthly and envelope budgets, spending/trend/cash-flow reports, net worth, recurring-bill detection, goals, on-device categorizer (rules + merchant memory + naive Bayes), encrypted backups (`sqlcipher_export`), CSV/JSON export, and deterministic sample household. | `cw-import`, `rusqlite` (bundled SQLCipher), `argon2`, `chrono` |
| `crates/cw-import` | Pure, I/O-free bank file detection and parsing: CSV/TSV/semicolon/pipe (UTF-8, UTF-16, Windows-1252, European/US/Swiss number and date formats, multi-line quoted fields, preamble stripping), OFX 1.x SGML, OFX 2.x XML, QFX, and QIF; merchant name cleanup, duplicate scoring, and cross-account transfer matching. Includes an extensive fixture corpus under `crates/cw-import/fixtures/`. | `chrono`, `serde` |
| `crates/cw-ask` | Plain-English Q&A engine: structured `Plan` AST, deterministic rule parser (`parse.rs`), GBNF grammar and prompt builder for the optional local LLM (`prompt.rs`), grounding validator (`ground.rs`), parameterised SQL compiler (`compile.rs`), and read-only SQLite authorizer & executor (`run.rs`). | `cw-core`, `rusqlite` |
| `crates/cw-llm` | On-device model management and inference: compiled-in catalogue of pinned Qwen3 GGUF models with Hugging Face commit SHAs and SHA-256 digests, resumable verified HTTP downloads and offline file import, system RAM detection, and `llama.cpp` inference with grammar-constrained greedy sampling. | `llama-cpp-2`, `ureq`, `sha2`, `sysinfo` |
| `crates/cw-update` | Signed update manifest parsing, semantic version comparison, and offline Ed25519 signature verification (`DEFAULT_UPDATE_PUB` or `CW_UPDATE_PUBKEYS`). | `ed25519-dalek`, `base64`, `serde_json` |
| `tools/cw-keygen` | Maintainer CLI for Ed25519 update keypair generation, release manifest creation, signing, and verification (`keypair`, `manifest`, `sign-manifest`, `verify-manifest`). | `cw-update`, `ed25519-dalek`, `sha2` |

## Threading model

- **Nothing touches disk, keychain, model weights, or the network on the UI thread.**
- Interactive runs spawn two background worker threads (`app/src/worker.rs`):
  1. **Database & file worker:** owns the read-write `cw_core::Db` SQLCipher connection, OS credential-store reads/writes, bank file reading/detection, backups, restores, and CSV/JSON exports.
  2. **AI & network worker:** owns the loaded `cw_llm::Engine` context, opens a separate **read-only** SQLCipher connection when answering Ask queries, handles optional resumable model downloads, and runs the optional update-manifest check.
- Worker results flow back over an `mpsc` channel and wake Rune's event loop through `AppHandle::wake()`, where `poll()` drains replies and updates `App`.
- **In-memory `Book` + instant undo:** every mutation goes through `App::exec(Command)`, which updates the in-memory `cw_core::Book` immediately, records an inverse `ChangeSet` on the undo stack, recomputes `Derived` projections once per mutation (never per frame), and sends `Job::Persist(ChangeSet)` to the DB worker to commit atomically in a single SQLite transaction.
- **Deterministic headless mode:** tests and `--snap` / `--script` captures use `Worker::inline()`, running jobs synchronously on the caller's thread so renders and assertions are completely deterministic without sleep timers.

## Storage and encryption

All persistent user data lives in one OS-standard data folder (overridable via `COPPERWICK_HOME`, or `Data/` beside `Copperwick.exe` when `portable.txt` exists):

| Platform | Default data folder |
| --- | --- |
| macOS | `~/Library/Application Support/Copperwick` |
| Windows | `%APPDATA%\Copperwick` |
| Linux | `$XDG_DATA_HOME/copperwick` (default `~/.local/share/copperwick`) |

Inside the data folder:

- `copperwick.db` — Single SQLCipher database (AES-256-CBC with HMAC-SHA512 page authentication, WAL mode).
- `copperwick.keyinfo` — Non-secret JSON describing the active key mode (`keychain`, `key_file`, or `passphrase`), Argon2id salt/parameters (when passphrase-protected), and a key-verification tag.
- `copperwick.key` — Present only in `key_file` mode (when no OS keyring is available or `COPPERWICK_KEYSTORE=file` is set); written atomically with owner-only permissions (`0600` on Unix).
- `settings.json` — Plain JSON UI preferences needed before unlock (appearance, update check toggle, selected model ID, GPU toggle, tray/notification toggles, daily backup toggle).
- `backups/` — Encrypted database snapshots created via `sqlcipher_export` (automatic daily backups retain the newest 10 plus 1 per month for 6 months).
- `models/` — Optional downloaded or imported Qwen3 `.gguf` files and `.sha256` verification markers.

**Key modes (`app/src/keystore.rs`):**

1. **System keychain (default):** a random 256-bit key is generated on first launch and stored in macOS Keychain, Windows Credential Manager, or Linux Secret Service under service `io.github.nearbycoder.Copperwick.ledger`.
2. **Private key file (fallback):** if the OS credential store is unavailable or declined, the 256-bit key is written atomically to `copperwick.key`.
3. **Passphrase (optional, strongest):** a 256-bit key is derived on each unlock with **Argon2id** (`64 MiB` memory, `3` iterations) and never written to disk or keychain. Rekeying (`Settings → Security`) re-encrypts `copperwick.db` in place via `PRAGMA rekey` and deletes any previously stored keychain entry or key file.

## Categorizing pipeline

When transactions are imported, Copperwick assigns a category in strict priority order:

1. **User rules** (`Organize → Rules`): explicit substring/merchant/account/amount rules evaluated first.
2. **Merchant memory**: exact normalized merchant matches learned from your previous edits and review-queue choices.
3. **Bank-supplied category**: if the OFX/QFX/QIF/CSV file includes a category column that maps cleanly to an existing category.
4. **On-device naive Bayes text classifier**: seeded with ~300 general merchant patterns and continuously retrained locally with your corrections weighted `4×` (applied only when confidence ≥ `0.6`).

## Plain-English questions (`cw-ask`)

```mermaid
flowchart LR
  Q["User Question"] --> P["cw_ask::parse\n(Rule Parser)"]
  P -->|"confidence >= 0.8"| C["cw_ask::compile\n(Parameterised SELECT)"]
  P -->|"confidence < 0.8\n& model installed"| M["cw_llm::Engine\n(Qwen3 + GBNF Grammar)"]
  M --> G["cw_ask::ground\n(Verify filters against\nquestion & real names)"]
  G --> C
  C --> E["cw_ask::run\n(Read-only SQLCipher\nPRAGMA query_only = ON\nSQLite Authorizer)"]
  E --> A["Answer + Chart +\nExact SQL + Matching Txns"]
```

1. **Rule parser first (`cw_ask::parse`):** handles dates (months, quarters, seasons, relative windows like "last 60 days", "October vs September"), measures (spend, income, net/savings, count, top merchants/categories), and names present in the user's ledger.
2. **Optional local model (`cw_llm::Engine`):** if confidence is below `0.8` and a Qwen3 GGUF model is installed, `llama.cpp` generates a compact JSON `Plan` under a dynamically constructed GBNF grammar that restricts category, group, merchant, and account strings to names actually present in the user's ledger. `cw_ask::ground` then strips hallucinated filters not grounded in the question.
3. **Safe compilation & sandboxed execution:** `cw_ask::compile` translates the validated `Plan` into parameterised `SELECT` queries targeting only the read-only `qa_transactions` and `qa_accounts` views. `cw_ask::run` executes them on a connection opened with `SQLITE_OPEN_READ_ONLY`, `PRAGMA query_only = ON`, and a custom SQLite authorizer callback that permits only `SELECT` reads on `qa_*` views and a short allowlist of pure scalar/aggregate functions. Automated tests prove `INSERT`, `UPDATE`, `DELETE`, `DROP`, `PRAGMA`, `ATTACH`, direct base-table reads, and extension loading are all rejected.
4. **Transparency:** every answer returns the exact SQL statements and matching transaction rows so the user can inspect or copy the SQL via **Show work**.

**The language model never writes SQL and never holds a database handle.**

## On-device model management (`cw-llm`)

Copperwick offers three Apache-2.0 **Qwen3** GGUF models, each pinned in [`crates/cw-llm/src/lib.rs`](crates/cw-llm/src/lib.rs) to an exact Hugging Face commit revision and SHA-256 checksum:

| Model | File | Size | Selection rule |
| --- | --- | --- | --- |
| Qwen3 0.6B (`Q8_0`) | `Qwen3-0.6B-Q8_0.gguf` | ~639 MB | Recommended on `< 8 GB` RAM |
| Qwen3 1.7B (`Q8_0`) | `Qwen3-1.7B-Q8_0.gguf` | ~1.83 GB | Recommended on `>= 8 GB` RAM |
| Qwen3 4B (`Q4_K_M`) | `Qwen3-4B-Q4_K_M.gguf` | ~2.50 GB | Optional on `>= 16 GB` RAM |

Downloads support HTTP Range resume (`.part` file), verify the full SHA-256 digest before moving the file into place, and write a `.sha256` marker. Users on offline machines can import any of the three GGUF files from disk (`Settings → On-device AI → Choose file…`) with the same SHA-256 verification.

GPU acceleration uses **Metal** on Apple silicon macOS, **CPU** on Intel macOS, and `llama.cpp` loadable **Vulkan** backends on Windows/Linux (falling back automatically to CPU when no Vulkan driver is present or when **Use the graphics card** is toggled off).

## Update mechanism (`cw-update`)

- When **Check for updates** is enabled (Settings → About), Copperwick fetches `https://nearbycoder.github.io/copperwick-site/update-manifest.json` on launch or when the user clicks **Check now**.
- Only the manifest's **Ed25519 signature** is trusted, verified offline against public keys compiled into the binary (`DEFAULT_UPDATE_PUB`, overridable at build time via `CW_UPDATE_PUBKEYS`).
- Copperwick never self-downloads or silently executes binaries: if a newer version is signed and available, it displays the version and opens the download page in the user's default browser when clicked.

## Testing

- **Unit & integration tests** (`cargo test --workspace`): import fixture corpus across international banks, budget & report math cross-checked against SQL answers, read-only SQL authorizer enforcement, SQLCipher encryption/backup/wrong-key tests, resumable download & SHA-256 verification tests, and Ed25519 update-manifest signature verification tests.
- **Headless UI tests** (`app/src/tests.rs`): exercise the real `App` inside Rune's headless runtime (onboarding, passphrase lock/unlock, legacy beta upgrade cleanup, review-queue categorizing & undo, transaction editing, monthly & envelope budgets, Ask with read-only SQL, Settings → About, keyboard navigation, and an automated accessibility audit requiring every interactive button to have a label).
- **Cross-platform headless smoke renders** (`scripts/smoke.sh`): renders every screen in light and dark modes with the real GPU/software renderer and fonts on macOS, Windows, and Linux in CI.
