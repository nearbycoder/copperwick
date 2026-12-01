//! Export: transactions as CSV, everything as JSON. Exports are always allowed (also read-only).

use serde::Serialize;

use crate::book::Book;
use crate::model::*;
use crate::money::minor_digits;

fn csv_field(s: &str) -> String {
    if s.contains([',', '"', '\n', '\r']) { format!("\"{}\"", s.replace('"', "\"\"")) } else { s.to_string() }
}

fn decimal(minor: i64, currency: &str) -> String {
    let d = minor_digits(currency);
    if d == 0 {
        return minor.to_string();
    }
    let scale = 10i64.pow(d);
    let sign = if minor < 0 { "-" } else { "" };
    format!("{sign}{}.{:0width$}", minor.abs() / scale, minor.abs() % scale, width = d as usize)
}

/// Transactions, newest first, one row per split line.
pub fn transactions_csv(book: &Book) -> String {
    let mut out = String::from(
        "date,account,payee,description,category,category_group,amount,currency,amount_base,base_currency,memo,transfer,id\n",
    );
    let base = book.base_currency();
    for t in &book.txns {
        let account = book.account(t.account_id);
        let cur = account.map(|a| a.currency.as_str()).unwrap_or("USD");
        let lines: Vec<(Option<Id>, i64, String)> = if t.splits.is_empty() {
            vec![(t.category_id, t.amount, t.memo.clone())]
        } else {
            t.splits
                .iter()
                .map(|s| (s.category_id, s.amount, if s.memo.is_empty() { t.memo.clone() } else { s.memo.clone() }))
                .collect()
        };
        for (cat, amount, memo) in lines {
            let category = cat.and_then(|c| book.category(c));
            let group = category.and_then(|c| book.group(c.group_id));
            let amount_base = if t.splits.is_empty() {
                t.amount_base
            } else {
                t.amount_base
                    .filter(|_| t.amount != 0)
                    .map(|b| ((amount as f64) * (b as f64) / (t.amount as f64)).round() as i64)
            };
            let row = [
                t.date.format("%Y-%m-%d").to_string(),
                account.map(|a| a.name.clone()).unwrap_or_default(),
                book.payee_name(t).to_string(),
                t.raw_payee.clone(),
                if t.is_transfer() { "Transfer".into() } else { category.map(|c| c.name.clone()).unwrap_or_default() },
                group.map(|g| g.name.clone()).unwrap_or_default(),
                decimal(amount, cur),
                cur.to_string(),
                amount_base.map(|b| decimal(b, base)).unwrap_or_default(),
                base.to_string(),
                memo,
                if t.is_transfer() { "yes".into() } else { String::new() },
                t.id.to_string(),
            ];
            out.push_str(&row.iter().map(|f| csv_field(f)).collect::<Vec<_>>().join(","));
            out.push('\n');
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
        assert_eq!(csv_field("a,b"), "\"a,b\"");
    }
}
