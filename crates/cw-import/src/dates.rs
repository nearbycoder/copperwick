//! Date parsing: ISO (`2026-10-05`, `2026/10/05`, `20261005`), numeric day/month or month/day with
//! `/`, `.`, `-` and two-digit years, named months in several languages, and trailing times.

use chrono::NaiveDate;

use crate::DateFormat;
use crate::text::fold_key;

/// A date cell broken into its parts.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Shape {
    /// Year first (`2026-10-05`, `20261005`): (year, month, day).
    Ymd(i32, u32, u32),
    /// A month name (`Oct 5, 2026`): (year, month, day).
    Named(i32, u32, u32),
    /// Three numbers with the year last: day/month or month/day. (first, second, year).
    Ambiguous(u32, u32, i32),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Tok {
    Num(u32, usize),
    Month(u32),
}

fn month_from_word(w: &str) -> Option<u32> {
    Some(match w {
        "jan" | "january" | "januar" | "janner" | "janvier" | "janv" | "enero" | "ene" | "januari" | "janeiro"
        | "gennaio" | "gen" => 1,
        "feb" | "february" | "februar" | "fevrier" | "fevr" | "fev" | "febrero" | "februari" | "fevereiro"
        | "febbraio" => 2,
        "mar" | "march" | "marz" | "mrz" | "mars" | "marzo" | "maart" | "mrt" | "marco" => 3,
        "apr" | "april" | "avril" | "avr" | "abril" | "abr" | "aprile" => 4,
        "may" | "mai" | "mayo" | "mei" | "maio" | "maggio" | "mag" => 5,
        "jun" | "june" | "juni" | "juin" | "junio" | "junho" | "giugno" | "giu" => 6,
        "jul" | "july" | "juli" | "juillet" | "juil" | "julio" | "julho" | "luglio" | "lug" => 7,
        "aug" | "august" | "aout" | "agosto" | "ago" | "augustus" => 8,
        "sep" | "sept" | "september" | "septembre" | "septiembre" | "setiembre" | "set" | "setembro" | "settembre" => 9,
        "oct" | "october" | "okt" | "oktober" | "octobre" | "octubre" | "out" | "outubro" | "ottobre" | "ott" => 10,
        "nov" | "november" | "novembre" | "noviembre" | "novembro" => 11,
        "dec" | "december" | "dez" | "dezember" | "decembre" | "diciembre" | "dic" | "dezembro" | "dicembre" => 12,
        _ => return None,
    })
}

fn is_filler_word(w: &str) -> bool {
    matches!(
        w,
        "mon"
            | "monday"
            | "tue"
            | "tues"
            | "tuesday"
            | "wed"
            | "wednesday"
            | "thu"
            | "thur"
            | "thurs"
            | "thursday"
            | "fri"
            | "friday"
            | "sat"
            | "saturday"
            | "sun"
            | "sunday"
            | "de"
            | "del"
            | "of"
            | "the"
            | "st"
            | "nd"
            | "rd"
            | "th"
            | "am"
            | "pm"
            | "t"
            | "z"
            | "utc"
            | "gmt"
            | "est"
            | "edt"
            | "cst"
            | "cdt"
            | "pst"
            | "pdt"
            | "cet"
            | "cest"
            | "bst"
            | "h"
    )
}

struct Tokens {
    buf: [Tok; 4],
    len: usize,
}

impl Tokens {
    fn new() -> Self {
        Self { buf: [Tok::Num(0, 0); 4], len: 0 }
    }
    fn push(&mut self, tok: Tok) -> bool {
        if self.len >= 4 {
            return false;
        }
        self.buf[self.len] = tok;
        self.len += 1;
        true
    }
    fn as_slice(&self) -> &[Tok] {
        &self.buf[..self.len]
    }
}

fn tokenize(s: &str) -> Option<Tokens> {
    let mut toks = Tokens::new();
    let bytes = s.as_bytes();
    let len = bytes.len();
    let mut i = 0usize;
    while i < len {
        let b = bytes[i];
        if b.is_ascii_digit() {
            let start = i;
            let mut val: u32 = 0;
            while i < len && bytes[i].is_ascii_digit() {
                if i - start >= 8 {
                    return None;
                }
                val = val * 10 + u32::from(bytes[i] - b'0');
                i += 1;
            }
            if !toks.push(Tok::Num(val, i - start)) {
                return None;
            }
        } else if b.is_ascii_alphabetic() {
            let start = i;
            while i < len && bytes[i].is_ascii_alphabetic() {
                i += 1;
            }
            // If immediately followed by a non-ASCII alphabetic char (e.g. `Mär`, `déc`), extend through it.
            let mut has_non_ascii = false;
            if i < len && !bytes[i].is_ascii() {
                for c in s[i..].chars() {
                    if !c.is_alphabetic() {
                        break;
                    }
                    has_non_ascii = true;
                    i += c.len_utf8();
                }
            }
            let slice = &s[start..i];
            let matched = if !has_non_ascii && slice.len() <= 16 {
                let mut low = [0u8; 16];
                for (d, &ch) in low.iter_mut().zip(slice.as_bytes()) {
                    *d = ch.to_ascii_lowercase();
                }
                let word = std::str::from_utf8(&low[..slice.len()]).ok()?;
                if let Some(m) = month_from_word(word) {
                    Some(Some(m))
                } else if is_filler_word(word) {
                    Some(None)
                } else {
                    None
                }
            } else {
                let word = fold_key(slice);
                if let Some(m) = month_from_word(&word) {
                    Some(Some(m))
                } else if is_filler_word(&word) {
                    Some(None)
                } else {
                    None
                }
            };
            match matched {
                Some(Some(m)) => {
                    if !toks.push(Tok::Month(m)) {
                        return None;
                    }
                }
                Some(None) => {}
                None => return None,
            }
        } else if b == b':' {
            // A time: drop its hour and ignore the rest.
            if toks.len > 0 && matches!(toks.buf[toks.len - 1], Tok::Num(_, l) if l <= 2) {
                toks.len -= 1;
            }
            break;
        } else if b == b'+' && toks.len >= 3 {
            break; // time-zone offset
        } else if matches!(b, b'/' | b'.' | b'-' | b' ' | b',' | b'\'' | b'\t') {
            i += 1;
        } else if !b.is_ascii() {
            let c = s[i..].chars().next()?;
            if c == '\u{a0}' {
                i += c.len_utf8();
            } else if c.is_alphabetic() {
                let start = i;
                for ch in s[i..].chars() {
                    if !ch.is_alphabetic() {
                        break;
                    }
                    i += ch.len_utf8();
                }
                let word = fold_key(&s[start..i]);
                if let Some(m) = month_from_word(&word) {
                    if !toks.push(Tok::Month(m)) {
                        return None;
                    }
                } else if !is_filler_word(&word) {
                    return None;
                }
            } else {
                return None;
            }
        } else {
            return None;
        }
    }
    Some(toks)
}

fn expand_year(value: u32, len: usize) -> Option<i32> {
    let year = match len {
        2 => {
            if value < 70 {
                2000 + value
            } else {
                1900 + value
            }
        }
        4 => value,
        _ => return None,
    };
    let year = i32::try_from(year).ok()?;
    (1970..=2100).contains(&year).then_some(year)
}

/// Break a cell into a date shape without deciding day/month order.
pub(crate) fn shape(s: &str) -> Option<Shape> {
    let s = s.trim();
    if s.is_empty() || s.len() > 40 {
        return None;
    }
    let toks = tokenize(s)?;
    let mut month: Option<u32> = None;
    let mut nums = [(0u32, 0usize); 4];
    let mut nlen = 0usize;
    for &t in toks.as_slice() {
        match t {
            Tok::Month(m) => {
                if month.is_some() {
                    return None;
                }
                month = Some(m);
            }
            Tok::Num(v, l) => {
                nums[nlen] = (v, l);
                nlen += 1;
            }
        }
    }
    let shape = match (month, &nums[..nlen]) {
        (Some(m), &[a, b]) => {
            // `Oct 5, 2026`, `05-Oct-26`, `2026-Oct-05`.
            let (day, year) = if a.1 == 4 { (b.0, expand_year(a.0, a.1)?) } else { (a.0, expand_year(b.0, b.1)?) };
            Shape::Named(year, m, day)
        }
        (None, &[a, b, c]) => {
            if a.1 == 4 && b.1 <= 2 && c.1 <= 2 {
                Shape::Ymd(expand_year(a.0, 4)?, b.0, c.0)
            } else if a.1 <= 2 && b.1 <= 2 && (c.1 == 4 || c.1 == 2) {
                Shape::Ambiguous(a.0, b.0, expand_year(c.0, c.1)?)
            } else {
                return None;
            }
        }
        (None, &[a]) if a.1 == 8 => {
            let (hi, lo) = (a.0 / 10_000, a.0 % 10_000);
            if (1970..=2100).contains(&hi) {
                Shape::Ymd(i32::try_from(hi).ok()?, lo / 100, lo % 100)
            } else if (1970..=2100).contains(&lo) {
                Shape::Ambiguous(hi / 100, hi % 100, i32::try_from(lo).ok()?)
            } else {
                return None;
            }
        }
        _ => return None,
    };
    // At least one reading must be a real calendar date.
    let valid = match shape {
        Shape::Ymd(y, m, d) | Shape::Named(y, m, d) => NaiveDate::from_ymd_opt(y, m, d).is_some(),
        Shape::Ambiguous(a, b, y) => {
            NaiveDate::from_ymd_opt(y, b, a).is_some() || NaiveDate::from_ymd_opt(y, a, b).is_some()
        }
    };
    valid.then_some(shape)
}

/// Parse a date cell with the column's format. Unambiguous forms (year first, month names) are
/// accepted whatever the format says.
pub(crate) fn parse_date(s: &str, format: &DateFormat) -> Option<NaiveDate> {
    match shape(s)? {
        Shape::Ymd(y, m, d) | Shape::Named(y, m, d) => NaiveDate::from_ymd_opt(y, m, d),
        Shape::Ambiguous(a, b, y) => match format {
            DateFormat::MonthDayYear => NaiveDate::from_ymd_opt(y, a, b),
            DateFormat::DayMonthYear => NaiveDate::from_ymd_opt(y, b, a),
            DateFormat::YearMonthDay | DateFormat::Named => {
                NaiveDate::from_ymd_opt(y, b, a).or_else(|| NaiveDate::from_ymd_opt(y, a, b))
            }
        },
    }
}

/// Whether a cell reads as a date in some format.
pub(crate) fn looks_like_date(s: &str) -> bool {
    shape(s).is_some()
}

/// The format chosen for a whole date column.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct DateInference {
    pub format: DateFormat,
    /// False when day/month order could not be settled from the data.
    pub confident: bool,
    pub note: Option<String>,
}

/// Decide a column's format from its cells. `prefer_day_first` comes from file-level cues (a
/// semicolon delimiter, decimal commas, non-English headers).
pub(crate) fn infer_format<'a>(
    cells: impl IntoIterator<Item = &'a str>,
    prefer_day_first: bool,
) -> Option<DateInference> {
    let (mut ymd, mut named) = (0usize, 0usize);
    let mut ambiguous: Vec<(u32, u32, i32)> = Vec::new();
    let mut dotted = 0usize;
    for cell in cells {
        match shape(cell) {
            Some(Shape::Ymd(..)) => ymd += 1,
            Some(Shape::Named(..)) => named += 1,
            Some(Shape::Ambiguous(a, b, y)) => {
                ambiguous.push((a, b, y));
                if cell.contains('.') {
                    dotted += 1;
                }
            }
            None => {}
        }
    }
    let amb = ambiguous.len();
    if ymd + named + amb == 0 {
        return None;
    }
    if ymd >= named && ymd >= amb {
        return Some(DateInference { format: DateFormat::YearMonthDay, confident: true, note: None });
    }
    if named >= amb {
        return Some(DateInference { format: DateFormat::Named, confident: true, note: None });
    }
    let day_first_only = ambiguous.iter().filter(|(a, b, _)| *a > 12 && *b <= 12).count();
    let month_first_only = ambiguous.iter().filter(|(a, b, _)| *b > 12 && *a <= 12).count();
    let dmy = DateInference { format: DateFormat::DayMonthYear, confident: true, note: None };
    let mdy = DateInference { format: DateFormat::MonthDayYear, confident: true, note: None };
    match (day_first_only > 0, month_first_only > 0) {
        (true, false) => return Some(dmy),
        (false, true) => return Some(mdy),
        (true, true) => {
            let format =
                if day_first_only >= month_first_only { DateFormat::DayMonthYear } else { DateFormat::MonthDayYear };
            return Some(DateInference {
                format,
                confident: false,
                note: Some(
                    "Some dates only make sense as day/month and others as month/day. Check the date format.".into(),
                ),
            });
        }
        (false, false) => {}
    }
    // Nothing forces an order. Dates are usually listed in order and close together, so the
    // reading with smaller jumps between rows is more likely; otherwise use the file's locale cues.
    let jumps = |day_first: bool| -> i64 {
        let dates: Vec<NaiveDate> = ambiguous
            .iter()
            .filter_map(
                |&(a, b, y)| {
                    if day_first { NaiveDate::from_ymd_opt(y, b, a) } else { NaiveDate::from_ymd_opt(y, a, b) }
                },
            )
            .collect();
        dates.windows(2).map(|w| (w[1] - w[0]).num_days().abs()).sum()
    };
    let day_first = if amb >= 3 {
        let (d, m) = (jumps(true), jumps(false));
        if d * 3 < m {
            true
        } else if m * 3 < d {
            false
        } else {
            prefer_day_first || dotted * 2 > amb
        }
    } else {
        prefer_day_first || dotted * 2 > amb
    };
    let (format, words) = if day_first {
        (DateFormat::DayMonthYear, "day/month/year")
    } else {
        (DateFormat::MonthDayYear, "month/day/year")
    };
    Some(DateInference {
        format,
        confident: false,
        note: Some(format!(
            "The dates could be day/month or month/day. Copperwick read them as {words}; check a few dates before importing."
        )),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn d(y: i32, m: u32, day: u32) -> Option<NaiveDate> {
        NaiveDate::from_ymd_opt(y, m, day)
    }

    #[test]
    fn iso_and_compact() {
        for s in ["2026-10-05", "2026/10/05", "20261005", "2026.10.05", "2026-10-05T14:23:01Z", "2026-10-05 14:23:01"] {
            assert_eq!(parse_date(s, &DateFormat::YearMonthDay), d(2026, 10, 5), "{s}");
            assert_eq!(parse_date(s, &DateFormat::MonthDayYear), d(2026, 10, 5), "{s}");
        }
        assert_eq!(parse_date("2026-10-05 9:05", &DateFormat::YearMonthDay), d(2026, 10, 5));
        assert_eq!(parse_date("2026-02-30", &DateFormat::YearMonthDay), None);
    }

    #[test]
    fn numeric_orders() {
        assert_eq!(parse_date("10/05/2026", &DateFormat::MonthDayYear), d(2026, 10, 5));
        assert_eq!(parse_date("10/5/26", &DateFormat::MonthDayYear), d(2026, 10, 5));
        assert_eq!(parse_date("10-05-26", &DateFormat::MonthDayYear), d(2026, 10, 5));
        assert_eq!(parse_date("05/10/2026", &DateFormat::DayMonthYear), d(2026, 10, 5));
        assert_eq!(parse_date("05.10.2026", &DateFormat::DayMonthYear), d(2026, 10, 5));
        assert_eq!(parse_date("5-10-26", &DateFormat::DayMonthYear), d(2026, 10, 5));
        assert_eq!(parse_date("5.10.99", &DateFormat::DayMonthYear), d(1999, 10, 5));
        assert_eq!(parse_date("10/05/2026 2:23 PM", &DateFormat::MonthDayYear), d(2026, 10, 5));
        assert_eq!(parse_date("05.10.2026 14:23", &DateFormat::DayMonthYear), d(2026, 10, 5));
        assert_eq!(parse_date("13/13/2026", &DateFormat::DayMonthYear), None);
    }

    #[test]
    fn named_months() {
        for s in [
            "Oct 5, 2026",
            "05-Oct-2026",
            "5 October 2026",
            "October 5 2026",
            "5-Oct-26",
            "Mon, Oct 5, 2026",
            "October 5th, 2026",
            "5. Okt. 2026",
            "5 octobre 2026",
            "5 de octubre de 2026",
            "05-OUT-2026",
            "5 ottobre 2026",
            "2026-Oct-05",
            "5 okt 2026",
        ] {
            assert_eq!(parse_date(s, &DateFormat::Named), d(2026, 10, 5), "{s}");
        }
        assert_eq!(parse_date("5 Mär 2026", &DateFormat::Named), d(2026, 3, 5));
        assert_eq!(parse_date("5 déc. 2026", &DateFormat::Named), d(2026, 12, 5));
    }

    #[test]
    fn not_dates() {
        for s in ["", "12.34", "-1,234.56", "1.234,56", "Coffee", "2026", "12345", "Oct 2026 Rent", "99/99/9999", "1/2"]
        {
            assert_eq!(shape(s), None, "{s}");
        }
    }

    #[test]
    fn infers_column_order() {
        let dmy = infer_format(["01/10/2026", "15/10/2026", "03/11/2026"], false).unwrap();
        assert_eq!(dmy.format, DateFormat::DayMonthYear);
        assert!(dmy.confident);
        let mdy = infer_format(["10/01/2026", "10/15/2026"], true).unwrap();
        assert_eq!(mdy.format, DateFormat::MonthDayYear);
        assert!(mdy.confident);
        let iso = infer_format(["2026-10-01", "2026-10-15"], true).unwrap();
        assert_eq!(iso.format, DateFormat::YearMonthDay);
        let named = infer_format(["Oct 1, 2026", "Oct 15, 2026"], true).unwrap();
        assert_eq!(named.format, DateFormat::Named);
    }

    #[test]
    fn ambiguous_columns_use_cues() {
        // Day-first reading: Oct 1, 2, 3, 4 (tight). Month-first: Jan 10, Feb 10, Mar 10, Apr 10.
        let tight = infer_format(["01/10/2026", "02/10/2026", "03/10/2026", "04/10/2026"], false).unwrap();
        assert_eq!(tight.format, DateFormat::DayMonthYear);
        assert!(!tight.confident);
        assert!(tight.note.is_some());
        let locale = infer_format(["01/02/2026", "02/01/2026"], true).unwrap();
        assert_eq!(locale.format, DateFormat::DayMonthYear);
        let us = infer_format(["01/02/2026", "02/01/2026"], false).unwrap();
        assert_eq!(us.format, DateFormat::MonthDayYear);
        let dotted = infer_format(["01.02.2026", "02.01.2026"], false).unwrap();
        assert_eq!(dotted.format, DateFormat::DayMonthYear);
        let conflict = infer_format(["13/01/2026", "01/13/2026"], false).unwrap();
        assert!(!conflict.confident);
        assert_eq!(infer_format(["x", "y"], false), None);
    }
}
