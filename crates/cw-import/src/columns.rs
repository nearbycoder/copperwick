//! What a column's cells look like: dates, amounts, currency codes, indicator words or text.
//! Used to validate header guesses and to find columns in files without a header.

use std::collections::HashSet;

use crate::DecimalStyle;
use crate::amounts::{Marker, parse_amount};
use crate::dates::looks_like_date;
use crate::delimited::Record;
use crate::headers::kind_value;
use crate::text::currency_static;

#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct ColumnStats {
    pub rows: usize,
    pub non_empty: usize,
    pub dates: usize,
    /// Cells that read as money (and not as dates).
    pub amounts: usize,
    pub negatives: usize,
    pub positives: usize,
    pub credit_markers: usize,
    pub debit_markers: usize,
    /// Amount cells with a decimal separator (`12.34`, `5,00`).
    pub with_decimals: usize,
    /// Digit-only cells.
    pub integers: usize,
    pub max_digits: usize,
    pub currencies: usize,
    /// Debit/credit indicator words, and how many of them mean money out.
    pub kinds: usize,
    pub kind_debits: usize,
    pub letters: usize,
    pub distinct: usize,
}

impl ColumnStats {
    fn ratio(&self, n: usize) -> f32 {
        if self.non_empty == 0 {
            0.0
        } else {
            n as f32 / self.non_empty as f32
        }
    }
    pub fn fill(&self) -> f32 {
        if self.rows == 0 {
            0.0
        } else {
            self.non_empty as f32 / self.rows as f32
        }
    }
    pub fn date_ratio(&self) -> f32 {
        self.ratio(self.dates)
    }
    pub fn amount_ratio(&self) -> f32 {
        self.ratio(self.amounts)
    }
    pub fn currency_ratio(&self) -> f32 {
        self.ratio(self.currencies)
    }
    pub fn kind_ratio(&self) -> f32 {
        self.ratio(self.kinds)
    }
    pub fn distinct_ratio(&self) -> f32 {
        self.ratio(self.distinct)
    }
    /// Average letters per non-empty cell: how "texty" the column is.
    pub fn letters_per_cell(&self) -> f32 {
        self.ratio(self.letters)
    }
    pub fn is_dates(&self) -> bool {
        self.non_empty > 0 && self.date_ratio() >= 0.8
    }
    /// Money-like: numbers with decimals, signs or markers, not long digit-only ids.
    pub fn is_money(&self) -> bool {
        self.non_empty > 0
            && self.amount_ratio() >= 0.9
            && self.dates * 2 < self.non_empty
            && !(self.integers == self.non_empty && self.max_digits >= 5 && self.negatives == 0)
    }
    pub fn is_currency(&self) -> bool {
        self.non_empty > 0 && self.currency_ratio() >= 0.9
    }
    pub fn is_kind(&self) -> bool {
        self.non_empty > 0 && self.kind_ratio() >= 0.9
    }
}

/// Statistics for column `col` over `rows`.
pub(crate) fn analyze(rows: &[&Record], col: usize) -> ColumnStats {
    let mut s = ColumnStats {
        rows: rows.len(),
        ..ColumnStats::default()
    };
    let mut seen: HashSet<&str> = HashSet::new();
    for rec in rows {
        let cell = rec.get(col).trim();
        if cell.is_empty() {
            continue;
        }
        s.non_empty += 1;
        seen.insert(cell);
        s.letters += cell.chars().filter(|c| c.is_alphabetic()).count();
        if cell.bytes().all(|b| b.is_ascii_digit()) {
            s.integers += 1;
            s.max_digits = s.max_digits.max(cell.len());
        }
        if currency_static(cell).is_some() {
            s.currencies += 1;
        }
        if let Some(debit) = kind_value(cell) {
            s.kinds += 1;
            if debit {
                s.kind_debits += 1;
            }
        }
        if looks_like_date(cell) {
            s.dates += 1;
            continue;
        }
        let parsed = parse_amount(cell, DecimalStyle::Dot, 2)
            .or_else(|| parse_amount(cell, DecimalStyle::Comma, 2));
        if let Some(a) = parsed {
            s.amounts += 1;
            match a.marker {
                Some(Marker::Credit) => s.credit_markers += 1,
                Some(Marker::Debit) => s.debit_markers += 1,
                None => {}
            }
            if a.minor < 0 {
                s.negatives += 1;
            } else if a.minor > 0 {
                s.positives += 1;
            }
            if has_decimal_part(cell) {
                s.with_decimals += 1;
            }
        }
    }
    s.distinct = seen.len();
    s
}

/// `12.34`, `-5,00`, `1.234,5`: a separator followed by 1–2 digits at the end of the number.
fn has_decimal_part(cell: &str) -> bool {
    let digits_end = cell.rfind(|c: char| c.is_ascii_digit());
    let Some(end) = digits_end else { return false };
    let head = &cell[..=end];
    let tail_digits = head.chars().rev().take_while(char::is_ascii_digit).count();
    let sep_pos = head.len() - tail_digits;
    (1..=2).contains(&tail_digits)
        && sep_pos > 0
        && matches!(head.as_bytes()[sep_pos - 1], b'.' | b',')
}

/// How well column `bal` behaves as a running balance of `amounts` (already signed as the file
/// writes them). Returns `(sign, share)`: `sign` is +1 when balances move with the amounts and −1
/// when against them; `share` is the fraction of consecutive row pairs that agree. Handles both
/// oldest-first and newest-first files.
pub(crate) fn running_balance(
    amounts: &[Option<i64>],
    balances: &[Option<i64>],
) -> Option<(i64, f32)> {
    let n = amounts.len().min(balances.len());
    let mut best: Option<(i64, f32)> = None;
    for sign in [1i64, -1] {
        let (mut asc, mut desc, mut pairs) = (0usize, 0usize, 0usize);
        for i in 1..n {
            let (Some(b0), Some(b1)) = (balances[i - 1], balances[i]) else {
                continue;
            };
            pairs += 1;
            if let Some(a1) = amounts[i]
                && b1.checked_sub(b0) == a1.checked_mul(sign)
            {
                asc += 1;
            }
            if let Some(a0) = amounts[i - 1]
                && b0.checked_sub(b1) == a0.checked_mul(sign)
            {
                desc += 1;
            }
        }
        if pairs < 2 {
            continue;
        }
        let share = asc.max(desc) as f32 / pairs as f32;
        if best.is_none_or(|(_, s)| share > s) {
            best = Some((sign, share));
        }
    }
    best
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::delimited::split;

    #[test]
    fn classifies_columns() {
        let recs = split(
            "05/10/2026,Coffee,-3.50,DR,EUR,100234\n06/10/2026,Salary,1200.00,CR,EUR,100235\n07/10/2026,Rent,(800.00),DR,EUR,100236\n",
            b',',
            usize::MAX,
        );
        let rows: Vec<&Record> = recs.iter().collect();
        assert!(analyze(&rows, 0).is_dates());
        assert!(!analyze(&rows, 1).is_money());
        assert!(analyze(&rows, 1).letters_per_cell() > 3.0);
        let amt = analyze(&rows, 2);
        assert!(amt.is_money());
        assert_eq!((amt.negatives, amt.positives, amt.with_decimals), (2, 1, 3));
        assert!(analyze(&rows, 3).is_kind());
        assert!(analyze(&rows, 4).is_currency());
        let id = analyze(&rows, 5);
        assert!(!id.is_money());
        assert_eq!(id.distinct_ratio(), 1.0);
    }

    #[test]
    fn running_balance_both_orders() {
        let amounts = [Some(-350), Some(120_000), Some(-80_000)];
        let asc = [Some(10_000), Some(130_000), Some(50_000)];
        assert_eq!(
            running_balance(&amounts, &[Some(10_350 - 350), asc[1], asc[2]]).map(|r| r.0),
            Some(1)
        );
        // Newest first: balance[i-1] = balance[i] + amount[i-1].
        let amounts_desc = [Some(-80_000), Some(120_000), Some(-350)];
        let desc = [Some(50_000), Some(130_000), Some(10_000)];
        let (sign, share) = running_balance(&amounts_desc, &desc).unwrap();
        assert_eq!((sign, share), (1, 1.0));
        let flipped: Vec<Option<i64>> = amounts_desc.iter().map(|a| a.map(|v| -v)).collect();
        assert_eq!(running_balance(&flipped, &desc).map(|r| r.0), Some(-1));
    }
}
