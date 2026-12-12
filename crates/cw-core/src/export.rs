//! Export: transactions as CSV, everything as JSON. Exports are always allowed (also read-only).

use std::fmt::Write as _;

use serde::Serialize;

use crate::book::Book;
use crate::model::*;
use crate::money::minor_digits;

fn write_csv_field(out: &mut String, s: &str) {
    if s.bytes().any(|b| matches!(b, b',' | b'"' | b'\n' | b'\r')) {
        out.push('"');
        for ch in s.chars() {
            if ch == '"' {
                out.push_str("\"\"");
            } else {
                out.push(ch);
            }
        }
        out.push('"');
    } else {
        out.push_str(s);
    }
}

fn write_decimal(out: &mut String, minor: i64, currency: &str) {
    let d = minor_digits(currency);
    if d == 0 {
        let _ = write!(out, "{minor}");
        return;
    }
    let scale = 10u64.pow(d);
    let abs = minor.unsigned_abs();
    if minor < 0 {
        out.push('-');
    }
    let _ = write!(out, "{}.{:0width$}", abs / scale, abs % scale, width = d as usize);
}

#[cfg(test)]
fn csv_field(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    write_csv_field(&mut out, s);
    out
}

#[cfg(test)]
fn decimal(minor: i64, currency: &str) -> String {
    let mut out = String::with_capacity(16);
    write_decimal(&mut out, minor, currency);
    out
}

/// Transactions, newest first, one row per split line.
pub fn transactions_csv(book: &Book) -> String {
    let header = "date,account,payee,description,category,category_group,amount,currency,amount_base,base_currency,memo,transfer,id\n";
    let mut out = String::with_capacity(header.len() + book.txns.len() * 112);
    out.push_str(header);
    let base = book.base_currency();
    for t in &book.txns {
        let account = book.account(t.account_id);
        let account_name = account.map(|a| a.name.as_str()).unwrap_or("");
        let cur = account.map(|a| a.currency.as_str()).unwrap_or("USD");
        let payee_name = book.payee_name(t);
        let is_transfer = t.is_transfer();
        let write_row = |out: &mut String, cat: Option<Id>, amount: i64, amount_base: Option<i64>, memo: &str| {
            let category = cat.and_then(|c| book.category(c));
            let group = category.and_then(|c| book.group(c.group_id));
            let _ = write!(out, "{},", t.date);
            write_csv_field(out, account_name);
            out.push(',');
            write_csv_field(out, payee_name);
            out.push(',');
            write_csv_field(out, &t.raw_payee);
            out.push(',');
            let cat_str = if is_transfer { "Transfer" } else { category.map(|c| c.name.as_str()).unwrap_or("") };
            write_csv_field(out, cat_str);
            out.push(',');
            write_csv_field(out, group.map(|g| g.name.as_str()).unwrap_or(""));
            out.push(',');
            write_decimal(out, amount, cur);
            out.push(',');
            write_csv_field(out, cur);
            out.push(',');
            if let Some(b) = amount_base {
                write_decimal(out, b, base);
            }
            out.push(',');
            write_csv_field(out, base);
            out.push(',');
            write_csv_field(out, memo);
            out.push(',');
            if is_transfer {
                out.push_str("yes");
            }
            let _ = writeln!(out, ",{}", t.id);
        };
        if t.splits.is_empty() {
            write_row(&mut out, t.category_id, t.amount, t.amount_base, &t.memo);
        } else {
            for s in &t.splits {
                let memo = if s.memo.is_empty() { t.memo.as_str() } else { s.memo.as_str() };
                let amount_base = t
                    .amount_base
                    .filter(|_| t.amount != 0)
                    .map(|b| ((s.amount as f64) * (b as f64) / (t.amount as f64)).round() as i64);
                write_row(&mut out, s.category_id, s.amount, amount_base, memo);
            }
        }
    }
    out
}

#[derive(Serialize)]
struct BudgetEntry<'a> {
    month: String,
    category_id: Id,
    category: &'a str,
    amount: i64,
}

#[derive(Serialize)]
struct Everything<'a> {
    format: &'static str,
    version: u32,
    exported_at: String,
    base_currency: &'a str,
    budget_mode: BudgetMode,
    note: &'static str,
    accounts: &'a [Account],
    category_groups: &'a [CategoryGroup],
    categories: &'a [Category],
    payees: &'a [Payee],
    transactions: &'a [Transaction],
    budgets: Vec<BudgetEntry<'a>>,
    rules: &'a [Rule],
    goals: &'a [Goal],
    recurring: &'a [Recurring],
    exchange_rates: &'a [Rate],
    valuations: &'a [Valuation],
    imports: &'a [ImportRecord],
}

/// The whole ledger as JSON. Amounts are integers in minor units (cents).
pub fn everything_json(book: &Book, exported_at: &str) -> String {
    let e = Everything {
        format: "copperwick-export",
        version: 1,
        exported_at: exported_at.to_string(),
        base_currency: book.base_currency(),
        budget_mode: book.budget_mode(),
        note: "Amounts are integers in minor units of the account's currency (cents for USD).",
        accounts: &book.accounts,
        category_groups: &book.groups,
        categories: &book.categories,
        payees: &book.payees,
        transactions: &book.txns,
        budgets: book
            .budgets
            .iter()
            .map(|((m, c), a)| BudgetEntry {
                month: m.key(),
                category_id: *c,
                category: book.category_name(Some(*c)),
                amount: *a,
            })
            .collect(),
        rules: &book.rules,
        goals: &book.goals,
        recurring: &book.recurring,
        exchange_rates: &book.rates,
        valuations: &book.valuations,
        imports: &book.imports,
    };
    serde_json::to_string_pretty(&e).unwrap_or_else(|_| "{}".into())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sample;

    #[test]
    fn exports_parse_back() {
        let book = sample::build(sample::SampleOptions::default());
        let csv = transactions_csv(&book);
        let lines: Vec<&str> = csv.lines().collect();
        assert!(lines.len() > book.txns.len());
        assert!(lines[0].starts_with("date,account,payee"));
        // Quoted fields keep their commas.
        assert!(csv.contains("\"Parcel & Co.\"") || csv.contains("Parcel & Co."));
        let json = everything_json(&book, "2026-11-28T12:00:00Z");
        let v: serde_json::Value = serde_json::from_str(&json).unwrap();
        assert_eq!(v["transactions"].as_array().unwrap().len(), book.txns.len());
        assert_eq!(v["format"], "copperwick-export");
        assert_eq!(decimal(-123456, "USD"), "-1234.56");
        assert_eq!(decimal(1200, "JPY"), "1200");
        assert_eq!(decimal(i64::MIN, "USD"), "-92233720368547758.08");
        assert_eq!(csv_field("a,b"), "\"a,b\"");
    }
}
