# Architecture

## Overview

```
┌──────────────────────────── app (Rune UI thread) ─────────────────────────────┐
│ view(&App) → El      handlers mutate App      poll() drains worker replies   │
│ Book (whole ledger in memory) ── Command ──▶ Applied { changes, undo }        │
│        │ instant UI update                       │                            │
│        ▼                                         ▼ Job::Persist(changes)      │
│ Derived (reports, budget, net worth) recomputed on change                    │
└───────────────┬───────────────────────────────────────────────┬──────────────┘
                │ jobs/replies (mpsc + Rune waker)               │
     ┌──────────▼──────────┐                         ┌───────────▼──────────┐
     │ db thread           │                         │ ai thread            │
     │ cw-core::Db         │  read-only connection   │ cw-llm::Engine       │
     │ (SQLCipher)         │◀──── cw-ask::run ───────│ (llama.cpp)          │
     │ backups, files      │                         │ downloads, updates   │
     └─────────────────────┘                         └──────────────────────┘
```

- **Nothing touches the disk on the UI thread.** The database, files, keychain, model and network all run on two worker threads; replies wake Rune's loop and land in `poll`. Headless runs and tests use an inline worker so captures are deterministic.
- **The ledger lives in memory.** `cw_core::Book` holds every account, category, payee and transaction. A `Command` applied to the `Book` returns the entity `ChangeSet` to persist and the `ChangeSet` that undoes it, so edits are instant, undoable and persisted in one SQLite transaction on the worker.
- **Derived data** (month totals, budget, cash flow, net worth) is recomputed once per change, never per frame.

## Crates

| Crate | Depends on | Notes |
| --- | --- | --- |
| `cw-license` | ed25519-dalek | Offline license verification, trial clock with clock-rollback protection, signed update manifests. Shared format with `service/` (test vectors in `testdata/vectors.json`). |
| `cw-import` | — | Pure parsing and matching; no I/O. Fixture corpus under `fixtures/`. |
| `cw-core` | cw-import, rusqlite (SQLCipher) | Schema + migrations (`PRAGMA user_version`), `Book`, commands, budgets, reports, categorizer, recurring bills, net worth, backups (`sqlcipher_export`), export, sample household. |
| `cw-ask` | cw-core, rusqlite | Plan language, rule parser, model prompt/grammar, grounding of model output, SQL compiler, executor. |
| `cw-llm` | llama-cpp-2, ureq, sysinfo | Model catalogue (pinned Hugging Face revisions + SHA-256), resumable verified downloads, inference with grammar-constrained sampling. |
| `copperwick` (app) | all of the above, rune, rune-kit, rune-notify | Screens, dialogs, worker, keystore, tray, deep links, UI tests. |

## Storage and encryption

- The ledger is one SQLCipher database (`copperwick.db`, AES-256, WAL mode) in the data folder (`~/Library/Application Support/Copperwick`, `%APPDATA%\Copperwick`, `~/.local/share/copperwick`).
- Its 256-bit key is random and kept in the OS credential store (Keychain / Credential Manager / Secret Service), or in a private key file when none is available — or, with a passphrase, derived with Argon2id (64 MiB, 3 passes) and never stored. `copperwick.keyinfo` records which, plus the KDF salt and a key check (no secrets).
- Backups are encrypted copies made with `sqlcipher_export`, rotated (newest 10 + one per month for 6 months).
- Settings (`settings.json`) and the license/trial (`license.json`) are plain JSON next to the ledger.

## Categorizing

Order on import: user rules → merchant memory (your earlier choices) → the bank's own category → the naive Bayes model (≥ 0.6 confidence). The model starts from ~300 seed examples and weights your corrections 4×; every correction also updates merchant memory immediately. On the sample household, held-out precision is above 95% at 90%+ coverage (`cw-core` test `sample_data_accuracy_is_high`; synthetic data, so treat as a sanity check, not a benchmark).

## Plain-English questions

1. The rule parser (`cw_ask::parse`) reads dates (months, quarters, seasons, "last 90 days", "since June", comparisons), measures, groupings, and the ledger's own category/merchant/account names, and reports how much of the question it understood.
2. At ≥ 0.8 confidence its plan is used. Otherwise, if the on-device model is installed, the model writes a plan as JSON under a GBNF grammar that only allows the ledger's real names; `cw_ask::ground` then drops any filter the question doesn't mention and fixes common slips.
3. `cw_ask::compile` turns the plan into parameterised `SELECT`s over the `qa_transactions` / `qa_accounts` views.
4. `cw_ask::run` executes them on a connection opened read-only, with `PRAGMA query_only = ON` and an authorizer that denies everything except reading the `qa_*` views and a short list of pure functions. Tests prove `DELETE`, `UPDATE`, `INSERT`, `DROP`, `PRAGMA`, `ATTACH`, direct table reads and extension loading all fail.
5. The answer keeps the plan, the exact SQL and the matching transactions for "Show work".

The model never writes SQL and never sees a database connection.

## On-device model

Qwen3 GGUF files (Apache-2.0), pinned to a Hugging Face revision and SHA-256: 0.6B Q8 under 8 GB of RAM, 1.7B Q8 otherwise; 4B Q4_K_M is offered on 16 GB+. Downloads resume and are verified before use; an existing file can be imported offline. Inference: Metal on Apple silicon, CPU on Intel Macs, Vulkan through llama.cpp's loadable backends on Windows/Linux (CPU when no Vulkan driver), greedy decoding with grammar-constrained sampling.

## Licensing

Keys are `CW1-<base64url(JSON)>.<base64url(Ed25519 signature)>` (`docs/LICENSE_FORMAT.md`), verified offline against public keys compiled in at build time (`CW_LICENSE_PUBKEYS`). The trial is 14 days from first launch; `TrialClock` remembers the latest time seen, so turning the clock back doesn't extend it. After the trial, every editing command is refused at one choke point (`App::exec`) and the paywall explains what still works. `copperwick://activate?key=…` links reach the app through Rune's URL handling (Info.plist scheme on macOS, a per-user registry entry from the installer on Windows, the desktop entry on Linux, with `rune::single_instance` forwarding links to the running app).

## Testing

- Unit and integration tests in every crate (`cargo test --workspace`): license vectors shared with the TypeScript service, import fixtures, budgets, reports vs SQL answers, read-only enforcement, backups and wrong-key refusal, downloads with resume and checksum failure.
- Headless UI tests (`app/src/tests.rs`) drive the real app through Rune's runtime: onboarding, passphrase lock/unlock, categorizing from the review queue (with undo), editing, budget cells, envelope mode, trial expiry, license activation by dialog and deep link, deactivation, Ask with shown work, error states, keyboard focus, and an accessibility audit that every button has a name.
- `scripts/smoke.sh` renders every screen to PNG in light and dark with the real renderer (CI runs it on all three OSes).
- `service/`: 145 tests against stripe-mock and fabricated signed webhooks (see `PAYMENTS.md`).
