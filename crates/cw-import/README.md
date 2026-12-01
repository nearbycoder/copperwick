# cw-import

Copperwick's bank and credit-card file importer. It turns the bytes of an export into
`RawTxn`s and knows nothing about the database or the UI. No `unsafe`, no network, and no
dependencies beyond the workspace's `serde`, `serde_json`, `thiserror`, `chrono` and `sha2`
(the CSV tokenizer and the Windows-1252/UTF-16 decoders are hand-rolled).

```text
detect(bytes, file name) ──► Detection (format, encoding, CsvLayout, confidence, preview, notes)
        │  the wizard may edit the layout; fingerprint() + Profile remember it per bank
        ▼
parse(bytes, &detection) ──► ParsedFile (txns, account hints, per-line warnings)
        ▼
find_duplicates(...) against the account · match_transfers(...) across accounts
```

Amounts are signed minor units everywhere: **negative = money leaving the account**.

## Supported formats

### Delimited text (CSV, TSV, `.txt`)

| Area | What is handled |
| --- | --- |
| Encodings | UTF-8, UTF-8 with BOM, UTF-16 LE/BE with BOM, BOM-less UTF-16 (detected from the NUL byte in every other position, as in Excel "Unicode text" exports), Windows-1252/ISO-8859-1 when the bytes aren't valid UTF-8 |
| Structure | `,` `;` tab `\|` delimiters; quoted fields with delimiters, doubled quotes and line breaks; CRLF, LF and CR-only line ends; blank lines; trailing delimiters; ragged rows; preamble lines before the header; total/footer lines after the data; files without a header |
| Headers | Synonyms in English, German, French, Spanish, Dutch, Portuguese and Italian, matched after folding case, accents and punctuation (`Auftraggeber/Empfänger`, `Libellé`, `Check #`). A currency in a header (`Betrag (EUR)`, `Montant en euros`) sets the file currency |
| Columns | posting date vs transaction date vs value date, description/payee/memo, single amount, Debit/Credit (Withdrawals/Deposits, Money Out/In, Paid out/in, Charges/Payments, Soll/Haben, Débit/Crédit, Cargo/Abono, Af/Bij, Dare/Avere…), DR/CR · S/H · Af/Bij type column, bank category, check number, running balance, per-row currency, reference id |
| Dates | `2026-10-05`, `2026/10/05`, `20261005`, `10/05/2026`, `05.10.2026`, `5-10-26`, `Oct 5, 2026`, `05-Oct-2026`, `5 October 2026`, `October 5th 2026`, `5. Okt. 2026`, `5 de octubre de 2026`, times and time zones after the date |
| Amounts | `$1,234.56`, `-1234.56`, `1.234,56`, `1 234,56` (space, no-break and narrow no-break space), `1'234.50`, `(12.34)`, `12.34-`, `12.34 CR`/`DR`, `−12` (Unicode minus), `+5`, currency symbols and codes before or after (`€`, `£`, `R$`, `USD 12.00`, `12,00 EUR`) |
| Minor units | 2 decimals by default; 0 for JPY, KRW, VND, CLP, ISK and friends; 3 for BHD, KWD, OMR, JOD, TND, IQD, LYD. Per-row currency columns are honoured row by row |

### OFX 1.x, OFX 2.x and QFX

SGML with unclosed leaf tags, XML, and the mixtures banks produce (everything on one line,
some leaves closed and some not, entities such as `&amp;` and `&#233;`). Bank (`STMTRS`) and
credit-card (`CCSTMTRS`) statements; `STMTTRN` with `TRNTYPE`, `DTPOSTED`/`DTUSER`
(`20261005`, `20261005120000.000[-5:EST]`), `TRNAMT` (decimal point or comma), `FITID`,
`NAME`, `PAYEE/NAME`, `EXTDNAME`, `MEMO`, `CHECKNUM`; `CURDEF`; `BANKACCTFROM`/`CCACCTFROM`
(the account number is only ever returned masked, `••••1234`); `ACCTTYPE`; `LEDGERBAL`;
`FI/ORG`, `FI/FID` and `INTU.BID` as institution hints. Several statements in one file are
all returned (`ParsedFile::statements`, `RawTxn::statement`) with a note. A file is QFX when
it contains `INTU.BID` or is named `.qfx`. OFX amounts are already signed correctly.

### QIF

`!Type:Bank`, `!Type:CCard`, `!Type:Cash`, `!Type:Oth A`, `!Type:Oth L`; `!Account` blocks
and `!Option:AutoSwitch` account lists (each account becomes a statement; long digit runs in
account names are masked); `D` dates (`10/5/26`, `10/ 5'26`, `10/05/2026`, `5.10.2026`,
`2026-10-05`), `T`/`U`, `P`, `M`, `L` (including `[Account]` transfers, kept as written), `N`
(kept as a check number when it holds digits), `C`, `^`, and splits (`S`/`E`/`$`).
Investment sections, memorized transactions and category/class lists are skipped with a
warning.

## How detection decides

1. **Limits.** More than `MAX_FILE_BYTES` (50 MB) → `TooLarge`; nothing but whitespace →
   `Empty`.
2. **Encoding.** A BOM wins. Otherwise ≥ 40 % NULs in odd (even) byte positions and ≤ 5 % in
   the others means UTF-16 LE (BE). Otherwise valid UTF-8, else Windows-1252. More than 2 %
   control or replacement characters → `UnknownFormat` (binary data).
3. **Format.** `OFXHEADER`/`<OFX>`/`<?OFX` in the first 4 KB → OFX (QFX with `INTU.BID`). A
   first non-blank line starting `!Type:`, `!Account`, `!Option:` or `!Clear:` → QIF.
   Everything else is read as delimited text.
4. **Delimiter.** For each of `,` `;` tab `|`, the first 300 records of the first 128 KB are
   split; the delimiter whose most common field count (≥ 2) fits the most rows wins, with a
   bonus for wider rows and a strong bonus when it splits a row into recognised header names
   (so `05.10.2026;REWE;-12,34` isn't mistaken for comma-separated).
5. **Header and preamble.** The header is the first of the first 50 rows with at least two
   recognised column names (then one) and no date or number cells, followed by data rows.
   Failing that, a row of plain words directly above the first data row with the same width
   counts as a header with unknown names. Without a header, data starts at the first row
   with a date cell and a money cell, and `Column 1`, `Column 2`, … are used as names.
   `skip_rows` counts every line before the header (or first data row), blank lines included.
6. **Column roles.** Header names propose roles; up to 500 data rows check them (a "Valuta"
   column of `EUR` cells becomes the currency, a "Type" column of `DEB`/`DD` codes is text
   rather than a debit/credit indicator, a "Reference" with repeats isn't an id, a "date"
   column without dates is dropped). Roles nobody named are filled from the cells: date
   columns (≥ 80 % dates), money columns (a pair where each row fills exactly one becomes
   debit-then-credit; two filled columns are tested as amount + running balance), the
   wordiest text column as the description, ISO currency codes, DR/CR words. When both a
   posting and a transaction date exist, the posting date books the transaction and the
   other is `alt_date`, which is also used when the posting date is empty (pending rows).
7. **Decimal style.** Every money cell votes: both separators present → the last one is the
   decimal point; one separator followed by 1–2 digits → decimal; followed by exactly 3 →
   a weak vote for thousands. Ties fall back to comma for `;` files, dot otherwise.
8. **Currency.** A header currency, else a `Currency:`/`Währung` preamble line, else the most
   common symbol or code in the money cells. It decides the minor units.
9. **Date format.** All date cells are classified. Year-first and named-month forms are
   unambiguous. For numeric day/month forms, any first part > 12 means day/month and any
   second part > 12 means month/day. When nothing settles it, the reading with smaller jumps
   between consecutive rows wins (statements are in order), else locale cues (`;`, decimal
   comma, a European currency, dotted dates) pick day/month; confidence is then capped at
   0.6 and a note asks the user to check.
10. **Sign convention.** Debit/credit columns → `DebitCreditColumns`. An unsigned amount with
    an indicator column → `TypeColumn` (the `debit_values` list covers DR, D, Debit, S, Soll,
    Af, Dare, Débito, Withdrawal, Sale, Purchase, Charge, Fee…). For a single signed column:
    `CR`-only markers mean unmarked values are charges (`Inverted`), any `DR` marker means
    `Standard`; otherwise a score combines payment/refund/salary/deposit descriptions that
    carry the minority sign (strongest), a running balance that moves with or against the
    amounts (read in reverse for card-labelled files, whose balance is money owed), and the
    share of positive amounts (≥ 75 % positive suggests card-style). Weak evidence caps
    confidence at 0.7 and adds a note.
11. **Footer.** Non-blank lines at the end that don't read as transactions with the final
    layout (totals, closing balances) are counted in `skip_footer_rows`.
12. **Confidence.** Starts at 1.0; −0.25 without a header, −0.1 for each role found from
    cell contents, −0.15 without a description, capped at 0.6 for an unsettled date order,
    0.7 for a weak sign guess, 0.3 when the date or amount column is missing. The wizard
    asks below 0.8. OFX, QFX and QIF are always 1.0.

`parse` then reads every data row with the (possibly edited) layout. Rows it can't read are
skipped with a plain-English `ImportWarning` naming the line; it fails only with
`NoDateColumn`/`NoAmountColumn` when the mapping lacks them, or `NoTransactions`.

## Fingerprints and profiles

`fingerprint` is `csv:` + a hash of the delimiter, column count and folded header names (so
`DATE , description` equals `Date,Description`), `ofx:` + a hash of the institution
(`FI/ORG`, else `INTU.BID`) and account type, or `qif:<account type>`. It never includes row
data or the preamble, so next month's export from the same bank matches and
`apply_profile` reuses the saved layout.

## Merchant names, duplicates and transfers

`normalize_merchant` strips card/POS/ACH/SEPA boilerplate in several languages and
processor prefixes (`SQ *`, `TST*`, `PAYPAL *`, `DD *`, …), keeps the merchant part of
`MERCHANT*REFERENCE`, reduces web addresses to their name, stops at the first store number,
date, phone number or reference code, drops trailing city + state/country codes and legal
suffixes (`Inc`, `GmbH`, `BV`…), and title-cases the rest. Short tokens without vowels
(`CVS`, `KFC`) and short `&` names (`PG&E`, `H&M`) stay upper-case; a table of about 100
entries for well-known chains gives their usual spelling (`McDonald's`, `eBay`, `IKEA`). It is
pure and deterministic, and never returns an empty string for non-blank input (it falls
back to the trimmed input).

`find_duplicates`: a shared bank id (FITID or reference column) scores 1.0. Otherwise the
amount must be equal, currencies compatible and the dates at most 3 days apart; the score is
`0.3 + 0.45 × payee similarity + 0.25 × (1 − day gap / 3)`, capped at 0.98 (0.6 when the two
rows carry different bank ids); below 0.5 is not reported. Payee similarity compares the
cleaned names (word overlap or letter trigrams; one name containing the other scores 0.9).
Pairs are taken greedily from the best score, so each existing row matches at most one
incoming row and genuine repeated purchases survive. Only same-day or next-day matches with
the same payee reach the 0.9 pre-skip level.

`match_transfers`: opposite equal amounts, same currency, different accounts, at most 5 days
apart, neither row already a transfer. Confidence is `0.3 + 0.3 × closeness + 0.4 ×
keywords`, where closeness is `1 − gap / 6` and keywords is 1.0 when both descriptions read
like a transfer ("transfer", "xfer", "payment", "autopay", "online banking", "to/from
savings", "credit card payment", "thank you", "Umbuchung", "virement", "traspaso",
"overboeking", "giroconto"…) and 0.6 when one does. Pairs under 0.5 are dropped; the rest
are taken greedily, best first, so each transaction is in at most one pair.

## Contract additions

All new fields are `#[serde(default)]`, so saved profiles and existing JSON still load:
`Detection::account`, `CsvLayout::currency`, `RawTxn::statement`, `ParsedFile::statements`
and `AccountHint::name`. New public items: `payee_similarity`, `DUPLICATE_MAX_DAY_GAP` and
`TRANSFER_MAX_DAY_GAP`.

## Tests

```sh
cargo test -p cw-import                                   # everything (debug)
cargo test -p cw-import --release --test perf -- --nocapture   # 100,000-row timing
```

- `fixtures/` holds 47 exports imitating banks and card issuers in eleven countries, all
  with fictional institutions, people and account numbers. Each has a `.expect.json`
  (format, encoding, layout, count, first and last transaction, sum, account hints, notes,
  warnings, per-row checks) computed from the ground truth the file was generated from, not
  from parser output. `tools/fixtures/gen_all.py` regenerates them byte for byte.
- `tests/fixtures.rs` runs detect → parse on every fixture; `tests/merchant.rs` has 86
  descriptor cases; `tests/dedupe_transfers.rs`, the module unit tests (dates, amounts,
  encodings, tokenizer, sniffing, headers, OFX, QIF, sign inference) and
  `tests/robustness.rs` (truncated and mutated fixtures, random garbage, hostile structures,
  edited detections; must never panic) complete the suite.

## Known limitations

- Dates without a year (`05 Oct`), year-first two-digit dates (`26/10/05`) and six-digit
  compact dates (`261005`) aren't recognised; two-digit years 00–69 are 20xx, 70–99 are 19xx.
- Only UTF-8, UTF-16 and Windows-1252 are decoded. Mac Roman, ISO-8859-15 (`€` at 0xA4),
  Shift-JIS and similar files decode as Windows-1252 and may show wrong letters. Decoding is
  lossy rather than failing, so `ImportError::Encoding` is currently never returned.
- Header recognition covers seven languages; other languages fall back to content-based
  detection (lower confidence). Multi-row headers aren't supported.
- Without a header, a debit/credit column pair is assumed to be debit first, and a second
  money column is only taken as the balance when it behaves like a running balance.
- Sign inference relies on English and some European keywords. A card export with only
  charges and no card wording is guessed as card-style with low confidence; an export with
  only deposits would be guessed the same way, so the wizard asks.
- Only one memo column is mapped; extra text columns (for example `Buchungstext` next to
  `Verwendungszweck`) are used only when nothing better exists.
- Footer detection only looks at the end of the file; total rows in the middle are skipped
  with a warning.
- OFX: amounts are taken in `CURDEF` (per-transaction `CURRENCY`/`ORIGCURRENCY` are ignored);
  `DTPOSTED` is used as written, without time-zone shifting; `CORRECTACTION=DELETE` rows are
  dropped but `REPLACE` isn't applied; investment statements are skipped.
- QIF amounts are taken as written (negative = money out, Quicken's convention for card
  accounts too). QIF carries no account numbers, only names.
- Merchant clean-up is heuristic. Without a store number, a trailing state/country code
  removes one city word (two for `SAN`/`LOS`/`NEW`…), so a name ending in a state-like word
  can lose its last word, and `CO` is read as "company". Runs of spaces are treated as
  fixed-width field separators only when the descriptor ends with a location code.
- Files are read fully into memory; a 50 MB file peaks at a few times its size. To keep
  pathological files fast, detection ignores columns past the 1,000th, merchant clean-up
  looks at the first 512 characters of a description, and duplicate/transfer matching keeps
  the 32 best candidates per row (ties are spread so runs of identical rows still pair up).
