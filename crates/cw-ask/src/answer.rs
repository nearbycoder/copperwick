//! Answers that show their work: a headline sentence, per-period values, grouped rows, the
//! matching transactions and the SQL that produced them.

use std::fmt::Write;

use chrono::NaiveDate;
use cw_core::{format_minor, model::Id};
use serde::Serialize;

use crate::{GroupBy, Measure, Plan};

#[derive(Clone, Debug, Serialize, PartialEq)]
pub struct PeriodValue {
    pub label: String,
    /// Minor units of the base currency, or a count for `Count`.
    pub value: i64,
    pub count: i64,
    /// Lines without an exchange rate, left out of the sum.
    pub unconverted: i64,
}

#[derive(Clone, Debug, Serialize, PartialEq)]
pub struct AnswerRow {
    pub period: String,
    pub key: String,
    pub value: i64,
    pub count: i64,
}

#[derive(Clone, Debug, Serialize, PartialEq)]
pub struct TxnRow {
    pub id: Id,
    pub date: NaiveDate,
    pub merchant: String,
    pub category: String,
    pub amount: i64,
    pub currency: String,
    pub amount_base: Option<i64>,
    pub account: String,
    pub period: String,
}

#[derive(Clone, Debug, Serialize, PartialEq)]
pub struct Answer {
    pub question: String,
    pub plan: Plan,
    /// "Built-in parser" or "On-device model (…)".
    pub interpreted_by: String,
    pub headline: String,
    pub details: Vec<String>,
    pub values: Vec<PeriodValue>,
    pub rows: Vec<AnswerRow>,
    pub transactions: Vec<TxnRow>,
    /// The queries as they ran (parameters written in), for "Show work".
    pub sql: Vec<String>,
    pub notes: Vec<String>,
    pub currency: String,
}

fn subject(plan: &Plan) -> String {
    let f = &plan.filters;
    let mut parts: Vec<&str> = Vec::with_capacity(f.categories.len() + f.groups.len());
    parts.extend(f.categories.iter().map(String::as_str));
    parts.extend(f.groups.iter().map(String::as_str));
    let mut s = String::new();
    if !parts.is_empty() {
        let _ = write!(s, " on {}", join_and_strs(&parts));
    }
    if !f.merchants.is_empty() {
        let _ = write!(s, " at {}", join_and(&f.merchants));
    }
    if !f.accounts.is_empty() {
        let _ = write!(s, " from {}", join_and(&f.accounts));
    }
    if let Some(t) = &f.text {
        let _ = write!(s, " mentioning “{t}”");
    }
    s
}

fn join_and_strs(v: &[&str]) -> String {
    match v.len() {
        0 => String::new(),
        1 => v[0].to_string(),
        2 => format!("{} and {}", v[0], v[1]),
        _ => format!("{}, and {}", v[..v.len() - 1].join(", "), v[v.len() - 1]),
    }
}

fn join_and(v: &[String]) -> String {
    match v.len() {
        0 => String::new(),
        1 => v[0].clone(),
        2 => format!("{} and {}", v[0], v[1]),
        _ => format!("{}, and {}", v[..v.len() - 1].join(", "), v[v.len() - 1]),
    }
}

pub(crate) fn headline(
    plan: &Plan,
    values: &[PeriodValue],
    rows: &[AnswerRow],
    txn_count: usize,
    currency: &str,
) -> (String, Vec<String>) {
    let money = |v: i64| format_minor(v, currency);
    let subj = subject(plan);
    let mut details = vec![];
    let label = |i: usize| {
        values
            .get(i)
            .map(|v| v.label.clone())
            .or_else(|| plan.periods.get(i).map(|p| p.label.clone()))
            .unwrap_or_default()
    };
    let in_period = |i: usize| {
        let l = label(i);
        if l.is_empty() {
            String::new()
        } else if l.starts_with("Last ")
            || l.starts_with("This ")
            || l.starts_with("Since ")
            || l.contains("so far")
            || l == "Today"
            || l == "Yesterday"
        {
            format!(" ({})", l.to_lowercase())
        } else {
            format!(" in {l}")
        }
    };
    let head = match (plan.measure, plan.group_by) {
        (Measure::Transactions, _) => {
            if txn_count == 0 {
                format!("No transactions{subj}{}.", in_period(0))
            } else {
                format!("{txn_count} transaction{}{subj}{}.", if txn_count == 1 { "" } else { "s" }, in_period(0))
            }
        }
        (_, Some(g)) => {
            let what = match g {
                GroupBy::Category => "category",
                GroupBy::Merchant => "merchant",
                GroupBy::Month => "month",
                GroupBy::Account => "account",
            };
            let first_period = label(0);
            let top: Vec<&AnswerRow> = rows.iter().filter(|r| r.period == first_period).collect();
            match (g, top.first()) {
                (_, None) => format!("Nothing to show{subj}{}.", in_period(0)),
                (GroupBy::Month, _) => {
                    let total: i64 = top.iter().map(|r| r.value).sum();
                    let avg = total / top.len().max(1) as i64;
                    let peak = top.iter().max_by_key(|r| r.value).expect("non-empty");
                    if plan.measure == Measure::Count {
                        format!(
                            "{} transactions{subj} over {} months; the busiest was {} ({}).",
                            total,
                            top.len(),
                            peak.key,
                            peak.value
                        )
                    } else {
                        format!(
                            "{}{subj} averaged {} a month over {} months; the highest was {} ({}).",
                            measure_word(plan.measure),
                            money(avg),
                            top.len(),
                            month_label(&peak.key),
                            money(peak.value)
                        )
                    }
                }
                (_, Some(first)) => {
                    let v = if plan.measure == Measure::Count { first.value.to_string() } else { money(first.value) };
                    format!("Your top {what}{subj}{} was {} at {}.", in_period(0), first.key, v)
                }
            }
        }
        (m, None) => {
            let v0 = values.first().map(|v| v.value).unwrap_or(0);
            let s = match m {
                Measure::Spending => format!("You spent {}{subj}{}.", money(v0), in_period(0)),
                Measure::Income => format!("You received {}{subj}{}.", money(v0), in_period(0)),
                Measure::Net => {
                    if v0 >= 0 {
                        format!("You brought in {} more than you spent{subj}{}.", money(v0), in_period(0))
                    } else {
                        format!("You spent {} more than you brought in{subj}{}.", money(-v0), in_period(0))
                    }
                }
                Measure::Count => {
                    format!("{} transaction{}{subj}{}.", v0, if v0 == 1 { "" } else { "s" }, in_period(0))
                }
                Measure::AveragePerMonth => {
                    format!("You spent {} a month on average{subj}{}.", money(v0), in_period(0))
                }
                Measure::Transactions => unreachable!(),
            };
            for (i, v) in values.iter().enumerate().skip(1) {
                let diff = v0 - v.value;
                let pct = if v.value != 0 { (diff as f64 * 100.0 / v.value.abs() as f64).round() as i64 } else { 0 };
                let (a, b) = if m == Measure::Count {
                    (v.value.to_string(), diff.abs().to_string())
                } else {
                    (money(v.value), money(diff.abs()))
                };
                let dir = if diff > 0 {
                    "up"
                } else if diff < 0 {
                    "down"
                } else {
                    "unchanged"
                };
                if diff == 0 {
                    details.push(format!("The same as {} ({a}).", v.label));
                } else if v.value != 0 {
                    details.push(format!("That's {dir} {b} ({pct:+}%) from {} ({a}).", v.label));
                } else {
                    details.push(format!("That's {dir} {b} from {} ({a}).", v.label));
                }
                let _ = i;
            }
            s
        }
    };
    if let Some(u) = values.iter().map(|v| v.unconverted).max().filter(|u| *u > 0) {
        details.push(format!(
            "{u} transaction{} in other currencies had no exchange rate and were left out.",
            if u == 1 { "" } else { "s" }
        ));
    }
    (head, details)
}

fn measure_word(m: Measure) -> &'static str {
    match m {
        Measure::Income => "Income",
        Measure::Net => "Net",
        _ => "Spending",
    }
}

fn month_label(key: &str) -> String {
    cw_core::Month::parse(key).map(|m| m.label()).unwrap_or_else(|| key.to_string())
}
