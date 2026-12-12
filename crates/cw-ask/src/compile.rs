//! Plan → parameterised, read-only SQL over the `qa_transactions` view. Only this module writes
//! SQL, from a fixed set of fragments; every value from the plan is a bound parameter.

use std::fmt::Write as _;

use crate::{GroupBy, Measure, Period, Plan, Sort};

#[derive(Clone, Debug, PartialEq)]
pub enum Param {
    Text(String),
    Int(i64),
}

#[derive(Clone, Debug, PartialEq)]
pub struct CompiledQuery {
    pub period: Period,
    /// The aggregate (or grouped) query. Empty for plain transaction lists.
    pub sql: String,
    pub params: Vec<Param>,
    /// The matching transactions, for showing the work.
    pub rows_sql: String,
    pub rows_params: Vec<Param>,
}

impl CompiledQuery {
    /// The SQL with parameters written in, for display (never executed).
    pub fn display_sql(sql: &str, params: &[Param]) -> String {
        let mut out = String::with_capacity(sql.len() + params.len() * 12);
        let mut it = params.iter();
        for ch in sql.chars() {
            if ch == '?' {
                match it.next() {
                    Some(Param::Text(t)) => {
                        out.push('\'');
                        for c in t.chars() {
                            if c == '\'' {
                                out.push_str("''");
                            } else {
                                out.push(c);
                            }
                        }
                        out.push('\'');
                    }
                    Some(Param::Int(i)) => {
                        let _ = write!(out, "{i}");
                    }
                    None => out.push('?'),
                }
            } else {
                out.push(ch);
            }
        }
        out
    }
}

/// The conditions a measure implies.
fn measure_condition(m: Measure) -> &'static str {
    match m {
        Measure::Spending | Measure::AveragePerMonth => {
            "is_transfer = 0 AND is_income = 0 AND NOT (category IS NULL AND amount_base > 0)"
        }
        Measure::Income => "is_transfer = 0 AND (is_income = 1 OR (category IS NULL AND amount_base > 0))",
        Measure::Net | Measure::Count | Measure::Transactions => "is_transfer = 0",
    }
}

fn value_expr(m: Measure) -> &'static str {
    match m {
        Measure::Spending | Measure::AveragePerMonth => "COALESCE(-SUM(amount_base), 0)",
        Measure::Income | Measure::Net => "COALESCE(SUM(amount_base), 0)",
        Measure::Count | Measure::Transactions => "COUNT(*)",
    }
}

fn in_list(column: &str, values: &[String], params: &mut Vec<Param>) -> String {
    let mut out = String::with_capacity(column.len() + 14 + values.len() * 10);
    let _ = write!(out, "lower({column}) IN (");
    for (i, v) in values.iter().enumerate() {
        if i > 0 {
            out.push_str(", ");
        }
        out.push_str("lower(?)");
        params.push(Param::Text(v.clone()));
    }
    out.push(')');
    out
}

/// Build the WHERE clause for one period.
fn where_clause(plan: &Plan, period: &Period, minor_digits: u32) -> (String, Vec<Param>) {
    let mut conds = vec!["date BETWEEN ? AND ?".to_string(), measure_condition(plan.measure).to_string()];
    let mut params = vec![
        Param::Text(period.start.format("%Y-%m-%d").to_string()),
        Param::Text(period.end.format("%Y-%m-%d").to_string()),
    ];
    let f = &plan.filters;
    if !f.categories.is_empty() || !f.groups.is_empty() {
        let mut parts = vec![];
        if !f.categories.is_empty() {
            parts.push(in_list("category", &f.categories, &mut params));
        }
        if !f.groups.is_empty() {
            parts.push(in_list("category_group", &f.groups, &mut params));
        }
        conds.push(format!("({})", parts.join(" OR ")));
    }
    if !f.merchants.is_empty() {
        let mut parts = vec![];
        for m in &f.merchants {
            parts.push("lower(merchant) LIKE ? ESCAPE '\\'".to_string());
            params.push(Param::Text(like_pattern(m)));
        }
        conds.push(format!("({})", parts.join(" OR ")));
    }
    if !f.accounts.is_empty() {
        conds.push(in_list("account", &f.accounts, &mut params));
    }
    if let Some(t) = f.text.as_deref().filter(|t| !t.trim().is_empty()) {
        conds.push("(lower(description) LIKE ? ESCAPE '\\' OR lower(memo) LIKE ? ESCAPE '\\' OR lower(merchant) LIKE ? ESCAPE '\\')".into());
        let p = like_pattern(t);
        params.extend([Param::Text(p.clone()), Param::Text(p.clone()), Param::Text(p)]);
    }
    let scale = 10f64.powi(minor_digits as i32);
    if let Some(min) = f.min_amount.filter(|m| m.is_finite() && *m >= 0.0) {
        conds.push("abs(amount_base) >= ?".into());
        params.push(Param::Int((min * scale).round() as i64));
    }
    if let Some(max) = f.max_amount.filter(|m| m.is_finite() && *m >= 0.0) {
        conds.push("abs(amount_base) <= ?".into());
        params.push(Param::Int((max * scale).round() as i64));
    }
    (conds.join("\n   AND "), params)
}

fn like_pattern(s: &str) -> String {
    let trimmed = s.trim();
    let mut out = String::with_capacity(trimmed.len() + 4);
    out.push('%');
    for ch in trimmed.chars() {
        for lc in ch.to_lowercase() {
            match lc {
                '\\' | '%' | '_' => {
                    out.push('\\');
                    out.push(lc);
                }
                _ => out.push(lc),
            }
        }
    }
    out.push('%');
    out
}

pub fn compile(plan: &Plan, minor_digits: u32) -> Vec<CompiledQuery> {
    let mut out = vec![];
    for period in &plan.periods {
        let (wh, params) = where_clause(plan, period, minor_digits);
        let limit = plan.limit.unwrap_or(50).clamp(1, 500) as i64;
        let (sql, sql_params) = match (plan.measure, plan.group_by) {
            (Measure::Transactions, _) => (String::new(), vec![]),
            (m, Some(g)) => {
                let key = match g {
                    GroupBy::Category => "COALESCE(category, 'Uncategorized')",
                    GroupBy::Merchant => "merchant",
                    GroupBy::Month => "month",
                    GroupBy::Account => "account",
                };
                let order = if g == GroupBy::Month { "key ASC" } else { "value DESC" };
                let mut p = params.clone();
                p.push(Param::Int(if g == GroupBy::Month { 500 } else { limit }));
                (
                    format!(
                        "SELECT {key} AS key, {} AS value, COUNT(*) AS n\n  FROM qa_transactions\n WHERE {wh}\n GROUP BY key\n ORDER BY {order}\n LIMIT ?",
                        value_expr(m)
                    ),
                    p,
                )
            }
            (m, None) => (
                format!(
                    "SELECT {} AS value, COUNT(*) AS n, SUM(CASE WHEN amount_base IS NULL THEN 1 ELSE 0 END) AS unconverted\n  FROM qa_transactions\n WHERE {wh}",
                    value_expr(m)
                ),
                params.clone(),
            ),
        };
        let order = match (plan.measure, plan.sort) {
            (_, Sort::DateDesc) => "date DESC, id DESC",
            (Measure::Income, Sort::AmountDesc) => "amount_base DESC",
            (_, Sort::AmountDesc) => "amount_base ASC",
            (_, Sort::AmountAsc) => "abs(amount_base) ASC",
        };
        let row_limit = if plan.measure == Measure::Transactions { limit } else { 200 };
        let mut rp = params.clone();
        rp.push(Param::Int(row_limit));
        let rows_sql = format!(
            "SELECT id, date, merchant, COALESCE(category, 'Uncategorized') AS category, amount, currency, amount_base, account\n  FROM qa_transactions\n WHERE {wh}\n ORDER BY {order}\n LIMIT ?"
        );
        out.push(CompiledQuery { period: period.clone(), sql, params: sql_params, rows_sql, rows_params: rp });
    }
    out
}
