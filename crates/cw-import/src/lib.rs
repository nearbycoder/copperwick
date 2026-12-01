//! Bank and card file import for Copperwick.
//!
//! This crate turns the bytes of a bank or credit-card export into [`RawTxn`]s. It knows nothing
//! about the database or the UI. The app calls, in order:
//!
//! 1. [`detect`] — sniff encoding, format (CSV/TSV, OFX, QFX, QIF) and, for delimited text, the
//!    layout: header row, column roles, date format, decimal style and sign convention.
//! 2. The user may adjust the [`CsvLayout`] in the import wizard (column mapping, date format,
//!    sign). [`fingerprint`] identifies a bank's export so the app can save the adjusted layout as a
//!    [`Profile`] and reuse it next time.
//! 3. [`parse`] — read every transaction with the (possibly edited) detection.
//! 4. [`find_duplicates`] against what the account already holds, and [`match_transfers`]
//!    across accounts.
//!
//! Sign convention everywhere in this crate: **negative = money leaving the account**
//! (a purchase, a withdrawal, a card charge), positive = money arriving.
//!
//! THIS FILE IS THE PUBLIC CONTRACT. The app depends on these names and shapes; extend with new
//! items or new enum variants, but don't rename or remove existing ones.

#![forbid(unsafe_code)]

use chrono::NaiveDate;
use serde::{Deserialize, Serialize};

mod amounts;
mod csv_detect;
mod csv_parse;
mod dates;
mod dedupe;
mod encoding;
mod merchant;
mod ofx;
mod qif;
mod transfers;

pub use dedupe::{DuplicateMatch, DuplicateReason, find_duplicates};
pub use merchant::normalize_merchant;
pub use transfers::{TransferPair, match_transfers};

/// Formats Copperwick reads.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum FileFormat {
    /// Comma, semicolon, tab or pipe separated text (`.csv`, `.tsv`, `.txt`).
    Delimited,
    /// Open Financial Exchange, SGML (1.x) or XML (2.x).
    Ofx,
    /// Quicken's OFX variant (`.qfx`): OFX plus an `INTU.BID` element.
    Qfx,
    /// Quicken Interchange Format.
    Qif,
}

impl FileFormat {
    pub fn label(self) -> &'static str {
        match self {
            FileFormat::Delimited => "CSV",
            FileFormat::Ofx => "OFX",
            FileFormat::Qfx => "QFX",
            FileFormat::Qif => "QIF",
        }
    }
}

/// Text encodings the importer recognises.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum TextEncoding {
    Utf8,
    /// UTF-8 with a byte-order mark.
    Utf8Bom,
    Utf16Le,
    Utf16Be,
    /// Windows-1252 (a superset of ISO-8859-1 for printable text); the usual non-UTF-8 export.
    Windows1252,
}

/// How a date column is written. `order` covers the ambiguous numeric forms.
#[derive(Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum DateFormat {
    /// `2026-10-05`, `2026/10/05`, `20261005`.
    YearMonthDay,
    /// `10/05/2026`, `10-05-26`, `10/5/2026`.
    MonthDayYear,
    /// `05/10/2026`, `05.10.2026`, `5-10-26`.
    DayMonthYear,
    /// `Oct 5, 2026`, `05-Oct-2026`, `5 October 2026`, `October 5 2026`.
    Named,
}

/// Decimal separator of amount columns.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum DecimalStyle {
    /// `1,234.56`
    Dot,
    /// `1.234,56` / `1 234,56`
    Comma,
}

/// How the file says which way money moved.
#[derive(Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum SignConvention {
    /// Negative amounts are money out (most bank accounts).
    Standard,
    /// Positive amounts are money out (many credit-card exports: charges positive, payments negative).
    Inverted,
    /// Separate unsigned debit (out) and credit (in) columns, mapped in [`ColumnMapping`].
    DebitCreditColumns,
    /// An unsigned amount plus a type column; a row whose type (case-insensitive, trimmed) is in
    /// `debit_values` is money out, everything else is money in.
    TypeColumn { debit_values: Vec<String> },
}

/// Which column holds what. Indices are 0-based into a data row.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct ColumnMapping {
    /// The date to book the transaction on (posting date when both exist, unless the user picks otherwise).
    pub date: Option<usize>,
    /// A second date column (transaction date vs posted date), kept for display.
    pub alt_date: Option<usize>,
    /// Description / payee / merchant text.
    pub payee: Option<usize>,
    /// Extra text (memo, details, reference text) appended as the memo.
    pub memo: Option<usize>,
    /// Signed or unsigned single amount column.
    pub amount: Option<usize>,
    /// Unsigned money-out column (with `SignConvention::DebitCreditColumns`).
    pub debit: Option<usize>,
    /// Unsigned money-in column (with `SignConvention::DebitCreditColumns`).
    pub credit: Option<usize>,
    /// Debit/credit type column (with `SignConvention::TypeColumn`).
    pub kind: Option<usize>,
    /// The bank's own category, used only as a hint.
    pub category: Option<usize>,
    pub check_number: Option<usize>,
    /// Running balance after the transaction.
    pub balance: Option<usize>,
    /// ISO 4217 currency code per row.
    pub currency: Option<usize>,
    /// The bank's transaction reference/id, used for duplicate detection.
    pub reference: Option<usize>,
}

/// The layout of a delimited file.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct CsvLayout {
    /// `b','`, `b';'`, `b'\t'` or `b'|'`.
    pub delimiter: u8,
    /// Rows before the header (bank preambles: account name, date range, blank lines).
    pub skip_rows: usize,
    /// Whether the first row after `skip_rows` is a header.
    pub has_header: bool,
    /// Header names, or `Column 1`, `Column 2`, … when there is no header.
    pub headers: Vec<String>,
    pub mapping: ColumnMapping,
    pub date_format: DateFormat,
    pub decimal: DecimalStyle,
    pub sign: SignConvention,
    /// Rows at the end to ignore (totals and footers) — detection sets this when it sees them.
    pub skip_footer_rows: usize,
}

/// What [`detect`] found.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Detection {
    pub format: FileFormat,
    pub encoding: TextEncoding,
    /// Present for [`FileFormat::Delimited`].
    pub csv: Option<CsvLayout>,
    /// 0.0–1.0: how sure detection is about the layout (1.0 for OFX/QFX/QIF). The wizard asks the
    /// user to confirm the mapping when this is below 0.8.
    pub confidence: f32,
    /// Up to 20 data rows split into fields, for the wizard's preview (empty for OFX/QIF).
    pub preview: Vec<Vec<String>>,
    /// Human-readable notes ("Dates look like day/month/year", "Amounts in a separate Debit column").
    pub notes: Vec<String>,
}

/// One transaction exactly as the file states it, normalised.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct RawTxn {
    pub date: NaiveDate,
    /// Signed amount in minor units of the account currency (cents): negative = money out.
    pub amount_minor: i64,
    /// Description as the bank wrote it (trimmed, whitespace collapsed).
    pub payee: String,
    pub memo: Option<String>,
    pub category_hint: Option<String>,
    pub check_number: Option<String>,
    /// OFX FITID or the bank's reference column. Unique per account at the bank, when present.
    pub bank_id: Option<String>,
    pub balance_minor: Option<i64>,
    pub currency: Option<String>,
    /// 1-based line (delimited/QIF) or record number (OFX) in the source, for messages.
    pub line: usize,
    /// QIF split lines / OFX has none: (category, memo, signed amount_minor).
    pub splits: Vec<RawSplit>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct RawSplit {
    pub category_hint: Option<String>,
    pub memo: Option<String>,
    pub amount_minor: i64,
}

/// What the file says about the account it came from.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct AccountHint {
    /// Masked account number, e.g. `••••1234` (never the full number).
    pub number_masked: Option<String>,
    /// `checking`, `savings`, `credit`, `investment`, `cash` or `other`.
    pub kind: Option<String>,
    pub currency: Option<String>,
    pub institution: Option<String>,
    /// Statement/ledger balance and its date, when the file states one.
    pub balance: Option<(i64, NaiveDate)>,
}

/// A row the parser skipped or had to guess about.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ImportWarning {
    pub line: usize,
    pub message: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ParsedFile {
    pub format: FileFormat,
    pub account: AccountHint,
    pub txns: Vec<RawTxn>,
    pub warnings: Vec<ImportWarning>,
}

impl ParsedFile {
    pub fn date_range(&self) -> Option<(NaiveDate, NaiveDate)> {
        let min = self.txns.iter().map(|t| t.date).min()?;
        let max = self.txns.iter().map(|t| t.date).max()?;
        Some((min, max))
    }
}

/// A saved column layout for one bank's export, keyed by [`fingerprint`].
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Profile {
    pub fingerprint: String,
    /// User-visible name, e.g. "Harbor Credit Union checking".
    pub name: String,
    pub layout: CsvLayout,
}

#[derive(Debug, thiserror::Error, PartialEq, Eq)]
pub enum ImportError {
    #[error("The file is empty.")]
    Empty,
    #[error("This doesn't look like a bank export Copperwick can read (CSV, OFX, QFX or QIF).")]
    UnknownFormat,
    #[error("The file couldn't be read as text: {0}")]
    Encoding(String),
    #[error("No date column could be found. Choose the date column in the mapping step.")]
    NoDateColumn,
    #[error("No amount column could be found. Choose the amount (or debit and credit) columns in the mapping step.")]
    NoAmountColumn,
    #[error("Line {line}: {message}")]
    Syntax { line: usize, message: String },
    #[error("No transactions were found in the file.")]
    NoTransactions,
    #[error("The file is larger than 50 MB.")]
    TooLarge,
}

/// The largest file `detect` and `parse` accept.
pub const MAX_FILE_BYTES: usize = 50 * 1024 * 1024;

/// Sniff the encoding, format and (for delimited text) the layout.
pub fn detect(bytes: &[u8], file_name: Option<&str>) -> Result<Detection, ImportError> {
    let _ = (bytes, file_name);
    todo!("implemented in csv_detect / ofx / qif")
}

/// Parse every transaction using `detection` (as returned by [`detect`], possibly edited).
pub fn parse(bytes: &[u8], detection: &Detection) -> Result<ParsedFile, ImportError> {
    let _ = (bytes, detection);
    todo!("implemented in csv_parse / ofx / qif")
}

/// A stable id for "this bank's export layout": the normalised header names, delimiter and column
/// count (and the institution id for OFX). Two exports from the same bank produce the same
/// fingerprint even with different rows.
pub fn fingerprint(detection: &Detection) -> String {
    let _ = detection;
    todo!()
}

/// Apply a saved profile to a fresh detection when the fingerprints match.
pub fn apply_profile(detection: &mut Detection, profile: &Profile) -> bool {
    if fingerprint(detection) != profile.fingerprint {
        return false;
    }
    detection.csv = Some(profile.layout.clone());
    detection.confidence = 1.0;
    true
}

/// A transaction already in the ledger, as duplicate detection and transfer matching see it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct LedgerTxn {
    pub id: i64,
    pub account_id: i64,
    pub date: NaiveDate,
    pub amount_minor: i64,
    pub payee: String,
    pub bank_id: Option<String>,
    pub currency: String,
    /// Already part of a transfer pair (skip in `match_transfers`).
    pub is_transfer: bool,
}
