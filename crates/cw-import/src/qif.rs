//! Quicken Interchange Format: `!Type:Bank|CCard|Cash|Oth A|Oth L` sections, `!Account` blocks,
//! splits, and the date quirks of Quicken versions (`10/ 5'26`, `5.10.2026`, `2026-10-05`).
//! Investment sections and lists (categories, classes, memorized transactions) are skipped.

use crate::amounts::{DecimalVotes, parse_amount};
use crate::dates::{infer_format, parse_date};
use crate::text::collapse_ws;
use crate::{
    AccountHint, DecimalStyle, FileFormat, ImportError, ImportWarning, ParsedFile, RawSplit, RawTxn,
};

/// Whether the text starts like a QIF file.
pub(crate) fn looks_like_qif(text: &str) -> bool {
    let first = text
        .lines()
        .map(str::trim)
        .find(|l| !l.is_empty())
        .unwrap_or("");
    let lower = first.to_ascii_lowercase();
    ["!type:", "!type ", "!account", "!option:", "!clear:"]
        .iter()
        .any(|p| lower.starts_with(p))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Section {
    Txns,
    Account,
    Skip,
}

#[derive(Default)]
struct Rec {
    line: usize,
    date: Option<String>,
    amount: Option<String>,
    payee: Option<String>,
    memo: Option<String>,
    category: Option<String>,
    number: Option<String>,
    splits: Vec<(Option<String>, Option<String>, Option<String>)>,
    statement: usize,
}

impl Rec {
    fn is_empty(&self) -> bool {
        self.date.is_none()
            && self.amount.is_none()
            && self.payee.is_none()
            && self.memo.is_none()
            && self.splits.is_empty()
    }
}

fn lines(text: &str) -> impl Iterator<Item = (usize, &str)> {
    text.split('\n')
        .flat_map(|l| l.split('\r'))
        .enumerate()
        .map(|(i, l)| (i + 1, l))
}

fn kind_for(type_name: &str) -> Option<&'static str> {
    Some(match type_name.trim().to_ascii_lowercase().as_str() {
        "bank" => "checking",
        "ccard" | "credit card" => "credit",
        "cash" => "cash",
        "oth a" | "oth l" => "other",
        "invst" | "port" => "investment",
        _ => return None,
    })
}

fn mask_name(name: &str) -> String {
    // Account names sometimes include the account number; keep only its last digits.
    let mut out = String::new();
    for word in name.split_whitespace() {
        if !out.is_empty() {
            out.push(' ');
        }
        let digits = word.chars().filter(char::is_ascii_digit).count();
        if digits >= 6 {
            out.push_str(&crate::text::mask_account(word).unwrap_or_default());
        } else {
            out.push_str(word);
        }
    }
    out
}

pub(crate) fn parse(text: &str) -> Result<ParsedFile, ImportError> {
    let mut section = Section::Skip;
    let mut statements: Vec<AccountHint> = Vec::new();
    let mut current_account: Option<usize> = None;
    let mut account_type_seen = false;
    let mut recs: Vec<Rec> = Vec::new();
    let mut warnings = Vec::new();
    let mut warned: Vec<String> = Vec::new();
    let mut rec = Rec::default();
    let mut acct = AccountHint::default();
    let mut saw_header = false;

    for (line_no, raw) in lines(text) {
        let line = raw.trim_end();
        if line.trim().is_empty() {
            continue;
        }
        if let Some(header) = line.strip_prefix('!') {
            saw_header = true;
            let h = header.trim().to_ascii_lowercase();
            if let Some(t) = h.strip_prefix("type:").or_else(|| h.strip_prefix("type ")) {
                let t = t.trim();
                match kind_for(t) {
                    Some("investment") | None => {
                        section = Section::Skip;
                        let what = match t {
                            "invst" | "port" => "investment transactions",
                            "memorized" => "memorized transactions",
                            "cat" => "category list",
                            "class" => "class list",
                            _ => "an unsupported section",
                        };
                        if !warned.iter().any(|w| w == what) {
                            warned.push(what.to_string());
                            warnings.push(ImportWarning {
                                line: line_no,
                                message: format!("Skipped the {what}."),
                            });
                        }
                    }
                    Some(kind) => {
                        section = Section::Txns;
                        let reuse = current_account.filter(|&i| {
                            !account_type_seen
                                || statements[i].kind.as_deref().is_none_or(|k| k == kind)
                        });
                        current_account = Some(match reuse {
                            Some(i) => {
                                statements[i].kind.get_or_insert_with(|| kind.to_string());
                                i
                            }
                            None => {
                                statements.push(AccountHint {
                                    kind: Some(kind.into()),
                                    ..AccountHint::default()
                                });
                                statements.len() - 1
                            }
                        });
                        account_type_seen = true;
                    }
                }
            } else if h.starts_with("account") {
                section = Section::Account;
                acct = AccountHint::default();
            } else {
                // `!Option:AutoSwitch`, `!Clear:AutoSwitch` and the like.
                section = if h.starts_with("clear") {
                    Section::Skip
                } else {
                    section
                };
            }
            continue;
        }
        let (code, value) = {
            let mut chars = line.chars();
            let code = chars.next().unwrap_or(' ');
            (code, chars.as_str().trim())
        };
        match section {
            Section::Skip => {}
            Section::Account => match code {
                'N' => acct.name = Some(mask_name(value)),
                'T' => acct.kind = kind_for(value).map(str::to_string),
                '^' => {
                    statements.push(std::mem::take(&mut acct));
                    current_account = Some(statements.len() - 1);
                    account_type_seen = false;
                }
                _ => {}
            },
            Section::Txns => {
                if rec.is_empty() && rec.line == 0 {
                    rec.line = line_no;
                }
                let v = || Some(value.to_string()).filter(|s| !s.is_empty());
                match code {
                    'D' => rec.date = v(),
                    'T' | 'U' => {
                        if rec.amount.is_none() || code == 'T' {
                            rec.amount = v();
                        }
                    }
                    'P' => rec.payee = v().map(|s| collapse_ws(&s)),
                    'M' => rec.memo = v().map(|s| collapse_ws(&s)),
                    'L' => rec.category = v(),
                    'N' => rec.number = v(),
                    'S' => rec.splits.push((v(), None, None)),
                    'E' => match rec.splits.last_mut() {
                        Some(s) if s.1.is_none() && s.2.is_none() => s.1 = v(),
                        _ => rec.splits.push((None, v(), None)),
                    },
                    '$' => match rec.splits.last_mut() {
                        Some(s) if s.2.is_none() => s.2 = v(),
                        _ => rec.splits.push((None, None, v())),
                    },
                    '^' => {
                        rec.statement = current_account.unwrap_or(0);
                        if !rec.is_empty() {
                            recs.push(std::mem::take(&mut rec));
                        } else {
                            rec = Rec::default();
                        }
                    }
                    _ => {}
                }
            }
        }
    }
    if section == Section::Txns && !rec.is_empty() {
        rec.statement = current_account.unwrap_or(0);
        recs.push(rec);
    }
    if !saw_header {
        return Err(ImportError::UnknownFormat);
    }

    // Decide the file's date order and decimal style from every record, then convert.
    let date_cells: Vec<String> = recs
        .iter()
        .filter_map(|r| r.date.as_deref().map(normalize_date))
        .collect();
    let format = infer_format(date_cells.iter().map(String::as_str), false)
        .map_or(crate::DateFormat::MonthDayYear, |i| i.format);
    let mut votes = DecimalVotes::default();
    for r in &recs {
        if let Some(a) = &r.amount {
            votes.add(a);
        }
    }
    let decimal = votes.decide(DecimalStyle::Dot);
    let mut txns = Vec::new();
    for r in recs {
        let Some(date) = r
            .date
            .as_deref()
            .and_then(|d| parse_date(&normalize_date(d), &format))
        else {
            let msg = match &r.date {
                Some(d) => {
                    format!("Skipped an entry: the date \u{201c}{d}\u{201d} couldn't be read.")
                }
                None => "Skipped an entry with no date.".to_string(),
            };
            warnings.push(ImportWarning {
                line: r.line,
                message: msg,
            });
            continue;
        };
        let amount = r
            .amount
            .as_deref()
            .and_then(|a| parse_amount(a, decimal, 2))
            .map(|a| a.marked_value().unwrap_or(a.minor));
        let Some(amount) = amount else {
            let msg = match &r.amount {
                Some(a) => {
                    format!("Skipped an entry: the amount \u{201c}{a}\u{201d} isn't a number.")
                }
                None => "Skipped an entry with no amount.".to_string(),
            };
            warnings.push(ImportWarning {
                line: r.line,
                message: msg,
            });
            continue;
        };
        let splits = r
            .splits
            .iter()
            .filter_map(|(cat, memo, amt)| {
                let a = parse_amount(amt.as_deref()?, decimal, 2)?;
                Some(RawSplit {
                    category_hint: cat.clone(),
                    memo: memo.as_deref().map(collapse_ws).filter(|m| !m.is_empty()),
                    amount_minor: a.marked_value().unwrap_or(a.minor),
                })
            })
            .collect();
        let (payee, memo) = match (r.payee, r.memo) {
            (Some(p), m) => (p, m),
            (None, Some(m)) => (m, None),
            (None, None) => ("(no description)".to_string(), None),
        };
        let check_number = r.number.filter(|n| {
            n.chars().any(|c| c.is_ascii_digit())
                && n.chars().all(|c| c.is_ascii_alphanumeric() || c == '-')
        });
        txns.push(RawTxn {
            date,
            amount_minor: amount,
            payee,
            memo,
            category_hint: r.category,
            check_number,
            bank_id: None,
            balance_minor: None,
            currency: None,
            line: r.line,
            splits,
            statement: r.statement,
        });
    }
    if txns.is_empty() {
        return Err(ImportError::NoTransactions);
    }
    // Keep only accounts that have transactions, renumbering the statement indexes.
    let mut used: Vec<usize> = txns.iter().map(|t| t.statement).collect();
    used.sort_unstable();
    used.dedup();
    let kept: Vec<AccountHint> = used
        .iter()
        .map(|&i| statements.get(i).cloned().unwrap_or_default())
        .collect();
    for t in &mut txns {
        t.statement = used.iter().position(|&u| u == t.statement).unwrap_or(0);
    }
    if kept.len() > 1 {
        warnings.push(ImportWarning {
            line: 0,
            message: format!(
                "This file holds {} accounts. Transactions from all of them are included.",
                kept.len()
            ),
        });
    }
    let account = kept.first().cloned().unwrap_or_default();
    Ok(ParsedFile {
        format: FileFormat::Qif,
        account,
        statements: kept,
        txns,
        warnings,
    })
}

/// `10/ 5'26` → `10/5/26`; Quicken writes the year after an apostrophe for 2000 and later.
fn normalize_date(d: &str) -> String {
    d.trim().replace('\'', "/").replace(' ', "")
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::NaiveDate;

    #[test]
    fn basic_bank() {
        let qif = "!Type:Bank\nD10/ 5'26\nT-12.34\nPCoffee\nLDining\nN101\n^\nD10/13'26\nU1,000.00\nPSalary\n^\n";
        let p = parse(qif).unwrap();
        assert_eq!(p.txns.len(), 2);
        assert_eq!(
            p.txns[0].date,
            NaiveDate::from_ymd_opt(2026, 10, 5).unwrap()
        );
        assert_eq!(p.txns[0].amount_minor, -1234);
        assert_eq!(p.txns[0].check_number.as_deref(), Some("101"));
        assert_eq!(p.txns[1].amount_minor, 100_000);
        assert_eq!(p.account.kind.as_deref(), Some("checking"));
    }

    #[test]
    fn splits_and_ccard() {
        let qif = "!Type:CCard\nD2026-10-05\nT-100.00\nPMarket\nSGroceries\nEfood\n$-60.00\nSHousehold\n$-40.00\n^\n";
        let p = parse(qif).unwrap();
        assert_eq!(p.txns[0].splits.len(), 2);
        assert_eq!(p.txns[0].splits[0].memo.as_deref(), Some("food"));
        assert_eq!(p.txns[0].splits[1].amount_minor, -4000);
        assert_eq!(p.account.kind.as_deref(), Some("credit"));
    }

    #[test]
    fn skips_investments_and_lists() {
        let qif = "!Type:Cat\nNFood\n^\n!Type:Invst\nD10/5/26\nNBuy\n^\n!Type:Bank\nD10/5/26\nT-1.00\nPX\n^\n";
        let p = parse(qif).unwrap();
        assert_eq!(p.txns.len(), 1);
        assert_eq!(p.warnings.len(), 2);
        assert!(parse("no header here").is_err());
    }
}
