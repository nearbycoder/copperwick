//! Reading delimited rows into transactions with a (possibly user-edited) [`CsvLayout`].

use chrono::NaiveDate;

use crate::amounts::parse_amount;
use crate::dates::parse_date;
use crate::delimited::{Record, split};
use crate::text::{collapse_ws, currency_static, digits_for, fold_key, mask_account, mask_name};
use crate::{AccountHint, CsvLayout, FileFormat, ImportError, ImportWarning, ParsedFile, RawTxn, SignConvention};

/// Most per-line warnings kept; the rest are summarised in one line.
const MAX_WARNINGS: usize = 200;

pub(crate) enum RowOutcome {
    Txn(RawTxn),
    /// Nothing on the line; ignore silently.
    Blank,
    /// Not a transaction; the message says why (shown to the user).
    Skip(String),
}

fn cell<'a>(rec: &'a Record<'_>, col: Option<usize>) -> &'a str {
    col.map_or("", |c| rec.get(c).trim())
}

fn text(rec: &Record<'_>, col: Option<usize>) -> Option<String> {
    let s = collapse_ws(cell(rec, col));
    (!s.is_empty()).then_some(s)
}

/// Convert one data row. `file_currency` applies when the row has no currency column.
pub(crate) fn convert_row(rec: &Record<'_>, layout: &CsvLayout, file_currency: Option<&str>) -> RowOutcome {
    let folded_debits = prefold_debits(&layout.sign);
    convert_row_with_debits(rec, layout, file_currency, folded_debits.as_deref())
}

fn prefold_debits(sign: &SignConvention) -> Option<Vec<(&str, String)>> {
    match sign {
        SignConvention::TypeColumn { debit_values } => {
            Some(debit_values.iter().map(|d| (d.trim(), fold_key(d.trim()))).collect())
        }
        _ => None,
    }
}

fn convert_row_with_debits(
    rec: &Record<'_>,
    layout: &CsvLayout,
    file_currency: Option<&str>,
    folded_debits: Option<&[(&str, String)]>,
) -> RowOutcome {
    if rec.is_blank() {
        return RowOutcome::Blank;
    }
    let m = &layout.mapping;
    let date_cell = cell(rec, m.date);
    let date = parse_date(date_cell, &layout.date_format)
        .or_else(|| m.alt_date.and_then(|c| parse_date(rec.get(c), &layout.date_format)));
    let Some(date) = date else {
        return RowOutcome::Skip(if date_cell.is_empty() {
            "Skipped a line with no date.".to_string()
        } else {
            format!("Skipped a line: the date \u{201c}{}\u{201d} couldn't be read.", short(date_cell))
        });
    };
    let row_currency = currency_static(cell(rec, m.currency));
    let currency = row_currency.or(file_currency.and_then(currency_static));
    let digits = digits_for(currency);
    let amount = match row_amount(rec, layout, digits, folded_debits) {
        Ok(a) => a,
        Err(msg) => return RowOutcome::Skip(msg),
    };
    let mut payee = text(rec, m.payee);
    let mut memo = text(rec, m.memo);
    if payee.is_none() {
        payee = memo.take().or_else(|| text(rec, m.kind)).or_else(|| text(rec, m.category));
    }
    let payee = payee.unwrap_or_else(|| "(no description)".to_string());
    if memo.as_deref() == Some(payee.as_str()) {
        memo = None;
    }
    let check_number = text(rec, m.check_number)
        .map(|c| c.trim_start_matches('#').trim().to_string())
        .filter(|c| !c.is_empty() && c.chars().any(|ch| ch != '0'));
    let balance_minor = m.balance.and_then(|c| {
        let a = parse_amount(rec.get(c), layout.decimal, digits)?;
        Some(a.marked_value().unwrap_or(a.minor))
    });
    RowOutcome::Txn(RawTxn {
        date,
        amount_minor: amount,
        payee,
        memo,
        category_hint: text(rec, m.category),
        check_number,
        bank_id: text(rec, m.reference),
        balance_minor,
        currency: currency.map(str::to_string),
        line: rec.line,
        splits: Vec::new(),
        statement: 0,
    })
}

fn short(s: &str) -> String {
    let mut out: String = s.chars().take(40).collect();
    if s.chars().count() > 40 {
        out.push('…');
    }
    out
}

fn row_amount(
    rec: &Record<'_>,
    layout: &CsvLayout,
    digits: u32,
    folded_debits: Option<&[(&str, String)]>,
) -> Result<i64, String> {
    let m = &layout.mapping;
    let parse = |raw: &str| -> Result<Option<crate::amounts::Amount>, String> {
        if raw.is_empty() {
            return Ok(None);
        }
        parse_amount(raw, layout.decimal, digits)
            .map(Some)
            .ok_or_else(|| format!("Skipped a line: the amount \u{201c}{}\u{201d} isn't a number.", short(raw)))
    };
    let missing = || "Skipped a line with no amount.".to_string();
    match &layout.sign {
        SignConvention::Standard | SignConvention::Inverted => {
            let a = parse(cell(rec, m.amount))?.ok_or_else(missing)?;
            let inverted = layout.sign == SignConvention::Inverted;
            Ok(a.marked_value().unwrap_or(if inverted { -a.minor } else { a.minor }))
        }
        SignConvention::DebitCreditColumns => {
            let debit = parse(cell(rec, m.debit))?;
            let credit = parse(cell(rec, m.credit))?;
            if debit.is_none() && credit.is_none() {
                // Some exports put a signed amount in one column for both directions.
                if let Some(a) = parse(cell(rec, m.amount))? {
                    return Ok(a.marked_value().unwrap_or(a.minor));
                }
                return Err(missing());
            }
            let d = debit.map_or(0, |a| a.marked_value().map_or(a.minor.abs(), |v| -v));
            let c = credit.map_or(0, |a| a.marked_value().unwrap_or(a.minor.abs()));
            Ok(c - d)
        }
        SignConvention::TypeColumn { debit_values } => {
            let a = parse(cell(rec, m.amount))?.ok_or_else(missing)?;
            if let Some(v) = a.marked_value() {
                return Ok(v);
            }
            let kind = cell(rec, m.kind);
            let is_debit = if let Some(prefolded) = folded_debits {
                prefolded.iter().any(|(raw, _)| raw.eq_ignore_ascii_case(kind)) || {
                    let folded = fold_key(kind);
                    !folded.is_empty() && prefolded.iter().any(|(_, fk)| fk == &folded)
                }
            } else {
                let folded = fold_key(kind);
                let key = if folded.is_empty() { kind } else { folded.as_str() };
                debit_values.iter().any(|d| {
                    let d = d.trim();
                    d.eq_ignore_ascii_case(kind) || (!key.is_empty() && fold_key(d) == key)
                })
            };
            Ok(if is_debit { -a.minor.abs() } else { a.minor.abs() })
        }
    }
}

/// Index range of data records: after the preamble and header, before the footer lines.
pub(crate) fn data_range(records: &[Record<'_>], layout: &CsvLayout) -> (usize, usize) {
    let start = (layout.skip_rows + usize::from(layout.has_header)).min(records.len());
    let mut end = records.len();
    let mut to_skip = layout.skip_footer_rows;
    while to_skip > 0 && end > start {
        end -= 1;
        if !records[end].is_blank() {
            to_skip -= 1;
        }
    }
    (start, end)
}

pub(crate) fn check_mapping(layout: &CsvLayout) -> Result<(), ImportError> {
    let m = &layout.mapping;
    if m.date.is_none() {
        return Err(ImportError::NoDateColumn);
    }
    let has_amount = match layout.sign {
        SignConvention::DebitCreditColumns => m.debit.is_some() || m.credit.is_some(),
        _ => m.amount.is_some(),
    };
    if !has_amount {
        return Err(ImportError::NoAmountColumn);
    }
    Ok(())
}

pub(crate) fn parse(text: &str, layout: &CsvLayout, file_name_hint: Option<&str>) -> Result<ParsedFile, ImportError> {
    check_mapping(layout)?;
    let records = split(text, layout.delimiter, usize::MAX);
    let (start, end) = data_range(&records, layout);
    let file_currency = layout.currency.as_deref();
    let folded_debits = prefold_debits(&layout.sign);
    let mut txns = Vec::with_capacity(end.saturating_sub(start));
    let mut warnings = Vec::new();
    let mut skipped_beyond_cap = 0usize;
    for rec in &records[start..end] {
        match convert_row_with_debits(rec, layout, file_currency, folded_debits.as_deref()) {
            RowOutcome::Txn(t) => txns.push(t),
            RowOutcome::Blank => {}
            RowOutcome::Skip(message) => {
                if warnings.len() < MAX_WARNINGS {
                    warnings.push(ImportWarning { line: rec.line, message });
                } else {
                    skipped_beyond_cap += 1;
                }
            }
        }
    }
    if skipped_beyond_cap > 0 {
        warnings.push(ImportWarning { line: 0, message: format!("{skipped_beyond_cap} more lines were skipped.") });
    }
    if txns.is_empty() {
        return Err(ImportError::NoTransactions);
    }
    let mut account = account_hint(&records[..layout.skip_rows.min(records.len())], file_name_hint);
    if account.currency.is_none() {
        account.currency = layout.currency.clone().or_else(|| single_currency(&txns));
    }
    account.balance = latest_balance(&txns);
    Ok(ParsedFile {
        format: FileFormat::Delimited,
        account: account.clone(),
        statements: vec![account],
        txns,
        warnings,
    })
}

fn single_currency(txns: &[RawTxn]) -> Option<String> {
    let first = txns.first()?.currency.clone()?;
    txns.iter().all(|t| t.currency.as_deref() == Some(first.as_str())).then_some(first)
}

/// The running balance on the latest date (for newest-first files, the first such row).
fn latest_balance(txns: &[RawTxn]) -> Option<(i64, NaiveDate)> {
    let mut first_date: Option<NaiveDate> = None;
    let mut last_date: Option<NaiveDate> = None;
    let mut max_date: Option<NaiveDate> = None;
    let mut first_at_max: Option<i64> = None;
    let mut last_at_max: Option<i64> = None;
    for t in txns {
        let Some(bal) = t.balance_minor else { continue };
        if first_date.is_none() {
            first_date = Some(t.date);
        }
        last_date = Some(t.date);
        match max_date {
            None => {
                max_date = Some(t.date);
                first_at_max = Some(bal);
                last_at_max = Some(bal);
            }
            Some(m) if t.date > m => {
                max_date = Some(t.date);
                first_at_max = Some(bal);
                last_at_max = Some(bal);
            }
            Some(m) if t.date == m => {
                last_at_max = Some(bal);
            }
            _ => {}
        }
    }
    let max_date = max_date?;
    let newest_first = first_date > last_date;
    let bal = if newest_first { first_at_max? } else { last_at_max? };
    Some((bal, max_date))
}

const CARD_WORDS: &[&str] = &[
    "card",
    "credit card",
    "visa",
    "mastercard",
    "amex",
    "kreditkarte",
    "karte",
    "carte",
    "tarjeta",
    "carta",
    "creditcard",
    "kaart",
    "cartao",
    "credito",
];
const SAVINGS_WORDS: &[&str] = &[
    "savings",
    "saving",
    "sparkonto",
    "tagesgeld",
    "epargne",
    "livret",
    "ahorro",
    "spaarrekening",
    "risparmio",
    "poupanca",
];
const CHECKING_WORDS: &[&str] = &[
    "checking",
    "chequing",
    "current account",
    "girokonto",
    "compte courant",
    "cuenta corriente",
    "betaalrekening",
    "conto corrente",
    "conta corrente",
];
const NUMBER_WORDS: &[&str] = &[
    "account",
    "acct",
    "konto",
    "kontonummer",
    "compte",
    "cuenta",
    "rekening",
    "conto",
    "conta",
    "iban",
    "card",
    "karte",
    "carte",
    "tarjeta",
    "carta",
    "kaart",
    "cartao",
    "number",
    "nummer",
    "numero",
    "no",
];

/// Preamble labels whose value is the account's name ("Account Name:,Everyday Checking").
const NAME_LABELS: &[&str] = &[
    "account name",
    "account nickname",
    "account description",
    "account title",
    "account",
    "nickname",
    "kontoname",
    "kontobezeichnung",
    "konto",
    "nom du compte",
    "intitule du compte",
    "compte",
    "nombre de la cuenta",
    "nombre cuenta",
    "cuenta",
    "rekeningnaam",
    "naam rekening",
    "rekening",
    "nome conto",
    "conto",
    "nome da conta",
    "conta",
];

/// `label: value` from a preamble line, either as separate cells or one cell with a colon.
fn label_value(rec: &Record) -> Option<(String, String)> {
    let cells: Vec<&str> = rec.fields.iter().map(|f| f.trim()).filter(|f| !f.is_empty()).collect();
    match cells.as_slice() {
        [] => None,
        [one] => one.split_once(':').map(|(l, v)| (l.to_string(), v.trim().to_string())),
        [label, rest @ ..] => Some((label.to_string(), rest.join(" "))),
    }
}

/// The account's name from a labelled preamble line, if it reads like a name rather than a number.
fn name_in(rec: &Record) -> Option<String> {
    let (label, value) = label_value(rec)?;
    if !NAME_LABELS.contains(&fold_key(&label).as_str()) {
        return None;
    }
    let value = collapse_ws(&value);
    // A name has a real word in it; "000123456789" or an IBAN doesn't.
    let wordy = value.split_whitespace().any(|w| w.chars().filter(|c| c.is_alphabetic()).count() >= 3);
    (wordy && value.chars().count() <= 60).then(|| mask_name(&value))
}

/// What the preamble lines (and file name) say about the account.
pub(crate) fn account_hint(preamble: &[Record<'_>], file_name: Option<&str>) -> AccountHint {
    let mut hint = AccountHint::default();
    let mut all_text = file_name.map(fold_key).unwrap_or_default();
    for rec in preamble {
        let line: String = rec.fields.iter().map(|f| f.as_ref()).collect::<Vec<_>>().join(" ");
        let folded = fold_key(&line);
        all_text.push(' ');
        all_text.push_str(&folded);
        if hint.number_masked.is_none() && NUMBER_WORDS.iter().any(|w| crate::text::contains_words(&folded, w)) {
            hint.number_masked = number_in(&line).and_then(|n| mask_account(&n));
        }
        if hint.name.is_none() {
            hint.name = name_in(rec);
        }
        if hint.currency.is_none()
            && (folded.contains("currency")
                || folded.contains("wahrung")
                || folded.contains("devise")
                || folded.contains("moneda")
                || folded.contains("divisa"))
        {
            hint.currency =
                line.split(|c: char| !c.is_ascii_alphabetic()).find_map(currency_static).map(str::to_string);
        }
    }
    let has = |words: &[&str]| words.iter().any(|w| crate::text::contains_words(&all_text, w));
    hint.kind = if has(CARD_WORDS) {
        Some("credit".into())
    } else if has(SAVINGS_WORDS) {
        Some("savings".into())
    } else if has(CHECKING_WORDS) {
        Some("checking".into())
    } else {
        None
    };
    hint
}

/// The longest run of account-number-like tokens (digits, `X`, `*`, `•`, dashes, IBAN prefix).
fn number_in(line: &str) -> Option<String> {
    let mut best: Option<(usize, String)> = None;
    let mut current = String::new();
    let mut digits = 0usize;
    let mut flush = |current: &mut String, digits: &mut usize| {
        if *digits >= 4 && best.as_ref().is_none_or(|(d, _)| *digits > *d) {
            best = Some((*digits, current.clone()));
        }
        current.clear();
        *digits = 0;
    };
    for token in line.split(|c: char| c.is_whitespace() || matches!(c, ':' | ',' | ';' | '(' | ')' | '"')) {
        let numberish = !token.is_empty()
            && token.chars().all(|c| c.is_ascii_digit() || matches!(c, '-' | '*' | '•' | 'x' | 'X' | '#'))
            || (token.len() >= 4
                && token.chars().take(2).all(|c| c.is_ascii_uppercase())
                && token.chars().skip(2).all(|c| c.is_ascii_digit()));
        if numberish {
            digits += token.chars().filter(char::is_ascii_digit).count();
            current.push_str(token);
        } else if !token.is_empty() {
            flush(&mut current, &mut digits);
        }
    }
    flush(&mut current, &mut digits);
    best.map(|(_, s)| s)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn preamble_numbers_are_masked() {
        let recs =
            split("Account Name:,Everyday Checking\nAccount Number:,000123456789\nCurrency:,USD\n", b',', usize::MAX);
        let hint = account_hint(&recs, None);
        assert_eq!(hint.number_masked.as_deref(), Some("••••6789"));
        assert_eq!(hint.kind.as_deref(), Some("checking"));
        assert_eq!(hint.currency.as_deref(), Some("USD"));
        assert_eq!(hint.name.as_deref(), Some("Everyday Checking"));
        let recs = split("IBAN: DE00 0000 0000 0012 3456 78\n", b';', usize::MAX);
        assert_eq!(account_hint(&recs, None).number_masked.as_deref(), Some("••••5678"));
        let recs = split("Card: XXXX-XXXX-XXXX-4821\n", b';', usize::MAX);
        let hint = account_hint(&recs, Some("statement.csv"));
        assert_eq!(hint.number_masked.as_deref(), Some("••••4821"));
        assert_eq!(hint.kind.as_deref(), Some("credit"));
        assert_eq!(hint.name, None, "a card number is not a name");
    }

    #[test]
    fn preamble_names_are_read_and_numbers_are_not_names() {
        let name = |text: &str, delim: u8| account_hint(&split(text, delim, usize::MAX), None).name;
        assert_eq!(name("Account Name:,Everyday Checking\n", b','), Some("Everyday Checking".into()));
        assert_eq!(name("Kontoname: Girokonto Plus\n", b';'), Some("Girokonto Plus".into()));
        assert_eq!(name("Account:,000123456789\n", b','), None);
        assert_eq!(name("Konto;DE00 0000 0000 0012 3456 78\n", b';'), None);
        assert_eq!(name("Account:,Rewards Visa 4111111111111111\n", b','), Some("Rewards Visa ••••1111".into()));
        assert_eq!(name("Statement Period:,10/01/2026 - 10/31/2026\n", b','), None);
    }
}
