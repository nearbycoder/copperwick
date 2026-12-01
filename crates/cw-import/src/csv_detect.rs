//! Layout detection for delimited files: delimiter, preamble and header row, column roles (from
//! header names in seven languages, checked against the cells, or from the cells alone), date
//! format, decimal style, sign convention and footer lines.

use std::collections::HashMap;

use crate::amounts::{DecimalVotes, looks_like_amount, parse_amount};
use crate::columns::{ColumnStats, analyze, running_balance};
use crate::csv_parse::{RowOutcome, account_hint, convert_row};
use crate::dates::{infer_format, looks_like_date};
use crate::delimited::{Record, split};
use crate::headers::{DEBIT_VALUES, HeaderMatch, Role, header_role};
use crate::sign::{SignRow, Strength, guess};
use crate::text::{collapse_ws, fold_key};
use crate::{
    AccountHint, ColumnMapping, CsvLayout, DateFormat, DecimalStyle, ImportError, SignConvention,
};

const DELIMITERS: [u8; 4] = *b",;\t|";
const HEADER_SEARCH_ROWS: usize = 50;
const SAMPLE_ROWS: usize = 500;
const PREVIEW_ROWS: usize = 20;
const MAX_MONEY_CANDIDATES: usize = 8;
/// Columns beyond this are ignored (bank exports have a few dozen at most).
const MAX_COLUMNS: usize = 1_000;

pub(crate) struct Detected {
    pub layout: CsvLayout,
    pub confidence: f32,
    pub preview: Vec<Vec<String>>,
    pub notes: Vec<String>,
    pub account: AccountHint,
}

/// A row with a date-like cell and a separate money-like cell.
pub(crate) fn looks_like_data(rec: &Record) -> bool {
    if rec.effective_len() < 2 {
        return false;
    }
    let mut date_at = None;
    for (i, f) in rec.fields.iter().enumerate() {
        if looks_like_date(f) {
            date_at = Some(i);
            break;
        }
    }
    let Some(d) = date_at else { return false };
    rec.fields
        .iter()
        .enumerate()
        .any(|(i, f)| i != d && !looks_like_date(f) && looks_like_amount(f))
}

/// Recognised header names in a row, or 0 when the row holds dates or numbers (data, not names).
fn header_matches(rec: &Record) -> usize {
    let mut matches = 0;
    for f in &rec.fields {
        let f = f.trim();
        if f.is_empty() {
            continue;
        }
        if looks_like_date(f) || (f.chars().any(|c| c.is_ascii_digit()) && looks_like_amount(f)) {
            return 0;
        }
        if header_role(f).is_some() {
            matches += 1;
        }
    }
    matches
}

fn sample_prefix(text: &str, max: usize) -> &str {
    let mut end = text.len().min(max);
    while !text.is_char_boundary(end) {
        end -= 1;
    }
    &text[..end]
}

/// Pick the delimiter whose rows split most consistently, preferring one that splits a header.
fn choose_delimiter(text: &str) -> Option<u8> {
    let sample = sample_prefix(text, 128 * 1024);
    let mut best: Option<(f32, u8)> = None;
    for d in DELIMITERS {
        let recs = split(sample, d, 300);
        let counts: Vec<usize> = recs
            .iter()
            .filter(|r| !r.is_blank())
            .map(|r| r.fields.len())
            .collect();
        let mut freq: HashMap<usize, usize> = HashMap::new();
        for &c in &counts {
            if c >= 2 {
                *freq.entry(c).or_default() += 1;
            }
        }
        let Some((&mode, _)) = freq.iter().max_by_key(|&(&count, &n)| (n, count)) else {
            continue;
        };
        let fit = counts.iter().filter(|&&c| c == mode).count() as f32
            + 0.5
                * counts
                    .iter()
                    .filter(|&&c| c.abs_diff(mode) == 1 && c >= 2)
                    .count() as f32;
        let header_bonus = recs
            .iter()
            .take(HEADER_SEARCH_ROWS)
            .map(header_matches)
            .max()
            .unwrap_or(0);
        let score = fit * (1.0 + 0.1 * mode.min(10) as f32) + 3.0 * header_bonus.min(6) as f32;
        if best.is_none_or(|(s, _)| score > s) {
            best = Some((score, d));
        }
    }
    best.map(|(_, d)| d)
}

/// The header row: the first row with recognised column names that is followed by data.
fn find_header(records: &[Record]) -> Option<usize> {
    let limit = records.len().min(HEADER_SEARCH_ROWS);
    let followed_by_data = |i: usize| {
        records[i + 1..]
            .iter()
            .filter(|r| !r.is_blank())
            .take(3)
            .any(looks_like_data)
    };
    for min_matches in [2, 1] {
        for (i, rec) in records.iter().enumerate().take(limit) {
            if rec.effective_len() >= 2 && header_matches(rec) >= min_matches && followed_by_data(i)
            {
                return Some(i);
            }
        }
    }
    // A row of unrecognised names right above the first data row, with the same width.
    let first = records.iter().position(looks_like_data)?;
    let prev = records[..first].iter().rposition(|r| !r.is_blank())?;
    let p = &records[prev];
    let all_text = p.fields.iter().all(|f| {
        let f = f.trim();
        !f.is_empty()
            && f.chars().any(char::is_alphabetic)
            && !looks_like_date(f)
            && !looks_like_amount(f)
    });
    (all_text && p.fields.len() >= 2 && p.fields.len() == records[first].fields.len())
        .then_some(prev)
}

struct Roles {
    mapping: ColumnMapping,
    /// Roles found from cell contents instead of header names (for notes and confidence).
    by_content: Vec<&'static str>,
}

fn assign_roles(
    matches: &[Option<HeaderMatch>],
    stats: &[ColumnStats],
    sample: &[&Record],
) -> Roles {
    let ncols = stats.len();
    let mut roles: Vec<Option<Role>> = matches.iter().map(|m| m.map(|m| m.role)).collect();
    // Check header guesses against the cells.
    for c in 0..ncols {
        let s = &stats[c];
        if s.non_empty == 0 {
            continue;
        }
        roles[c] = match roles[c] {
            Some(r) if r.is_date() && !s.is_dates() && s.is_currency() => Some(Role::Currency),
            Some(r) if r.is_date() && s.date_ratio() < 0.6 => None,
            Some(Role::Kind) if !s.is_kind() => Some(Role::TypeText),
            Some(Role::Reference) if s.distinct_ratio() < 0.9 => Some(Role::TypeText),
            Some(Role::Amount | Role::Debit | Role::Credit | Role::Balance)
                if s.amount_ratio() < 0.8 =>
            {
                None
            }
            Some(Role::Currency) if !s.is_currency() => None,
            other => other,
        };
    }
    let first = |r: Role, roles: &[Option<Role>]| (0..ncols).find(|&c| roles[c] == Some(r));
    let first_of = |rs: &[Role], roles: &[Option<Role>], not: Option<usize>| {
        rs.iter()
            .find_map(|&r| (0..ncols).find(|&c| roles[c] == Some(r) && Some(c) != not))
    };
    let mut m = ColumnMapping::default();
    m.date = first_of(
        &[Role::PostDate, Role::Date, Role::TxnDate, Role::ValueDate],
        &roles,
        None,
    );
    m.alt_date = first_of(
        &[Role::TxnDate, Role::Date, Role::PostDate, Role::ValueDate],
        &roles,
        m.date,
    );
    m.payee = first_of(
        &[Role::Payee, Role::Description, Role::Memo, Role::TypeText],
        &roles,
        None,
    );
    m.memo = first_of(
        &[Role::Memo, Role::Description, Role::TypeText],
        &roles,
        m.payee,
    );
    m.amount = first(Role::Amount, &roles);
    m.debit = first(Role::Debit, &roles);
    m.credit = first(Role::Credit, &roles);
    m.kind = first(Role::Kind, &roles);
    m.category = first(Role::Category, &roles);
    m.check_number = first(Role::CheckNumber, &roles);
    m.balance = first(Role::Balance, &roles);
    m.currency = first(Role::Currency, &roles);
    m.reference = first(Role::Reference, &roles);

    // Fill what the header didn't say from columns no header name claimed.
    let mut by_content = Vec::new();
    let free = |c: usize, m: &ColumnMapping| roles[c].is_none() && !mapped(m).contains(&c);
    if m.date.is_none() {
        let dates: Vec<usize> = (0..ncols)
            .filter(|&c| free(c, &m) && stats[c].is_dates() && stats[c].fill() >= 0.5)
            .collect();
        m.date = dates.first().copied();
        if m.alt_date.is_none() {
            m.alt_date = dates.get(1).copied();
        }
        if m.date.is_some() {
            by_content.push("date");
        }
    }
    if m.amount.is_none() && m.debit.is_none() && m.credit.is_none() {
        // Real exports have a handful of money columns; looking at the first few keeps the
        // pairwise checks below cheap on pathological files.
        let money: Vec<usize> = (0..ncols)
            .filter(|&c| free(c, &m) && stats[c].is_money() && stats[c].fill() >= 0.3)
            .take(MAX_MONEY_CANDIDATES)
            .collect();
        if let Some((d, c)) = debit_credit_pair(&money, sample) {
            m.debit = Some(d);
            m.credit = Some(c);
            by_content.push("debit and credit");
        } else if !money.is_empty() {
            let (amount, balance) = amount_and_balance(&money, stats, sample);
            m.amount = Some(amount);
            if m.balance.is_none() {
                m.balance = balance;
            }
            by_content.push("amount");
        }
    }
    if m.payee.is_none() {
        let mut texts: Vec<usize> = (0..ncols)
            .filter(|&c| {
                free(c, &m)
                    && stats[c].letters_per_cell() >= 2.0
                    && !stats[c].is_money()
                    && !stats[c].is_dates()
            })
            .filter(|&c| !stats[c].is_currency() && !stats[c].is_kind())
            .collect();
        texts.sort_by(|&a, &b| {
            stats[b]
                .letters_per_cell()
                .total_cmp(&stats[a].letters_per_cell())
                .then(a.cmp(&b))
        });
        m.payee = texts.first().copied();
        if m.memo.is_none() {
            m.memo = texts.get(1).copied();
        }
        if m.payee.is_some() {
            by_content.push("description");
        }
    }
    if m.currency.is_none() {
        m.currency = (0..ncols).find(|&c| free(c, &m) && stats[c].is_currency());
    }
    if m.kind.is_none() && m.amount.is_some() {
        m.kind =
            (0..ncols).find(|&c| free(c, &m) && stats[c].is_kind() && stats[c].kind_debits > 0);
    }
    Roles {
        mapping: m,
        by_content,
    }
}

fn mapped(m: &ColumnMapping) -> Vec<usize> {
    [
        m.date,
        m.alt_date,
        m.payee,
        m.memo,
        m.amount,
        m.debit,
        m.credit,
        m.kind,
        m.category,
        m.check_number,
        m.balance,
        m.currency,
        m.reference,
    ]
    .into_iter()
    .flatten()
    .collect()
}

/// Two money columns where each row fills exactly one: money out first, money in second.
fn debit_credit_pair(money: &[usize], sample: &[&Record]) -> Option<(usize, usize)> {
    for (i, &a) in money.iter().enumerate() {
        for &b in &money[i + 1..] {
            let exclusive = sample
                .iter()
                .filter(|r| {
                    let (x, y) = (r.get(a).trim(), r.get(b).trim());
                    let zero = |s: &str| {
                        s.is_empty()
                            || parse_amount(s, DecimalStyle::Dot, 2).is_some_and(|v| v.minor == 0)
                    };
                    zero(x) != zero(y)
                })
                .count();
            if !sample.is_empty() && exclusive * 10 >= sample.len() * 9 {
                return Some((a, b));
            }
        }
    }
    None
}

fn column_values(sample: &[&Record], col: usize) -> Vec<Option<i64>> {
    let mut votes = DecimalVotes::default();
    for r in sample {
        votes.add(r.get(col));
    }
    let style = votes.decide(DecimalStyle::Dot);
    sample
        .iter()
        .map(|r| parse_amount(r.get(col), style, 2).map(|a| a.marked_value().unwrap_or(a.minor)))
        .collect()
}

/// Among several money columns, the amount and (when one tracks it) the running balance.
fn amount_and_balance(
    money: &[usize],
    stats: &[ColumnStats],
    sample: &[&Record],
) -> (usize, Option<usize>) {
    let values: Vec<Vec<Option<i64>>> = money.iter().map(|&c| column_values(sample, c)).collect();
    let mut best: Option<(f32, usize, usize)> = None;
    for (i, &a) in money.iter().enumerate() {
        for (j, &b) in money.iter().enumerate() {
            if a == b {
                continue;
            }
            if let Some((_, share)) = running_balance(&values[i], &values[j])
                && share >= 0.6
                && best.is_none_or(|(s, _, _)| share > s)
            {
                best = Some((share, a, b));
            }
        }
    }
    if let Some((_, a, b)) = best {
        return (a, Some(b));
    }
    let signed = money
        .iter()
        .copied()
        .find(|&c| stats[c].negatives > 0 && stats[c].positives > 0);
    (signed.unwrap_or(money[0]), None)
}

const DAY_FIRST_CURRENCIES: &[&str] = &[
    "EUR", "GBP", "AUD", "NZD", "INR", "BRL", "CHF", "ZAR", "SEK", "NOK", "DKK", "PLN", "CZK",
    "HUF", "RON", "TRY", "ARS", "COP", "CLP", "PEN", "MXN",
];

pub(crate) fn detect(text: &str, file_name: Option<&str>) -> Result<Detected, ImportError> {
    let delimiter = choose_delimiter(text).ok_or(ImportError::UnknownFormat)?;
    let records = split(text, delimiter, usize::MAX);
    let header_idx = find_header(&records);
    let data_start = match header_idx {
        Some(h) => h + 1,
        None => records
            .iter()
            .position(looks_like_data)
            .ok_or(ImportError::UnknownFormat)?,
    };
    let skip_rows = header_idx.unwrap_or(data_start);
    let sample: Vec<&Record> = records[data_start..]
        .iter()
        .filter(|r| !r.is_blank() && looks_like_data(r))
        .take(SAMPLE_ROWS)
        .collect();
    let header = header_idx.map(|h| &records[h]);
    let width = sample.iter().map(|r| r.fields.len()).max().unwrap_or(0);
    let ncols = header
        .map_or(0, |h| h.effective_len())
        .max(width)
        .min(MAX_COLUMNS);
    let headers: Vec<String> = (0..ncols)
        .map(|i| {
            let name = header.map(|h| collapse_ws(h.get(i))).unwrap_or_default();
            if name.is_empty() {
                format!("Column {}", i + 1)
            } else {
                name
            }
        })
        .collect();
    let stats: Vec<ColumnStats> = (0..ncols).map(|c| analyze(&sample, c)).collect();
    let matches: Vec<Option<HeaderMatch>> = (0..ncols)
        .map(|c| header.and_then(|h| header_role(h.get(c))))
        .collect();
    let Roles {
        mut mapping,
        by_content,
    } = assign_roles(&matches, &stats, &sample);

    // Decimal style and currency.
    let money_cols: Vec<usize> = [
        mapping.amount,
        mapping.debit,
        mapping.credit,
        mapping.balance,
    ]
    .into_iter()
    .flatten()
    .collect();
    let mut votes = DecimalVotes::default();
    let mut symbol_counts: HashMap<&'static str, usize> = HashMap::new();
    for r in &sample {
        for &c in &money_cols {
            votes.add(r.get(c));
            if let Some(cur) = parse_amount(r.get(c), DecimalStyle::Dot, 2)
                .or_else(|| parse_amount(r.get(c), DecimalStyle::Comma, 2))
                .and_then(|a| a.currency)
            {
                *symbol_counts.entry(cur).or_default() += 1;
            }
        }
    }
    let decimal = votes.decide(if delimiter == b';' {
        DecimalStyle::Comma
    } else {
        DecimalStyle::Dot
    });
    let preamble_hint = account_hint(&records[..skip_rows], file_name);
    let header_currency = (0..ncols)
        .filter(|&c| money_cols.contains(&c))
        .find_map(|c| matches[c].and_then(|m| m.currency));
    let symbol_currency = symbol_counts
        .into_iter()
        .max_by_key(|&(c, n)| (n, c))
        .map(|(c, _)| c);
    let currency: Option<String> = header_currency
        .map(str::to_string)
        .or_else(|| preamble_hint.currency.clone())
        .or_else(|| symbol_currency.map(str::to_string));

    // Date format.
    let prefer_day_first = delimiter == b';'
        || decimal == DecimalStyle::Comma
        || currency
            .as_deref()
            .is_some_and(|c| DAY_FIRST_CURRENCIES.contains(&c));
    let date_cells: Vec<&str> = [mapping.date, mapping.alt_date]
        .into_iter()
        .flatten()
        .flat_map(|c| sample.iter().map(move |r| r.get(c)))
        .collect();
    let inference = infer_format(date_cells.iter().copied(), prefer_day_first);
    let date_format = inference
        .as_ref()
        .map_or(DateFormat::YearMonthDay, |i| i.format.clone());

    // Sign convention.
    let card_hint = preamble_hint.kind.as_deref() == Some("credit")
        || headers.iter().any(|h| {
            let f = fold_key(h);
            f.contains("card")
                || f.contains("karte")
                || f.contains("carte")
                || f.contains("tarjeta")
        });
    let mut sign_note = None;
    let mut sign_strength = Strength::Strong;
    let sign = if mapping.debit.is_some() || mapping.credit.is_some() {
        if mapping.debit.is_none() || mapping.credit.is_none() {
            mapping.amount = None;
        }
        SignConvention::DebitCreditColumns
    } else if let (Some(kind), Some(amount)) = (mapping.kind, mapping.amount) {
        let s = &stats[amount];
        if s.negatives == 0
            && s.credit_markers + s.debit_markers == 0
            && stats[kind].kind_debits > 0
        {
            SignConvention::TypeColumn {
                debit_values: DEBIT_VALUES.iter().map(|v| v.to_string()).collect(),
            }
        } else {
            mapping.kind = None;
            single_column_sign(
                &mapping,
                &sample,
                decimal,
                card_hint,
                &mut sign_note,
                &mut sign_strength,
            )
        }
    } else {
        single_column_sign(
            &mapping,
            &sample,
            decimal,
            card_hint,
            &mut sign_note,
            &mut sign_strength,
        )
    };

    let mut layout = CsvLayout {
        delimiter,
        skip_rows,
        has_header: header_idx.is_some(),
        headers,
        mapping,
        date_format,
        decimal,
        sign,
        skip_footer_rows: 0,
        currency,
    };

    // Footer: non-transaction lines after the last transaction.
    if layout.mapping.date.is_some() {
        let mut footer = 0;
        let mut found_txn = false;
        for r in records[data_start..]
            .iter()
            .rev()
            .filter(|r| !r.is_blank())
            .take(51)
        {
            if let RowOutcome::Txn(_) = convert_row(r, &layout, layout.currency.as_deref()) {
                found_txn = true;
                break;
            }
            footer += 1;
        }
        if found_txn {
            layout.skip_footer_rows = footer;
        }
    }

    let notes = build_notes(
        &layout,
        &by_content,
        inference.as_ref().and_then(|i| i.note.clone()),
        sign_note,
    );
    let mut confidence: f32 = 1.0;
    if !layout.has_header {
        confidence -= 0.25;
    }
    confidence -= 0.1 * by_content.len() as f32;
    if layout.mapping.payee.is_none() {
        confidence -= 0.15;
    }
    if inference.as_ref().is_some_and(|i| !i.confident) {
        confidence = confidence.min(0.6);
    }
    match sign_strength {
        Strength::Weak => confidence = confidence.min(0.7),
        Strength::Medium => confidence -= 0.05,
        Strength::Strong => {}
    }
    if crate::csv_parse::check_mapping(&layout).is_err() || sample.is_empty() {
        confidence = confidence.min(0.3);
    }
    let (start, end) = crate::csv_parse::data_range(&records, &layout);
    let preview = records[start..end]
        .iter()
        .filter(|r| !r.is_blank())
        .take(PREVIEW_ROWS)
        .map(|r| r.fields.iter().take(MAX_COLUMNS).cloned().collect())
        .collect();
    let mut account = preamble_hint;
    account.currency = account.currency.or_else(|| layout.currency.clone());
    Ok(Detected {
        layout,
        confidence: confidence.clamp(0.05, 1.0),
        preview,
        notes,
        account,
    })
}

fn single_column_sign(
    mapping: &ColumnMapping,
    sample: &[&Record],
    decimal: DecimalStyle,
    card_hint: bool,
    note: &mut Option<String>,
    strength: &mut Strength,
) -> SignConvention {
    let Some(amount_col) = mapping.amount else {
        return SignConvention::Standard;
    };
    let rows: Vec<SignRow> = sample
        .iter()
        .map(|r| SignRow {
            amount: parse_amount(r.get(amount_col), decimal, 2),
            text: fold_key(&format!(
                "{} {}",
                mapping.payee.map_or("", |c| r.get(c)),
                mapping.memo.map_or("", |c| r.get(c))
            )),
            balance: mapping
                .balance
                .and_then(|c| parse_amount(r.get(c), decimal, 2))
                .map(|a| a.marked_value().unwrap_or(a.minor)),
        })
        .collect();
    let g = guess(&rows, card_hint);
    *note = g.note;
    *strength = g.strength;
    g.sign
}

fn build_notes(
    layout: &CsvLayout,
    by_content: &[&str],
    date_note: Option<String>,
    sign_note: Option<String>,
) -> Vec<String> {
    let mut notes = Vec::new();
    let delim = match layout.delimiter {
        b';' => "semicolons",
        b'\t' => "tabs",
        b'|' => "vertical bars",
        _ => "commas",
    };
    notes.push(format!("Columns are separated by {delim}."));
    if layout.skip_rows > 0 {
        let n = layout.skip_rows;
        notes.push(format!(
            "Skipped {n} line{} before the {}.",
            if n == 1 { "" } else { "s" },
            if layout.has_header {
                "column headings"
            } else {
                "first transaction"
            }
        ));
    }
    if !layout.has_header {
        notes
            .push("There is no header row, so columns were identified from their contents.".into());
    } else if !by_content.is_empty() {
        notes.push(format!(
            "The {} column was identified from its contents.",
            by_content.join(" and ")
        ));
    }
    if layout.skip_footer_rows > 0 {
        let n = layout.skip_footer_rows;
        notes.push(format!(
            "Ignored {n} summary line{} at the end of the file.",
            if n == 1 { "" } else { "s" }
        ));
    }
    match layout.date_format {
        DateFormat::DayMonthYear => notes.push("Dates look like day/month/year.".into()),
        DateFormat::MonthDayYear => notes.push("Dates look like month/day/year.".into()),
        DateFormat::YearMonthDay => notes.push("Dates look like year-month-day.".into()),
        DateFormat::Named => notes.push("Dates use month names.".into()),
    }
    notes.extend(date_note);
    if layout.decimal == DecimalStyle::Comma {
        notes.push("Amounts use a decimal comma (1.234,56).".into());
    }
    let name = |c: Option<usize>| {
        c.and_then(|c| layout.headers.get(c))
            .map_or("?", String::as_str)
            .to_string()
    };
    match &layout.sign {
        SignConvention::DebitCreditColumns => notes.push(format!(
            "Money out and money in are in separate columns ({} and {}).",
            name(layout.mapping.debit),
            name(layout.mapping.credit)
        )),
        SignConvention::TypeColumn { .. } => {
            notes.push(format!(
                "The {} column says whether money went out or came in.",
                name(layout.mapping.kind)
            ));
        }
        _ => {}
    }
    notes.extend(sign_note);
    if let Some(c) = &layout.currency {
        notes.push(format!("Amounts are in {c}."));
    }
    notes
}

#[cfg(test)]
mod tests {
    use super::*;

    fn layout(text: &str) -> CsvLayout {
        detect(text, None).expect("detects").layout
    }

    #[test]
    fn sniffs_delimiters() {
        // Decimal commas would also split on ',' consistently; the header decides for ';'.
        assert_eq!(
            choose_delimiter(
                "Datum;Text;Betrag\n05.10.2026;REWE;-12,34\n06.10.2026;Bäcker;-3,20\n"
            ),
            Some(b';')
        );
        assert_eq!(
            choose_delimiter("Date\tDescription\tAmount\n10/05/2026\tCoffee, large\t-4.50\n"),
            Some(b'\t')
        );
        assert_eq!(
            choose_delimiter("Date|Description|Amount\n10/05/2026|A, B; C|-4.50\n"),
            Some(b'|')
        );
        assert_eq!(
            choose_delimiter("Date,Description,Amount\n10/05/2026,\"A; B\",-4.50\n"),
            Some(b',')
        );
        assert_eq!(choose_delimiter("just some words\nand more words\n"), None);
    }

    #[test]
    fn finds_header_after_preamble_and_footer() {
        let l = layout(
            "Account:,Checking\nPeriod:,October\n\nDate,Description,Amount\n10/05/2026,A,-1.00\n10/13/2026,B,2.00\nTotal,,1.00\n",
        );
        assert_eq!(
            (l.skip_rows, l.has_header, l.skip_footer_rows),
            (3, true, 1)
        );
        assert_eq!(l.mapping.date, Some(0));
        assert_eq!(l.mapping.amount, Some(2));
    }

    #[test]
    fn header_less_files_and_unknown_header_names() {
        let l = layout("10/05/2026,-4.50,Coffee shop\n10/13/2026,1200.00,Salary payment\n");
        assert!(!l.has_header);
        assert_eq!(
            (l.mapping.date, l.mapping.amount, l.mapping.payee),
            (Some(0), Some(1), Some(2))
        );
        assert_eq!(l.headers, vec!["Column 1", "Column 2", "Column 3"]);
        // Names nobody recognises still count as the header when they sit right above the data.
        let l =
            layout("Wann,Was,Wieviel\n10/05/2026,Coffee shop,-4.50\n10/13/2026,Salary,1200.00\n");
        assert!(l.has_header);
        assert_eq!(l.headers[1], "Was");
        assert_eq!(
            (l.mapping.date, l.mapping.payee, l.mapping.amount),
            (Some(0), Some(1), Some(2))
        );
    }

    #[test]
    fn header_guesses_are_checked_against_cells() {
        // Italian "Valuta" holding currency codes is a currency column, not a value date.
        let l = layout(
            "Data;Descrizione;Importo;Valuta\n05/10/2026;Bar;-1,50;EUR\n13/10/2026;Stipendio;1.500,00;EUR\n",
        );
        assert_eq!((l.mapping.currency, l.mapping.alt_date), (Some(3), None));
        // A "Type" column of transaction codes is not a debit/credit indicator.
        let l = layout(
            "Date,Type,Description,Amount\n05/10/2026,DEB,Shop,-1.50\n13/10/2026,BGC,Salary,1500.00\n",
        );
        assert_eq!(l.mapping.kind, None);
        assert_eq!(l.sign, SignConvention::Standard);
        assert_eq!(l.mapping.memo, Some(1));
        // A "Reference" column with repeats is text, not a unique id.
        let l = layout(
            "Date,Reference,Amount\n10/05/2026,RENT,-1.00\n10/13/2026,RENT,-1.00\n10/20/2026,PAY,5.00\n",
        );
        assert_eq!(l.mapping.reference, None);
    }

    #[test]
    fn debit_credit_pairs_and_running_balances_without_header() {
        let l = layout(
            "05/10/2026,Shop,12.00,,88.00\n06/10/2026,Salary,,500.00,588.00\n13/10/2026,Rent,300.00,,288.00\n",
        );
        assert_eq!(l.sign, SignConvention::DebitCreditColumns);
        assert_eq!((l.mapping.debit, l.mapping.credit), (Some(2), Some(3)));
        let l = layout(
            "13/10/2026,Shop,-12.00,88.00\n14/10/2026,Salary,500.00,588.00\n15/10/2026,Rent,-300.00,288.00\n",
        );
        assert_eq!((l.mapping.amount, l.mapping.balance), (Some(2), Some(3)));
    }
}
