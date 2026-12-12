//! Amount parsing: `$1,234.56`, `-1234.56`, `1.234,56`, `1 234,56`, `(12.34)`, `12.34-`,
//! `12.34 CR`, `−12`, `USD 12.00`, `+5`, `1'234.50`.

use crate::DecimalStyle;

/// An explicit credit/debit marker written next to the number (`12.34 CR`, `5.00 DR`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Marker {
    Credit,
    Debit,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Amount {
    /// Signed value as written (minus sign, parentheses or trailing minus), in minor units.
    pub minor: i64,
    /// A `CR`/`DR` marker; it says the direction regardless of the column's sign convention.
    pub marker: Option<Marker>,
    /// The text had an explicit sign: `+`, `-`, `−`, parentheses or a trailing minus.
    pub signed: bool,
    /// A currency named in the cell (`EUR`, `€`, `£`).
    pub currency: Option<&'static str>,
}

impl Amount {
    /// The value with the marker applied: `CR` is money in, `DR` is money out.
    pub fn marked_value(&self) -> Option<i64> {
        match self.marker {
            Some(Marker::Credit) => Some(self.minor.abs()),
            Some(Marker::Debit) => Some(-self.minor.abs()),
            None => None,
        }
    }
}

const MAX_INT_DIGITS: usize = 15;

fn is_space_sep(c: char) -> bool {
    matches!(c, ' ' | '\u{a0}' | '\u{202f}' | '\u{2009}' | '\u{2007}')
}

fn is_minus(c: char) -> bool {
    matches!(c, '-' | '\u{2212}' | '\u{2013}' | '\u{2012}' | '\u{2010}' | '\u{2011}')
}

fn symbol_currency(c: char) -> Option<Option<&'static str>> {
    Some(match c {
        '$' => None,
        '€' => Some("EUR"),
        '£' => Some("GBP"),
        '¥' | '￥' => Some("JPY"),
        '₩' => Some("KRW"),
        '₹' => Some("INR"),
        '₺' => Some("TRY"),
        '₪' => Some("ILS"),
        '฿' => Some("THB"),
        '₫' => Some("VND"),
        '₱' => Some("PHP"),
        '₽' | '₦' | '₴' | '₡' | '₲' | '₵' | '¢' => None,
        _ => return None,
    })
}

/// Letter runs that may sit next to a number without making it "not an amount".
fn word_meaning(word: &str) -> Option<WordKind> {
    if word.is_ascii() {
        let mut buf = [0u8; 16];
        if word.len() <= buf.len() {
            for (d, &b) in buf.iter_mut().zip(word.as_bytes()) {
                *d = b.to_ascii_uppercase();
            }
            let upper = std::str::from_utf8(&buf[..word.len()]).unwrap_or("");
            match upper {
                "CR" | "CREDIT" => return Some(WordKind::Marker(Marker::Credit)),
                "DR" | "DB" | "DEBIT" => return Some(WordKind::Marker(Marker::Debit)),
                "R" | "US" | "A" | "C" | "NZ" | "HK" | "S" | "KR" | "FT" | "FR" | "LEI" | "RP" | "RM" => {
                    return Some(WordKind::Ignore(None));
                }
                "ZL" => return Some(WordKind::Ignore(Some("PLN"))),
                "KC" => return Some(WordKind::Ignore(Some("CZK"))),
                _ => return crate::text::currency_static(upper).map(|c| WordKind::Ignore(Some(c))),
            }
        }
        return None;
    }
    let upper = word.to_uppercase();
    match upper.as_str() {
        "ZŁ" => Some(WordKind::Ignore(Some("PLN"))),
        "KČ" => Some(WordKind::Ignore(Some("CZK"))),
        _ => None,
    }
}

enum WordKind {
    Marker(Marker),
    Ignore(Option<&'static str>),
}

/// The bare number of a cell: digits and separators, plus the sign/marker/currency around it.
struct Pieces {
    core: String,
    negative: bool,
    signed: bool,
    marker: Option<Marker>,
    currency: Option<&'static str>,
}

fn split_pieces(s: &str) -> Option<Pieces> {
    let mut s = s.trim();
    let mut negative = false;
    let mut signed = false;
    if let Some(inner) = s.strip_prefix('(').and_then(|r| r.strip_suffix(')')) {
        negative = true;
        signed = true;
        s = inner.trim();
    }
    let mut core = String::with_capacity(s.len());
    let mut marker = None;
    let mut currency = None;
    let mut word = String::new();
    let mut digits_seen = false;
    let mut after_number = false; // a minus after the digits: `12.34-`
    let mut chars = s.chars().peekable();
    while let Some(c) = chars.next() {
        if c.is_alphabetic() {
            word.push(c);
            if chars.peek().is_some_and(|n| n.is_alphabetic()) {
                continue;
            }
            match word_meaning(&word)? {
                WordKind::Marker(m) => marker = Some(m),
                WordKind::Ignore(cur) => currency = currency.or(cur),
            }
            word.clear();
            if digits_seen {
                after_number = true;
            }
            continue;
        }
        if c.is_ascii_digit() {
            if after_number {
                return None; // `12 CR 34`
            }
            digits_seen = true;
            core.push(c);
        } else if c == '.' || c == ',' || c == '\'' || c == '\u{2019}' {
            if !digits_seen {
                if c == '.' && chars.peek().is_some_and(|n| n.is_ascii_digit()) {
                    core.push('0'); // `.50`
                    core.push('.');
                    continue;
                }
                if c == '.' {
                    continue; // `Fr.` / `kr.` leftovers
                }
                return None;
            }
            if after_number {
                if c == '.' {
                    continue; // `12.00 Cr.`
                }
                return None;
            }
            core.push(c);
        } else if is_space_sep(c) {
            if digits_seen && !after_number && chars.peek().is_some_and(|n| n.is_ascii_digit()) {
                core.push(' ');
            } else if digits_seen {
                after_number = true;
            }
        } else if is_minus(c) {
            if !digits_seen {
                if signed {
                    return None; // `--5`, `+-5`, `(-5)`
                }
                negative = true;
                signed = true;
            } else if chars.clone().all(|n| is_space_sep(n) || n.is_alphabetic()) {
                negative = true;
                signed = true;
                after_number = true;
            } else {
                return None; // `2026-10-05`
            }
        } else if c == '+' {
            if digits_seen || signed {
                return None;
            }
            signed = true;
        } else {
            let cur = symbol_currency(c)?;
            currency = currency.or(cur);
            if digits_seen {
                after_number = true;
            }
        }
    }
    if !digits_seen {
        return None;
    }
    Some(Pieces { core, negative, signed, marker, currency })
}

/// Zero-allocation fast path for simple ASCII amounts (`-1234.56`, `$1,234.56`, `(12.34)`, `1.234,56`).
/// Returns `Some(result)` when the cell is handled directly, or `None` to fall back to the general parser.
fn try_parse_ascii_fast(s: &str, decimal: DecimalStyle, digits: u32) -> Option<Option<Amount>> {
    if !s.is_ascii() {
        return None;
    }
    let mut b = s.as_bytes();
    while let Some(&first) = b.first() {
        if first.is_ascii_whitespace() {
            b = &b[1..];
        } else {
            break;
        }
    }
    while let Some(&last) = b.last() {
        if last.is_ascii_whitespace() {
            b = &b[..b.len() - 1];
        } else {
            break;
        }
    }
    if b.is_empty() {
        return Some(None);
    }
    let mut negative = false;
    let mut signed = false;
    if b.len() >= 2 && b[0] == b'(' && b[b.len() - 1] == b')' {
        negative = true;
        signed = true;
        b = &b[1..b.len() - 1];
        while let Some(&first) = b.first() {
            if first.is_ascii_whitespace() {
                b = &b[1..];
            } else {
                break;
            }
        }
        while let Some(&last) = b.last() {
            if last.is_ascii_whitespace() {
                b = &b[..b.len() - 1];
            } else {
                break;
            }
        }
    }
    // Consume leading `-`, `+`, `$`, spaces.
    let mut i = 0;
    while i < b.len() {
        match b[i] {
            b'-' => {
                if signed {
                    return Some(None);
                }
                negative = true;
                signed = true;
                i += 1;
            }
            b'+' => {
                if signed {
                    return Some(None);
                }
                signed = true;
                i += 1;
            }
            b'$' | b' ' => i += 1,
            _ => break,
        }
    }
    let num = &b[i..];
    if num.is_empty() {
        return Some(None);
    }
    let (dec, group) = match decimal {
        DecimalStyle::Dot => (b'.', b','),
        DecimalStyle::Comma => (b',', b'.'),
    };
    let mut lead_dot = false;
    let scan_start = if num[0] == b'.' && num.get(1).is_some_and(u8::is_ascii_digit) {
        lead_dot = true;
        1
    } else if num[0].is_ascii_digit() {
        0
    } else {
        return None;
    };
    let mut dec_count = usize::from(lead_dot && dec == b'.');
    let mut group_count = usize::from(lead_dot && group == b'.');
    let mut dec_pos = if lead_dot && dec == b'.' { 0 } else { usize::MAX };
    let mut first_group_pos = if lead_dot && group == b'.' { 0 } else { usize::MAX };
    for (idx, &ch) in num.iter().enumerate().skip(scan_start) {
        if ch.is_ascii_digit() {
            continue;
        }
        if ch == dec {
            dec_count += 1;
            if dec_count > 1 {
                return Some(None);
            }
            dec_pos = idx;
        } else if ch == group {
            if dec_count > 0 {
                return Some(None); // grouping separator after decimal separator
            }
            if group_count == 0 {
                first_group_pos = idx;
            }
            group_count += 1;
        } else {
            return None; // letters, trailing `-`, apostrophes, spaces inside number, etc.
        }
    }
    let (int_bytes, frac_bytes): (&[u8], &[u8]) = if dec_count == 1 {
        (&num[..dec_pos], &num[dec_pos + 1..])
    } else if group_count == 0 {
        (num, &[])
    } else {
        // Check if every group after the first separator has exactly 3 digits.
        let mut all_three = true;
        let mut run = 0usize;
        for &ch in &num[first_group_pos + 1..] {
            if ch == group {
                if run != 3 {
                    all_three = false;
                    break;
                }
                run = 0;
            } else {
                run += 1;
            }
        }
        if run != 3 {
            all_three = false;
        }
        if all_three {
            (num, &[])
        } else if group_count == 1 {
            (&num[..first_group_pos], &num[first_group_pos + 1..])
        } else {
            return Some(None);
        }
    };
    // Parse integer digits (skipping group separators and leading zeros).
    let mut sig_digits = 0usize;
    let mut value: i64 = 0;
    for &ch in int_bytes {
        if !ch.is_ascii_digit() {
            continue;
        }
        if sig_digits == 0 && ch == b'0' {
            continue;
        }
        sig_digits += 1;
        if sig_digits > MAX_INT_DIGITS {
            return Some(None);
        }
        value = match value.checked_mul(10).and_then(|v| v.checked_add(i64::from(ch - b'0'))) {
            Some(v) => v,
            None => return Some(None),
        };
    }
    let d = digits as usize;
    for k in 0..d {
        let dig = frac_bytes.get(k).map_or(0, |&c| i64::from(c - b'0'));
        value = match value.checked_mul(10).and_then(|v| v.checked_add(dig)) {
            Some(v) => v,
            None => return Some(None),
        };
    }
    if frac_bytes.get(d).is_some_and(|&c| c >= b'5') {
        value = match value.checked_add(1) {
            Some(v) => v,
            None => return Some(None),
        };
    }
    let minor = if negative { -value } else { value };
    Some(Some(Amount { minor, marker: None, signed, currency: None }))
}

/// Parse an amount cell. `digits` is the currency's minor-unit count (2 for most). Returns `None`
/// for empty cells and for anything that isn't a number.
pub(crate) fn parse_amount(s: &str, decimal: DecimalStyle, digits: u32) -> Option<Amount> {
    if let Some(fast) = try_parse_ascii_fast(s, decimal, digits) {
        return fast;
    }
    let p = split_pieces(s)?;
    let magnitude = parse_core(&p.core, decimal, digits)?;
    let minor = if p.negative { -magnitude } else { magnitude };
    Some(Amount { minor, marker: p.marker, signed: p.signed, currency: p.currency })
}

/// `1,234.56` (dot style) → 123456 with digits = 2.
fn parse_core(core: &str, decimal: DecimalStyle, digits: u32) -> Option<i64> {
    let (dec, group) = match decimal {
        DecimalStyle::Dot => ('.', ','),
        DecimalStyle::Comma => (',', '.'),
    };
    // Space and apostrophe grouping (`1 234,56`, `1'234.50`) needs groups of exactly 3 digits.
    let bytes = core.as_bytes();
    for (i, c) in core.char_indices() {
        if c == ' ' || c == '\'' || c == '\u{2019}' {
            let next = core[i + c.len_utf8()..].bytes().take_while(u8::is_ascii_digit).count();
            if next != 3 || i == 0 || !bytes[i - 1].is_ascii_digit() {
                return None;
            }
        }
    }
    let compact: String = core.chars().filter(|&c| c != ' ' && c != '\'' && c != '\u{2019}').collect();
    let dec_count = compact.matches(dec).count();
    let group_count = compact.matches(group).count();
    let (int_part, frac_part): (String, &str) = if dec_count > 1 {
        return None;
    } else if dec_count == 1 {
        let pos = compact.find(dec)?;
        let (int, frac) = (&compact[..pos], &compact[pos + 1..]);
        if frac.contains(group) {
            return None;
        }
        (int.chars().filter(|&c| c != group).collect(), frac)
    } else if group_count == 0 {
        (compact.clone(), "")
    } else {
        // Only the "other" separator: grouping when every group has 3 digits, otherwise a lone
        // separator with 1–2 (or 4+) digits after it is read as the decimal point.
        let groups: Vec<&str> = compact.split(group).collect();
        let all_three = groups.iter().skip(1).all(|g| g.len() == 3);
        if all_three {
            (groups.concat(), "")
        } else if group_count == 1 {
            (groups[0].to_string(), groups[1])
        } else {
            return None;
        }
    };
    if !frac_part.chars().all(|c| c.is_ascii_digit()) || !int_part.chars().all(|c| c.is_ascii_digit()) {
        return None;
    }
    let int_trimmed = int_part.trim_start_matches('0');
    if int_trimmed.len() > MAX_INT_DIGITS {
        return None;
    }
    let mut value: i64 = 0;
    for b in int_trimmed.bytes() {
        value = value.checked_mul(10)?.checked_add(i64::from(b - b'0'))?;
    }
    let frac = frac_part.as_bytes();
    for i in 0..digits as usize {
        let d = frac.get(i).map_or(0, |b| i64::from(b - b'0'));
        value = value.checked_mul(10)?.checked_add(d)?;
    }
    if frac.get(digits as usize).is_some_and(|&b| b >= b'5') {
        value = value.checked_add(1)?;
    }
    Some(value)
}

/// Tallies of which decimal separator the amount cells of a file use.
#[derive(Default, Debug, Clone, Copy)]
pub(crate) struct DecimalVotes {
    dot_strong: u32,
    comma_strong: u32,
    dot_weak: u32,
    comma_weak: u32,
}

impl DecimalVotes {
    pub fn add(&mut self, cell: &str) {
        let Some(p) = split_pieces(cell) else { return };
        let mut dots = 0usize;
        let mut commas = 0usize;
        let mut last_dot = None;
        let mut last_comma = None;
        let mut idx = 0usize;
        for b in p.core.bytes() {
            if b == b'.' {
                dots += 1;
                last_dot = Some(idx);
                idx += 1;
            } else if b == b',' {
                commas += 1;
                last_comma = Some(idx);
                idx += 1;
            } else if b.is_ascii_digit() {
                idx += 1;
            }
        }
        let len = idx;
        match (last_dot, last_comma) {
            (Some(d), Some(c)) => {
                if d > c {
                    self.dot_strong += 1;
                } else {
                    self.comma_strong += 1;
                }
            }
            (Some(d), None) => {
                let after = len - d - 1;
                if dots > 1 {
                    self.comma_strong += 1;
                } else if after == 3 {
                    self.comma_weak += 1;
                } else {
                    self.dot_strong += 1;
                }
            }
            (None, Some(c)) => {
                let after = len - c - 1;
                if commas > 1 {
                    self.dot_strong += 1;
                } else if after == 3 {
                    self.dot_weak += 1;
                } else {
                    self.comma_strong += 1;
                }
            }
            (None, None) => {}
        }
    }

    /// The winning style, or `fallback` when nothing decides it.
    pub fn decide(&self, fallback: DecimalStyle) -> DecimalStyle {
        if self.dot_strong != self.comma_strong {
            return if self.dot_strong > self.comma_strong { DecimalStyle::Dot } else { DecimalStyle::Comma };
        }
        if self.dot_weak != self.comma_weak {
            return if self.dot_weak > self.comma_weak { DecimalStyle::Dot } else { DecimalStyle::Comma };
        }
        fallback
    }
}

/// Whether a cell looks like a money amount in either decimal style.
pub(crate) fn looks_like_amount(s: &str) -> bool {
    parse_amount(s, DecimalStyle::Dot, 2).is_some() || parse_amount(s, DecimalStyle::Comma, 2).is_some()
}

#[cfg(test)]
mod tests {
    use super::*;
    use DecimalStyle::{Comma, Dot};

    fn v(s: &str, d: DecimalStyle) -> Option<i64> {
        parse_amount(s, d, 2).map(|a| a.marked_value().unwrap_or(a.minor))
    }

    #[test]
    fn dot_style() {
        assert_eq!(v("$1,234.56", Dot), Some(123_456));
        assert_eq!(v("-1234.56", Dot), Some(-123_456));
        assert_eq!(v("(12.34)", Dot), Some(-1234));
        assert_eq!(v("12.34-", Dot), Some(-1234));
        assert_eq!(v("+5", Dot), Some(500));
        assert_eq!(v("0.00", Dot), Some(0));
        assert_eq!(v(".5", Dot), Some(50));
        assert_eq!(v("\u{2212}7.10", Dot), Some(-710));
        assert_eq!(v("USD 12.00", Dot), Some(1200));
        assert_eq!(v("-$45.10", Dot), Some(-4510));
        assert_eq!(v("$-45.10", Dot), Some(-4510));
        assert_eq!(v("1'234.50", Dot), Some(123_450));
        assert_eq!(v("1,234", Dot), Some(123_400));
        assert_eq!(v("1.005", Dot), Some(101));
        assert_eq!(v("£ 12", Dot), Some(1200));
    }

    #[test]
    fn comma_style() {
        assert_eq!(v("1.234,56", Comma), Some(123_456));
        assert_eq!(v("1 234,56", Comma), Some(123_456));
        assert_eq!(v("1\u{202f}234,56", Comma), Some(123_456));
        assert_eq!(v("1\u{a0}234,56 €", Comma), Some(123_456));
        assert_eq!(v("-12,34", Comma), Some(-1234));
        assert_eq!(v("12,34 EUR", Comma), Some(1234));
        assert_eq!(v("12.34", Comma), Some(1234));
        assert_eq!(v("1.234", Comma), Some(123_400));
    }

    #[test]
    fn markers() {
        assert_eq!(v("12.34 CR", Dot), Some(1234));
        assert_eq!(v("12.34 DR", Dot), Some(-1234));
        assert_eq!(v("12.34Cr", Dot), Some(1234));
        assert_eq!(v("-12.34 CR", Dot), Some(1234));
        let a = parse_amount("500.00 CR", Dot, 2).unwrap();
        assert_eq!(a.marker, Some(Marker::Credit));
        assert!(!a.signed);
    }

    #[test]
    fn currencies_and_digits() {
        assert_eq!(parse_amount("1,200", Dot, 0).map(|a| a.minor), Some(1200));
        assert_eq!(parse_amount("12.345", Dot, 3).map(|a| a.minor), Some(12_345));
        assert_eq!(parse_amount("12.3", Dot, 3).map(|a| a.minor), Some(12_300));
        assert_eq!(parse_amount("€5", Dot, 2).and_then(|a| a.currency), Some("EUR"));
        assert_eq!(parse_amount("5 JPY", Dot, 0).and_then(|a| a.currency), Some("JPY"));
    }

    #[test]
    fn rejects_non_amounts() {
        for s in [
            "",
            "abc",
            "2026-10-05",
            "10/05/2026",
            "N/A",
            "12 34 CR 5",
            "1.2.3",
            "--",
            "+-5",
            "#12",
            "05.10.2026",
            "05 10 2026",
        ] {
            assert_eq!(parse_amount(s, Dot, 2), None, "{s}");
            assert_eq!(parse_amount(s, Comma, 2), None, "{s}");
        }
        assert_eq!(v("99999999999999999999", Dot), None);
    }

    #[test]
    fn votes() {
        let mut votes = DecimalVotes::default();
        for s in ["-12,34", "1.234,56", "5,00"] {
            votes.add(s);
        }
        assert_eq!(votes.decide(Dot), Comma);
        let mut votes = DecimalVotes::default();
        for s in ["-12.34", "1,234.56", "1,000"] {
            votes.add(s);
        }
        assert_eq!(votes.decide(Comma), Dot);
        let mut votes = DecimalVotes::default();
        votes.add("1,000");
        assert_eq!(votes.decide(Comma), Dot);
    }
}
