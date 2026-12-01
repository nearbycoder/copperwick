# Copperwick User Guide

Welcome to **Copperwick** — a free, open-source, private personal budget that lives entirely on your computer. This guide walks through every screen, workflow, setting, shortcut, and file format in Copperwick.

## Contents

- [First launch & sample-data mode](#first-launch--sample-data-mode)
- [Overview](#overview)
- [Importing bank & card files](#importing-bank--card-files)
- [Transactions & categorizing](#transactions--categorizing)
- [Budgets (monthly & envelope modes)](#budgets-monthly--envelope-modes)
- [Reports](#reports)
- [Ask questions in plain English](#ask-questions-in-plain-english)
- [Accounts & net worth](#accounts--net-worth)
- [Recurring bills & savings goals](#recurring-bills--savings-goals)
- [Categories, payees & rules](#categories-payees--rules)
- [Multiple currencies](#multiple-currencies)
- [Security, passphrase & encryption](#security-passphrase--encryption)
- [Automatic backups, restore & export](#automatic-backups-restore--export)
- [Settings reference](#settings-reference)
- [Keyboard shortcuts](#keyboard-shortcuts)
- [Supported file formats](#supported-file-formats)
- [Data storage, moving & backups](#data-storage-moving--backups)
- [How updates work](#how-updates-work)
- [Uninstalling Copperwick](#uninstalling-copperwick)

---

## First launch & sample-data mode

The first time you open Copperwick, you see the **Welcome** screen:

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="images/welcome-dark.png">
  <img src="images/welcome-light.png" alt="Copperwick Welcome screen with Explore with sample data and Start my own ledger options">
</picture>

You have two choices:

1. **Explore with sample data:** Loads eighteen months of a realistic fictional household (checking, savings, credit card, auto loan, home value, recurring bills, goals, and categorized transactions) into a real encrypted database so you can try budgets, reports, the import wizard, and Ask before touching your own finances.
2. **Start my own ledger:** Pick your **Main currency** (defaults to your locale), optionally turn on **Ask for a passphrase when Copperwick opens**, and click **Create my ledger**.

### Leaving sample-data mode

While exploring sample data, Copperwick displays a warm **Sample** banner at the top of every screen:

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="images/macos-window-dark.png">
  <img src="images/macos-window-light.png" alt="Copperwick running in a macOS window showing the Sample banner and Overview dashboard">
</picture>

When you are ready to track your real money, click **Start my own ledger** on the banner. Copperwick asks for confirmation, discards the fictional sample ledger, and returns to the Welcome screen so you can create your clean, empty encrypted ledger.

---

## Overview

**Overview** (`Cmd+1` / `Ctrl+1`) summarizes the selected month at a glance:

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="images/overview-dark.png">
  <img src="images/overview-light.png" alt="Copperwick Overview screen showing monthly Spent, Income, Kept, Net Worth, spending donut, 6-month cash flow, budget bars, and upcoming bills">
</picture>

- **Month switcher (`< November 2026 >`):** Step backward or forward through any month in your ledger.
- **Top KPI tiles:** **Spent**, **Income**, **Kept** (savings amount and percentage of income), and **Net Worth**, each with a month-over-month comparison.
- **To Review card:** Appears whenever uncategorized transactions need attention; clicking **Review** jumps straight to the uncategorized filter in Transactions.
- **Where it went:** Spending donut and top-category breakdown for the month.
- **Cash flow · 6 months:** Paired income vs. outflow bar chart across the last six months.
- **Budget & Coming up · 14 days:** Highlights categories closest to (or over) their limit and bills due in the next two weeks.

---

## Importing bank & card files

Copperwick never asks for bank passwords or connects to aggregator services. Instead, you import the standard statement files your bank or card issuer already lets you download.

### Supported formats

| Format | Extensions | Notes |
| --- | --- | --- |
| **CSV / TSV / Delimited** | `.csv`, `.tsv`, `.txt` | Comma, semicolon, tab, or pipe delimiters; UTF-8, UTF-16 LE/BE, and Windows-1252 encodings; US (`1,234.56`), European (`1.234,56`), and Swiss (`1'234.56`) numbers; separate debit/credit columns or signed/inverted credit-card amounts; multi-line quoted fields and bank statement preambles stripped automatically. |
| **OFX 1.x & 2.x** | `.ofx` | Both SGML (OFX 1.x) and XML (OFX 2.x), including multi-statement files, `FITID` duplicate keys, and stated closing balances. |
| **QFX (Quicken)** | `.qfx` | Handled natively alongside OFX, including credit-card statements. |
| **QIF** | `.qif` | Bank and credit-card QIF files, including split transactions and European date orders. |

### How to export files from your bank

1. Sign in to your bank or credit-card website in your browser.
2. Open the checking, savings, or credit-card account you want to track.
3. Look for **Download**, **Export**, **Activity**, or **Statements**.
4. Pick a date range (overlapping ranges are fine — Copperwick skips duplicates automatically).
5. Choose **OFX** or **QFX** if offered (they include exact transaction IDs and stated account balances), or **CSV** otherwise.
6. Drag the downloaded file onto Copperwick's **Import** screen, or press `Cmd+I` / `Ctrl+I` (**Import**) and choose the file.

### Step-by-step Import Wizard

The wizard guides you through four short steps:

#### Step 1 — Layout (delimited files)
Copperwick detects the encoding, delimiter, preamble rows, header row, date format, amount columns, and sign convention automatically. You can inspect the live preview table and override any column mapping or flip the amount sign if your credit card exports charges as positive numbers.

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="images/import-layout-dark.png">
  <img src="images/import-layout-light.png" alt="Import Wizard Step 1 Layout showing detected CSV columns, date format, amount sign, and parsed row preview">
</picture>

Once committed, **Copperwick saves that bank's column layout** so future statements with the same headers map automatically. (OFX, QFX, and QIF files skip straight to Step 2.)

#### Step 2 — Account
Pick an existing account to import into, or choose **A new account** to create one on the spot (Copperwick pre-fills the currency, institution, masked account number, and opening balance from OFX/QFX metadata when present).

#### Step 3 — Review (duplicates, transfers & balance check)
Before touching your ledger, Copperwick shows exactly what will happen:

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="images/import-review-dark.png">
  <img src="images/import-review-light.png" alt="Import Wizard Step 3 Review showing new transactions, skipped duplicates, matched transfers, and auto-categorized count">
</picture>

- **Already imported (duplicates):** Exact matches (by `FITID` or date + amount + normalized payee) are unchecked and tagged `duplicate`; near-matches are tagged `possible duplicate` so you can decide.
- **Transfers:** Opposite-sign transactions of the same amount within a few days in another account (such as a checking-to-savings transfer or credit-card payment) are automatically paired as **Transfer** so they are never double-counted as spending or income.
- **Categorized:** Shows how many new rows were already categorized by your rules, merchant memory, and on-device classifier.
- **Balance check:** If the file includes a closing balance, Copperwick compares it against your post-import account balance and flags any discrepancy.
- You can toggle individual row checkboxes before clicking **Import N transactions**.

#### Step 4 — Done (with one-click Undo)
Every committed import appears under **Recent imports** on the Import screen with an **Undo** button (and `Cmd+Z` / `Ctrl+Z` also undoes the import cleanly).

### Try sample bank files from the fixture corpus

Copperwick's repository includes an open test corpus of synthetic bank statements under [`crates/cw-import/fixtures/`](../crates/cw-import/fixtures/) that you can drag straight into **Import** (in sample-data mode or a test ledger) to try different formats:

- `crates/cw-import/fixtures/ofx1_sgml_checking.ofx` — OFX 1.x SGML checking statement with `FITID`s and balance
- `crates/cw-import/fixtures/ofx2_xml_savings.ofx` — OFX 2.x XML savings statement
- `crates/cw-import/fixtures/qfx_creditcard.qfx` — Quicken QFX credit-card export
- `crates/cw-import/fixtures/qif_bank.qif` & `qif_ccard_splits.qif` — QIF bank & split credit-card files
- `crates/cw-import/fixtures/de_soll_haben.csv`, `fr_debit_credit_1252.csv`, `uk_money_out_in_bom.csv`, `ch_apostrophe_thousands.csv`, `multi_currency.csv` — International CSV dialects and encodings

---

## Transactions & categorizing

**Transactions** (`Cmd+2` / `Ctrl+2`) is your full searchable ledger register:

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="images/transactions-dark.png">
  <img src="images/transactions-light.png" alt="Copperwick Transactions screen with search bar, account and category filters, and inline category chips">
</picture>

- **Search & filters:** Press `Cmd+F` / `Ctrl+F` to focus search (matches merchant, raw bank description, memo, or category), or filter by account, category, **Uncategorized** (the review queue), or date range.
- **Fast inline categorizing:** Click any transaction's category chip to assign or change its category. Every change immediately updates **merchant memory** and retrains the local naive Bayes classifier (your choices carry `4×` weight over built-in seeds).
- **Add or edit transactions:** Press `Cmd+N` / `Ctrl+N` (or click **Add**) to record cash or manual transactions. Click any row to edit date, payee, category, account, memo, split/transfer status, or delete it.
- **Undo & Redo:** Every edit, deletion, category change, and import can be undone with `Cmd+Z` / `Ctrl+Z` and redone with `Cmd+Shift+Z` (or `Ctrl+Y` on Windows/Linux).

---

## Budgets (monthly & envelope modes)

**Budget** (`Cmd+3` / `Ctrl+3`) supports two budgeting philosophies — switch between them at any time in the header:

### Monthly mode
Set a monthly spending limit for each category and watch your progress bars fill throughout the month. Categories over budget highlight in warm terracotta; categories with room left stay calm sage.

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="images/budget-monthly-dark.png">
  <img src="images/budget-monthly-light.png" alt="Copperwick Budget screen in Monthly mode showing budgeted limits, spent totals, and remaining amounts">
</picture>

### Envelope (zero-based) mode
Every dollar of income sits in **Ready to assign** until you assign it to category envelopes. Unspent money in an envelope **carries over** into the next month automatically, so irregular expenses (car maintenance, annual insurance, travel) build up smoothly month over month.

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="images/budget-envelope-dark.png">
  <img src="images/budget-envelope-light.png" alt="Copperwick Budget screen in Envelope zero-based mode showing Ready to assign and envelope carry-over balances">
</picture>

- **Inline editing:** Click any cell in the **Budgeted** / **Assigned** column, type an amount, and press `Enter`.
- **Fill from history:** Populate the current month's budgets from your historical category averages in one click, then adjust as needed.

---

## Reports

**Reports** (`Cmd+4` / `Ctrl+4`) gives you four interactive views with selectable time windows (3 months, 6 months, 12 months, this year, or all time):

### Spending
Category breakdown donut and sorted category list with transaction counts and shares of total spending. Click a category to drill into its transactions.

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="images/reports-spending-dark.png">
  <img src="images/reports-spending-light.png" alt="Copperwick Reports Spending tab with donut chart and category breakdown">
</picture>

### Trends
Monthly spending over time with a **dashed copper average line** so spikes and seasonal swings stand out immediately, plus a month-over-month movers list below.

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="images/reports-trends-dark.png">
  <img src="images/reports-trends-light.png" alt="Copperwick Reports Trends tab showing monthly columns and dashed copper average line">
</picture>

### Merchants & Cash Flow
- **Merchants:** Ranks where you spend the most, with visit counts and average ticket size.
- **Cash Flow:** Monthly income, spending, net saved, and savings rate table plus paired cash-flow bar chart.

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="images/reports-cashflow-dark.png">
  <img src="images/reports-cashflow-light.png" alt="Copperwick Reports Cash Flow tab showing income, spending, and savings rate">
</picture>

---

## Ask questions in plain English

**Ask** (`Cmd+K` / `Ctrl+K`) lets you interrogate your budget in plain English without writing formulas or SQL — and **every answer shows its work**.

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="images/ask-dark.png">
  <img src="images/ask-light.png" alt="Copperwick Ask screen answering a plain-English groceries comparison with Read-only SQL and matching transactions">
</picture>

### Example questions & real answers (from the sample household)

| Question | Answer on the sample household |
| --- | --- |
| *"What did I spend on groceries in October vs September?"* | **You spent $427.07 on Groceries in October 2026.** That's down $266.21 (-38%) from September 2026 ($693.28). |
| *"Top 5 merchants this year"* | **Your top merchant (2026 so far) was Northgate Property Mgmt at $20,350.00**, followed by Harbor CU Auto Loan ($4,235.00), Fernwood Market, and more. |
| *"How much did I save last month?"* | **You brought in $1,795.51 more than you spent in October 2026.** (46 matching transactions shown.) |
| *"Biggest purchases in the last 60 days"* | **10 transactions (last 60 days)** sorted from largest outflow down, with merchant, category, date, and account. |
| *"Spending by category this month"* | **Your top category (this month) was Rent & mortgage at $1,850.00**, followed by Groceries ($482.37), Loan payments ($385.00), and Restaurants ($318.53). |

### How a question becomes a read-only query (why AI can never modify your data)

1. **Deterministic parser first:** Copperwick's built-in rule parser understands dates, periods, comparisons, measures, groupings, and the exact category, merchant, and account names in your ledger. Common questions are answered instantaneously with **zero model download**.
2. **Optional on-device Qwen3 model:** For freer phrasing that the rule parser isn't confident about (`< 0.8`), Copperwick uses the local Qwen3 model (if downloaded) with **GBNF grammar-constrained decoding** to emit a small structured JSON query plan — **never raw SQL**.
3. **Grounding & parameterised SQL:** `cw-ask` drops any filter not supported by your question and compiles the plan into parameterised `SELECT` queries against two read-only SQLite views (`qa_transactions` and `qa_accounts`).
4. **Read-only sandbox:** Queries run on a separate connection opened `SQLITE_OPEN_READ_ONLY` with `PRAGMA query_only = ON` and an authorizer that rejects all writes (`INSERT`, `UPDATE`, `DELETE`, `DROP`, `PRAGMA`, `ATTACH`), direct table reads, and extensions.
5. **Show work & Copy SQL:** Toggle **Show work** on any answer to inspect the exact read-only SQL, click **Copy SQL**, and verify every single transaction counted.

### On-device Qwen3 models

All models are Apache-2.0 GGUF files from the Qwen team, downloaded only when you ask (and verified against a compiled-in SHA-256 checksum):

| Model | Download size | Recommended RAM | Hardware acceleration |
| --- | --- | --- | --- |
| **Qwen3 0.6B (Q8_0)** | 639 MB | `< 8 GB` RAM | Metal (Apple silicon) / Vulkan (Win & Linux) / CPU fallback |
| **Qwen3 1.7B (Q8_0)** | 1.83 GB | `>= 8 GB` RAM | Metal (Apple silicon) / Vulkan (Win & Linux) / CPU fallback |
| **Qwen3 4B (Q4_K_M)** | 2.50 GB | `>= 16 GB` RAM | Metal (Apple silicon) / Vulkan (Win & Linux) / CPU fallback |

You can download a model from **Ask** or **Settings → On-device AI**, remove it anytime to reclaim disk space, or import a pre-downloaded `.gguf` file offline via **Choose file…**.

---

## Accounts & net worth

**Accounts & net worth** (`Cmd+5` / `Ctrl+5`) tracks your cash, checking, savings, and credit-card accounts alongside manual assets and liabilities (such as a home estimate, brokerage balance, mortgage, or student loan):

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="images/accounts-dark.png">
  <img src="images/accounts-light.png" alt="Copperwick Accounts and Net Worth screen with 12-month net worth area chart, accounts list, and manual assets and liabilities">
</picture>

- **12-month net worth trajectory:** Area chart showing how total assets minus liabilities evolved over the past year.
- **On-budget vs. off-budget accounts:** Savings and investment accounts can be tracked for net worth without cluttering monthly spending budgets.
- **Manual assets & liabilities:** Update valuations periodically (`Update value`) to keep a historical trail of your net worth.

---

## Recurring bills & savings goals

**Bills & goals** keeps upcoming obligations and long-term targets in one calm view:

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="images/bills-dark.png">
  <img src="images/bills-light.png" alt="Copperwick Bills and Goals screen showing detected recurring bills with reminder toggles and savings goal progress">
</picture>

- **Automatic bill detection:** Copperwick spots recurring payments (rent, utilities, loans, subscriptions) from your transaction history, predicts the next due date and typical amount, and lets you toggle desktop notifications per bill (**Remind**).
- **Savings goals:** Create target-amount goals (such as an emergency fund or vacation) with optional target dates and link them to an account or track progress manually.

---

## Categories, payees & rules

**Categories & rules** lets you customize your budget structure and automate categorizing:

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="images/organize-dark.png">
  <img src="images/organize-light.png" alt="Copperwick Categories and Rules screen showing category groups, auto-categorizer accuracy, and matching rules">
</picture>

- **Category groups:** Add, rename, or remove categories organized under clear groups (Housing, Living, Discretionary, Debt & Savings, Income).
- **Rules with live preview:** Create rules matching merchant text, description, account, or amount range to assign a category and clean payee name automatically. Copperwick shows how many existing transactions match before you save, and can apply the rule retroactively.
- **On-device categorizer:** Displays how many merchants and corrections the local categorizer has learned from your history.

---

## Multiple currencies

Accounts can be held in different currencies (for example, a USD checking account and a EUR travel card):

1. Your ledger's **Main currency** is chosen on first setup and used for totals, budgets, and reports.
2. When you add or import an account in another currency, Copperwick preserves every transaction's exact original amount and currency.
3. Because Copperwick works offline, it does not fetch exchange rates from external servers. Instead, go to **Settings → Currencies** and click **Set rate** for each foreign currency with an effective date. Copperwick uses the latest rate on or before each transaction's date when computing totals. (Transactions in a currency with no rate yet are safely excluded from converted totals and flagged.)

---

## Security, passphrase & encryption

Your entire ledger (`copperwick.db`) is encrypted on disk with **SQLCipher (AES-256)** from the moment it is created.

- **Default mode (OS keychain):** Copperwick generates a random 256-bit key and stores it in macOS Keychain, Windows Credential Manager, or Linux Secret Service (`io.github.nearbycoder.Copperwick.ledger`). Anyone logged into your OS user account opens Copperwick without typing a password. (If no keyring is available, Copperwick stores the key in a private `0600` file `copperwick.key` next to the database.)
- **Passphrase mode (optional, recommended for shared devices or backups):** Enable **Ask for a passphrase when Copperwick opens** on Welcome, or click **Add a passphrase** in **Settings → Security**. Copperwick derives a 256-bit key from your passphrase using **Argon2id** (`64 MiB` RAM, 3 iterations), re-encrypts the database in place, and deletes the keychain/file copy.

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="images/unlock-dark.png">
  <img src="images/unlock-light.png" alt="Copperwick passphrase unlock vault screen">
</picture>

> **Important — If you forget your passphrase:** Copperwick never stores your passphrase and has no account or recovery server. If you forget it, neither you nor anyone else can decrypt `copperwick.db` or its encrypted backups. Store your passphrase safely in a password manager (or keep periodic unencrypted CSV/JSON exports in an encrypted vault of your own).

---

## Automatic backups, restore & export

Open **Settings → Backups** and **Settings → Your data**:

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="images/settings-dark.png">
  <img src="images/settings-light.png" alt="Copperwick Settings screen showing About, Updates, Appearance, On-device AI, Security, Backups, and Export">
</picture>

- **Automatic daily backups:** Enabled by default (`Back up every day`). At launch (once per day) and before restores, Copperwick creates an encrypted snapshot inside `<data-folder>/backups/` using `sqlcipher_export` (same encryption key as your ledger).
- **Retention policy:** Copperwick automatically keeps the **10 newest backups** plus **1 backup per month for 6 months**.
- **Manual backup & restore:** Click **Back up now** anytime, **Show folder** to open `backups/` in Finder/Explorer/Files, or click **Restore** beside any backup to roll back your ledger (Copperwick automatically takes a safety backup of your current state first).
- **Export transactions (CSV)** (`Cmd+E` / `Ctrl+E`): Opens cleanly in Excel, Numbers, or LibreOffice Calc.
- **Export everything (JSON):** Complete human-readable export of accounts, categories, rules, transactions, budgets, bills, goals, net-worth valuations, and exchange rates so you are never locked in.

---

## Settings reference

| Section | Setting | Default | What it does |
| --- | --- | --- | --- |
| **About** | Check for updates | On | Checks `https://nearbycoder.github.io/copperwick-site/update-manifest.json` on launch for a signed new version. Turn off for a completely silent, zero-network app. |
| **About** | Check now / View source / Report a bug | — | Manually checks for updates, opens the GitHub source repository, or opens the GitHub issue tracker. |
| **General** | Appearance | System | Switch between **System**, **Light**, and **Dark** themes. |
| **General** | Notifications | On | Desktop notifications for upcoming bills (due tomorrow) and completed imports. |
| **On-device AI** | Model selection (0.6B / 1.7B / 4B) | Auto by RAM | Download, switch between, or remove pinned Qwen3 GGUF models. |
| **On-device AI** | Use the graphics card | On | Uses Metal (Apple silicon) or Vulkan (Windows/Linux) for local AI inference; turn off to force CPU-only (takes effect on next launch). |
| **On-device AI** | Use a model file you already have | — | Import a pre-downloaded Qwen3 `.gguf` file offline (verified against its compiled-in SHA-256). |
| **Security** | Add / Change / Remove passphrase | Off (Keychain) | Switch between OS keychain encryption and Argon2id passphrase encryption (`PRAGMA rekey`). |
| **Backups** | Back up every day | On | Automatically creates an encrypted daily backup (retains newest 10 + 1/month for 6 months). |
| **Backups** | Back up now / Show folder / Restore | — | Take an immediate backup, open the backups directory, or restore an earlier snapshot. |
| **Currencies** | Set rate | — | Enter offline exchange rates (with effective dates) for any foreign-currency accounts. |
| **Your data** | Export CSV / Export JSON | — | Export transactions to CSV or your entire ledger to JSON. |

*(The menu-bar / system tray icon is enabled by default in `settings.json` as `"tray": true` and shows this month's summary with quick navigation.)*

---

## Keyboard shortcuts

| Action | macOS | Windows / Linux |
| --- | --- | --- |
| Overview | `Cmd+1` | `Ctrl+1` |
| Transactions | `Cmd+2` | `Ctrl+2` |
| Budget | `Cmd+3` | `Ctrl+3` |
| Reports | `Cmd+4` | `Ctrl+4` |
| Accounts & net worth | `Cmd+5` | `Ctrl+5` |
| Ask a question | `Cmd+K` | `Ctrl+K` |
| Import bank file | `Cmd+I` | `Ctrl+I` |
| Search transactions | `Cmd+F` | `Ctrl+F` |
| New transaction | `Cmd+N` | `Ctrl+N` |
| Export transactions (CSV) | `Cmd+E` | `Ctrl+E` |
| Settings | `Cmd+,` | `Ctrl+,` |
| Undo (when not typing in a text field) | `Cmd+Z` | `Ctrl+Z` |
| Redo | `Cmd+Shift+Z` | `Ctrl+Shift+Z` or `Ctrl+Y` |
| Toggle sidebar | Sidebar shortcut (`Cmd+Option+S` / toggle button) | Toggle button |

All controls support keyboard Tab navigation and include accessibility labels for VoiceOver, Narrator/NVDA, and Orca.

---

## Supported file formats

| Direction | Format | Extensions | Purpose |
| --- | --- | --- | --- |
| **Read** | Delimited text | `.csv`, `.tsv`, `.txt` | Bank & card statement imports |
| **Read** | Open Financial Exchange | `.ofx`, `.qfx` | Bank & card statement imports (OFX 1.x SGML & 2.x XML, Quicken) |
| **Read** | Quicken Interchange Format | `.qif` | Bank & card statement imports |
| **Read** | GGUF model weights | `.gguf` | Offline import of pinned Qwen3 models |
| **Read / Write** | SQLCipher database | `.db`, `.copperwick-backup` | Encrypted ledger and encrypted backups |
| **Read / Write** | JSON | `.json` | Settings (`settings.json`), key metadata (`copperwick.keyinfo`), full ledger export |
| **Write** | CSV | `.csv` | Transaction export for spreadsheets |

---

## Data storage, moving & backups

All of your Copperwick files live in one folder:

| OS | Data folder |
| --- | --- |
| **macOS** | `~/Library/Application Support/Copperwick` |
| **Windows (installed)** | `%APPDATA%\Copperwick` |
| **Windows (portable ZIP)** | `Data\` right beside `Copperwick.exe` (active while `portable.txt` exists) |
| **Linux** | `$XDG_DATA_HOME/copperwick` (default `~/.local/share/copperwick`) |

### Moving Copperwick to a new computer

1. If you do **not** currently use a passphrase, open **Settings → Security** and add a temporary passphrase (this makes your `copperwick.db` self-contained without needing the old machine's keychain).
2. Quit Copperwick on the old computer.
3. Copy the entire data folder (`copperwick.db`, `copperwick.keyinfo`, `settings.json`, `backups/`, and optionally `models/`) to the new computer's data folder.
4. Open Copperwick on the new computer, unlock with your passphrase, and optionally remove the passphrase in **Settings → Security** if you prefer OS keychain unlock on the new machine.

---

## How updates work

When **Check for updates** is enabled, Copperwick fetches a small JSON manifest (`https://nearbycoder.github.io/copperwick-site/update-manifest.json`) on startup and verifies its **Ed25519 signature** offline against the public key built into the binary. If a newer version is signed and available, Copperwick lets you know in **Settings → About** and opens the download page when you click **Get the update**. Copperwick never downloads or executes updates in the background without your action.

---

## Uninstalling Copperwick

Removing the application leaves your encrypted ledger folder intact by default so an upgrade or reinstall never loses your finances. To remove **both** the app and all data:

### macOS
1. Quit Copperwick (from the menu bar icon or `Cmd+Q`).
2. Move `/Applications/Copperwick.app` to the Trash.
3. To delete all ledger data, backups, and downloaded models: delete `~/Library/Application Support/Copperwick`.
4. If you did not use a passphrase, open **Keychain Access**, search for `io.github.nearbycoder.Copperwick.ledger`, and delete the entry.

### Windows
1. Quit Copperwick (right-click the system tray icon → **Quit**).
2. Uninstall **Copperwick** from **Settings → Apps → Installed apps** (or run the uninstaller in `%LOCALAPPDATA%\Programs\Copperwick\Uninstall.exe`). For the portable ZIP, simply delete the extracted folder.
3. To delete all ledger data: remove `%APPDATA%\Copperwick`.
4. If you did not use a passphrase, open **Credential Manager → Windows Credentials** and remove `io.github.nearbycoder.Copperwick.ledger`.

### Linux
1. Quit Copperwick.
2. If installed via `.deb`, run `sudo apt remove copperwick`. If using the AppImage, delete the `.AppImage` file.
3. To delete all ledger data: `rm -rf "${XDG_DATA_HOME:-$HOME/.local/share}/copperwick"`.
4. If your keyring stored the key, delete `io.github.nearbycoder.Copperwick.ledger` in Seahorse / KWalletManager.
