//! Amounts in minor units, ISO 4217 currencies and their formatting.

use serde::{Deserialize, Serialize};

/// A currency the app knows how to format.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Currency {
    pub code: &'static str,
    pub name: &'static str,
    /// Digits after the decimal point.
    pub minor_digits: u32,
    /// Symbol written before the number (`$`, `€`, `£`), or the code followed by a space.
    pub symbol: &'static str,
}

/// The currencies offered in pickers. Unknown codes still work (2 digits, code as symbol).
pub const CURRENCIES: &[Currency] = &[
    Currency { code: "USD", name: "US dollar", minor_digits: 2, symbol: "$" },
    Currency { code: "EUR", name: "Euro", minor_digits: 2, symbol: "€" },
    Currency { code: "GBP", name: "British pound", minor_digits: 2, symbol: "£" },
    Currency { code: "CAD", name: "Canadian dollar", minor_digits: 2, symbol: "CA$" },
    Currency { code: "AUD", name: "Australian dollar", minor_digits: 2, symbol: "A$" },
    Currency { code: "NZD", name: "New Zealand dollar", minor_digits: 2, symbol: "NZ$" },
    Currency { code: "JPY", name: "Japanese yen", minor_digits: 0, symbol: "¥" },
    Currency { code: "CHF", name: "Swiss franc", minor_digits: 2, symbol: "CHF " },
    Currency { code: "SEK", name: "Swedish krona", minor_digits: 2, symbol: "SEK " },
    Currency { code: "NOK", name: "Norwegian krone", minor_digits: 2, symbol: "NOK " },
    Currency { code: "DKK", name: "Danish krone", minor_digits: 2, symbol: "DKK " },
    Currency { code: "PLN", name: "Polish złoty", minor_digits: 2, symbol: "PLN " },
    Currency { code: "CZK", name: "Czech koruna", minor_digits: 2, symbol: "CZK " },
    Currency { code: "MXN", name: "Mexican peso", minor_digits: 2, symbol: "MX$" },
    Currency { code: "BRL", name: "Brazilian real", minor_digits: 2, symbol: "R$" },
    Currency { code: "INR", name: "Indian rupee", minor_digits: 2, symbol: "₹" },
    Currency { code: "SGD", name: "Singapore dollar", minor_digits: 2, symbol: "S$" },
    Currency { code: "HKD", name: "Hong Kong dollar", minor_digits: 2, symbol: "HK$" },
    Currency { code: "KRW", name: "South Korean won", minor_digits: 0, symbol: "₩" },
    Currency { code: "ZAR", name: "South African rand", minor_digits: 2, symbol: "R " },
    Currency { code: "CNY", name: "Chinese yuan", minor_digits: 2, symbol: "CN¥" },
    Currency { code: "KWD", name: "Kuwaiti dinar", minor_digits: 3, symbol: "KWD " },
    Currency { code: "BHD", name: "Bahraini dinar", minor_digits: 3, symbol: "BHD " },
];

pub fn currency(code: &str) -> Currency {
    let upper = code.trim().to_ascii_uppercase();
    CURRENCIES.iter().copied().find(|c| c.code == upper).unwrap_or(Currency {
        code: "XXX",
        name: "Unknown currency",
        minor_digits: 2,
        symbol: "",
    })
}

pub fn minor_digits(code: &str) -> u32 {
    let c = currency(code);
    if c.code == "XXX" { 2 } else { c.minor_digits }
}

/// A signed amount in minor units of `currency`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Money {
    pub minor: i64,
    pub currency: String,
}

impl Money {
    pub fn new(minor: i64, currency: impl Into<String>) -> Self {
        Money { minor, currency: currency.into() }
    }
    pub fn format(&self) -> String {
        format_minor(self.minor, &self.currency)
    }
}

/// `-$1,234.56`, `€12.00`, `¥1,200`, `CHF 3.50`, `XYZ 1.00` for unknown codes.
pub fn format_minor(minor: i64, code: &str) -> String {
    let c = currency(code);
    let digits = if c.code == "XXX" { 2 } else { c.minor_digits };
    let symbol = if c.code == "XXX" { format!("{} ", code.trim().to_ascii_uppercase()) } else { c.symbol.to_string() };
    let neg = minor < 0;
    let abs = minor.unsigned_abs();
    let scale = 10u64.pow(digits);
    let whole = abs / scale;
    let frac = abs % scale;
    let mut s = String::new();
    if neg {
        s.push('-');
    }
    s.push_str(&symbol);
    s.push_str(&group_thousands(whole));
    if digits > 0 {
        s.push('.');
        s.push_str(&format!("{:0width$}", frac, width = digits as usize));
    }
    s
}

/// Like [`format_minor`] but without the fraction when it is zero and abbreviated above a
/// million (`$1.2M`), for chart axes and tiles.
pub fn format_compact(minor: i64, code: &str) -> String {
    let c = currency(code);
    let digits = if c.code == "XXX" { 2 } else { c.minor_digits };
    let scale = 10i64.pow(digits) as f64;
    let value = minor as f64 / scale;
    let symbol = if c.code == "XXX" { format!("{} ", code) } else { c.symbol.to_string() };
    let sign = if value < 0.0 { "-" } else { "" };
    let a = value.abs();
    if a >= 1_000_000.0 {
        format!("{sign}{symbol}{:.1}M", a / 1_000_000.0)
    } else if a >= 10_000.0 {
        format!("{sign}{symbol}{:.0}k", a / 1_000.0)
    } else if a >= 1_000.0 {
        format!("{sign}{symbol}{:.1}k", a / 1_000.0)
    } else {
        format!("{sign}{symbol}{}", group_thousands(a.round() as u64))
    }
}

/// Whole units without symbol or fraction, grouped: `1,234`.
pub fn group_thousands(n: u64) -> String {
    let s = n.to_string();
    let mut out = String::with_capacity(s.len() + s.len() / 3);
    for (i, ch) in s.chars().enumerate() {
        if i > 0 && (s.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(ch);
    }
    out
}

/// Parse what a person types into an amount field: `12`, `12.5`, `-1,234.56`, `$12`, `(4.00)`.
/// Returns minor units.
pub fn parse_amount(input: &str, code: &str) -> Option<i64> {
    let digits = minor_digits(code);
    let mut s: String = input.trim().chars().filter(|c| !c.is_whitespace() && *c != ',').collect();
    let mut neg = false;
    if s.starts_with('(') && s.ends_with(')') {
        neg = true;
        s = s[1..s.len() - 1].to_string();
    }
    let s = s.trim_start_matches(|c: char| !(c.is_ascii_digit() || c == '-' || c == '.' || c == '+'));
    let mut s = s.to_string();
    if let Some(rest) = s.strip_prefix('-') {
        neg = !neg;
        s = rest.to_string();
    } else if let Some(rest) = s.strip_prefix('+') {
        s = rest.to_string();
    }
    let s = s.trim_start_matches(|c: char| !(c.is_ascii_digit() || c == '.'));
    if s.is_empty() {
        return None;
    }
    let (whole, frac) = match s.split_once('.') {
        Some((w, f)) => (w, f),
        None => (s, ""),
    };
    if !whole.chars().all(|c| c.is_ascii_digit()) || !frac.chars().all(|c| c.is_ascii_digit()) {
        return None;
    }
    if frac.len() > digits as usize {
        return None;
    }
    let whole: i64 = if whole.is_empty() { 0 } else { whole.parse().ok()? };
    let mut frac_val: i64 = if frac.is_empty() { 0 } else { frac.parse().ok()? };
    for _ in frac.len()..digits as usize {
        frac_val *= 10;
    }
    let v = whole.checked_mul(10i64.pow(digits))?.checked_add(frac_val)?;
    Some(if neg { -v } else { v })
}

/// Convert `minor` units of `from` into `to` with `rate` (1 `from` = `rate` `to`), rounding half
/// away from zero, accounting for differing minor digits (JPY has 0, USD 2).
pub fn convert(minor: i64, from: &str, to: &str, rate: f64) -> i64 {
    let fd = minor_digits(from) as i32;
    let td = minor_digits(to) as i32;
    let v = minor as f64 * rate * 10f64.powi(td - fd);
    v.round() as i64
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn formats_common_currencies() {
        assert_eq!(format_minor(123456, "USD"), "$1,234.56");
        assert_eq!(format_minor(-500, "usd"), "-$5.00");
        assert_eq!(format_minor(1200, "JPY"), "¥1,200");
        assert_eq!(format_minor(350, "CHF"), "CHF 3.50");
        assert_eq!(format_minor(1234567, "KWD"), "KWD 1,234.567");
        assert_eq!(format_minor(100, "ABC"), "ABC 1.00");
        assert_eq!(format_minor(0, "EUR"), "€0.00");
    }

    #[test]
    fn compact_formats_for_axes() {
        assert_eq!(format_compact(123_456_789, "USD"), "$1.2M");
        assert_eq!(format_compact(1_234_500, "USD"), "$12k");
        assert_eq!(format_compact(123_450, "USD"), "$1.2k");
        assert_eq!(format_compact(-45_600, "USD"), "-$456");
    }

    #[test]
    fn parses_typed_amounts() {
        assert_eq!(parse_amount("12", "USD"), Some(1200));
        assert_eq!(parse_amount("12.5", "USD"), Some(1250));
        assert_eq!(parse_amount("-1,234.56", "USD"), Some(-123456));
        assert_eq!(parse_amount("$12", "USD"), Some(1200));
        assert_eq!(parse_amount("(4.00)", "USD"), Some(-400));
        assert_eq!(parse_amount("-$4", "USD"), Some(-400));
        assert_eq!(parse_amount("1200", "JPY"), Some(1200));
        assert_eq!(parse_amount("12.345", "USD"), None);
        assert_eq!(parse_amount("abc", "USD"), None);
        assert_eq!(parse_amount("", "USD"), None);
    }

    #[test]
    fn converts_across_minor_digits() {
        assert_eq!(convert(10_000, "EUR", "USD", 1.08), 10_800);
        assert_eq!(convert(1_000, "JPY", "USD", 0.0067), 670);
        assert_eq!(convert(670, "USD", "JPY", 149.0), 998);
    }
}
