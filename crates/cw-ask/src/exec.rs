//! Run a plan on the read-only connection and build the answer.

use chrono::NaiveDate;
use rusqlite::{Connection, ToSql, params_from_iter};

use crate::answer::{Answer, AnswerRow, PeriodValue, TxnRow, headline};
use crate::compile::{CompiledQuery, Param, compile};
use crate::parse::Context;
use crate::{Measure, Plan};

#[derive(Debug, thiserror::Error)]
pub enum AskError {
    #[error("The question needs at least one time period.")]
    NoPeriod,
    #[error("Couldn't run the query: {0}")]
    Sql(String),
}

impl ToSql for Param {
    fn to_sql(&self, assign: rusqlite::types::Assign<'_>) -> rusqlite::Result<()> {
        match self {
            Param::Text(t) => t.as_str().to_sql(assign),
            Param::Int(i) => i.to_sql(assign),
        }
    }
}

fn truncate_utf8(s: &mut String, max_bytes: usize) {
    if s.len() > max_bytes {
        s.truncate(s.floor_char_boundary(max_bytes));
    }
}

/// Months covered by a period (at least 1), for per-month averages.
fn months_in(start: NaiveDate, end: NaiveDate) -> i64 {
    let days = (end - start).num_days() + 1;
    ((days as f64 / 30.44).round() as i64).max(1)
}

/// Check a plan from the model against the ledger: names must exist (matched case-insensitively,
/// unknown ones dropped with a note), periods must be sane, limits bounded.
pub fn validate(mut plan: Plan, ctx: &Context) -> (Plan, Vec<String>) {
    let mut notes = vec![];
    fn fix(list: &mut Vec<String>, known: &[String], what: &str, notes: &mut Vec<String>) {
        let mut out = vec![];
        for item in list.drain(..) {
            let trimmed = item.trim();
            let found = known.iter().find(|k| k.eq_ignore_ascii_case(trimmed)).or_else(|| {
                let l = trimmed.to_lowercase();
                if l.len() < 3 {
                    return None;
                }
                known.iter().find(|k| {
                    let kl = k.to_lowercase();
                    kl.contains(&l) || l.contains(&kl)
                })
            });
            match found {
                Some(k) if !out.contains(k) => out.push(k.clone()),
                Some(_) => {}
                None => notes.push(format!("There's no {what} called “{item}”, so I left it out.")),
            }
        }
        *list = out;
    }
    fix(&mut plan.filters.categories, &ctx.categories, "category", &mut notes);
    fix(&mut plan.filters.groups, &ctx.groups, "category group", &mut notes);
    fix(&mut plan.filters.merchants, &ctx.merchants, "merchant", &mut notes);
    fix(&mut plan.filters.accounts, &ctx.accounts, "account", &mut notes);
    let lo = NaiveDate::from_ymd_opt(1990, 1, 1).expect("date");
    let hi = ctx.today + chrono::Duration::days(366);
    plan.periods.retain(|p| p.start <= p.end && p.start >= lo && p.end <= hi);
    plan.periods.truncate(3);
    for p in &mut plan.periods {
        if p.label.trim().is_empty() {
            p.label = format!("{} – {}", p.start.format("%b %-d, %Y"), p.end.format("%b %-d, %Y"));
        }
        truncate_utf8(&mut p.label, 60);
    }
    if let Some(l) = plan.limit {
        plan.limit = Some(l.clamp(1, 100));
    }
    if let Some(t) = &mut plan.filters.text {
        truncate_utf8(t, 80);
    }
    (plan, notes)
}

/// Run `plan` on a read-only connection (see `cw_core::Db::open_read_only`).
pub fn run(
    conn: &Connection,
    question: &str,
    plan: &Plan,
    currency: &str,
    interpreted_by: &str,
    notes: Vec<String>,
) -> Result<Answer, AskError> {
    if plan.periods.is_empty() {
        return Err(AskError::NoPeriod);
    }
    let digits = cw_core::money::minor_digits(currency);
    let queries = compile(plan, digits);
    let mut values = Vec::with_capacity(queries.len());
    let mut rows = vec![];
    let mut transactions = vec![];
    let mut sql_shown = Vec::with_capacity(queries.len() * 2);
    for q in &queries {
        let CompiledQuery { period, sql, params, rows_sql, rows_params } = q;
        if !sql.is_empty() {
            sql_shown.push(CompiledQuery::display_sql(sql, params));
            let mut st = conn.prepare_cached(sql).map_err(|e| AskError::Sql(e.to_string()))?;
            if plan.group_by.is_some() {
                let mut total = 0i64;
                let mut count = 0i64;
                let it = st
                    .query_map(params_from_iter(params.iter()), |r| {
                        Ok(AnswerRow {
                            period: period.label.clone(),
                            key: r.get::<_, Option<String>>(0)?.unwrap_or_default(),
                            value: r.get(1)?,
                            count: r.get(2)?,
                        })
                    })
                    .map_err(|e| AskError::Sql(e.to_string()))?;
                for row in it {
                    let row = row.map_err(|e| AskError::Sql(e.to_string()))?;
                    total += row.value;
                    count += row.count;
                    rows.push(row);
                }
                values.push(PeriodValue { label: period.label.clone(), value: total, count, unconverted: 0 });
            } else {
                let (mut value, count, unconverted): (i64, i64, i64) = st
                    .query_row(params_from_iter(params.iter()), |r| {
                        Ok((r.get(0)?, r.get(1)?, r.get::<_, Option<i64>>(2)?.unwrap_or(0)))
                    })
                    .map_err(|e| AskError::Sql(e.to_string()))?;
                if plan.measure == Measure::AveragePerMonth {
                    value /= months_in(period.start, period.end);
                }
                values.push(PeriodValue { label: period.label.clone(), value, count, unconverted });
            }
        }
        sql_shown.push(CompiledQuery::display_sql(rows_sql, rows_params));
        let mut st = conn.prepare_cached(rows_sql).map_err(|e| AskError::Sql(e.to_string()))?;
        let it = st
            .query_map(params_from_iter(rows_params.iter()), |r| {
                Ok(TxnRow {
                    id: r.get(0)?,
                    date: NaiveDate::parse_from_str(&r.get::<_, String>(1)?, "%Y-%m-%d").unwrap_or(NaiveDate::MIN),
                    merchant: r.get::<_, Option<String>>(2)?.unwrap_or_default(),
                    category: r.get(3)?,
                    amount: r.get(4)?,
                    currency: r.get(5)?,
                    amount_base: r.get(6)?,
                    account: r.get(7)?,
                    period: period.label.clone(),
                })
            })
            .map_err(|e| AskError::Sql(e.to_string()))?;
        for row in it {
            transactions.push(row.map_err(|e| AskError::Sql(e.to_string()))?);
        }
    }
    let txn_count = if plan.measure == Measure::Transactions { transactions.len() } else { 0 };
    let (head, details) = headline(plan, &values, &rows, txn_count, currency);
    Ok(Answer {
        question: question.to_string(),
        plan: plan.clone(),
        interpreted_by: interpreted_by.to_string(),
        headline: head,
        details,
        values,
        rows,
        transactions,
        sql: sql_shown,
        notes,
        currency: currency.to_string(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::parse::parse;
    use cw_core::{Db, DbKey, Month, reports, sample};

    fn setup() -> (tempfile::TempDir, std::path::PathBuf, DbKey, cw_core::Book) {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("ledger.db");
        let key = DbKey::random();
        let mut db = Db::open(&path, &key).unwrap();
        let mut book = cw_core::Book::default();
        let cs = sample::changes(sample::SampleOptions::default());
        book.apply_changes(&cs);
        let extra = sample::finish(&mut book, sample::SAMPLE_TODAY);
        db.persist(&cs).unwrap();
        db.persist(&extra).unwrap();
        (dir, path, key, book)
    }

    #[test]
    fn answers_match_the_reports_and_show_their_work() {
        let (_dir, path, key, book) = setup();
        let conn = Db::open_read_only(&path, &key).unwrap();
        let ctx = Context::from_book(&book, sample::SAMPLE_TODAY);
        let p = parse("What did I spend on groceries in October vs September?", &ctx);
        let a = run(&conn, "q", &p.plan, "USD", "Built-in parser", p.notes).unwrap();
        // The same numbers the Reports screen computes in memory.
        let groceries = book.category_named("Groceries").unwrap().id;
        for (i, m) in [Month::new(2026, 10), Month::new(2026, 9)].iter().enumerate() {
            let expected = reports::spending_by_category(&book, reports::Range::month(*m))
                .into_iter()
                .find(|c| c.category_id == Some(groceries))
                .map(|c| c.amount)
                .unwrap();
            assert_eq!(a.values[i].value, expected, "{}", a.values[i].label);
        }
        assert!(a.headline.starts_with("You spent $"), "{}", a.headline);
        assert!(a.headline.contains("Groceries in October 2026"), "{}", a.headline);
        assert_eq!(a.details.len(), 1, "{:?}", a.details);
        assert!(!a.transactions.is_empty());
        assert!(a.transactions.iter().all(|t| t.category == "Groceries"));
        assert!(
            a.sql
                .iter()
                .any(|s| s.contains("qa_transactions") && s.contains("'groceries'") || s.contains("'Groceries'"))
        );
    }

    #[test]
    fn totals_and_groups_agree_with_reports() {
        let (_dir, path, key, book) = setup();
        let conn = Db::open_read_only(&path, &key).unwrap();
        let ctx = Context::from_book(&book, sample::SAMPLE_TODAY);
        let oct = reports::Range::month(Month::new(2026, 10));
        let t = reports::totals(&book, oct);

        let p = parse("how much did I spend in october 2026", &ctx);
        let a = run(&conn, "q", &p.plan, "USD", "x", vec![]).unwrap();
        assert_eq!(a.values[0].value, t.spending);
        let p = parse("income in october 2026", &ctx);
        let a = run(&conn, "q", &p.plan, "USD", "x", vec![]).unwrap();
        assert_eq!(a.values[0].value, t.income);
        let p = parse("how much did I save in october 2026", &ctx);
        let a = run(&conn, "q", &p.plan, "USD", "x", vec![]).unwrap();
        assert_eq!(a.values[0].value, t.net);

        let p = parse("spending by category in october 2026", &ctx);
        let a = run(&conn, "q", &p.plan, "USD", "x", vec![]).unwrap();
        let by_cat = reports::spending_by_category(&book, oct);
        assert_eq!(a.rows[0].key, by_cat[0].name);
        assert_eq!(a.rows[0].value, by_cat[0].amount);

        let p = parse("top 3 merchants in october 2026", &ctx);
        let a = run(&conn, "q", &p.plan, "USD", "x", vec![]).unwrap();
        assert_eq!(a.rows.len(), 3);
        assert!(a.headline.starts_with("Your top merchant"), "{}", a.headline);

        let p = parse("show my 5 biggest purchases in october 2026", &ctx);
        let a = run(&conn, "q", &p.plan, "USD", "x", vec![]).unwrap();
        assert_eq!(a.transactions.len(), 5);
        assert!(a.transactions.windows(2).all(|w| w[0].amount_base <= w[1].amount_base));

        let p = parse("spending by month this year", &ctx);
        let a = run(&conn, "q", &p.plan, "USD", "x", vec![]).unwrap();
        assert_eq!(a.rows.len(), 11);
    }

    #[test]
    fn the_connection_cannot_write_or_read_other_tables() {
        let (_dir, path, key, _book) = setup();
        let conn = Db::open_read_only(&path, &key).unwrap();
        for sql in [
            "DELETE FROM transactions",
            "UPDATE transactions SET amount = 0",
            "INSERT INTO meta (key, value) VALUES ('x', 'y')",
            "DROP TABLE transactions",
            "PRAGMA query_only = OFF",
            "ATTACH DATABASE '/tmp/x.db' AS x",
            "SELECT * FROM transactions",
            "SELECT * FROM meta",
            "SELECT load_extension('x')",
            "SELECT sqlite_version()",
        ] {
            let r = conn.execute_batch(sql);
            assert!(r.is_err(), "{sql} should fail");
        }
        // The views it may read still work.
        let n: i64 = conn.query_row("SELECT count(*) FROM qa_transactions", [], |r| r.get(0)).unwrap();
        assert!(n > 500);
    }

    #[test]
    fn validation_drops_unknown_names() {
        let (_dir, _path, _key, book) = setup();
        let ctx = Context::from_book(&book, sample::SAMPLE_TODAY);
        let mut plan = parse("groceries in october", &ctx).plan;
        plan.filters.categories = vec!["GROCERIES".into(), "Yachts".into()];
        plan.limit = Some(10_000);
        let (plan, notes) = validate(plan, &ctx);
        assert_eq!(plan.filters.categories, vec!["Groceries"]);
        assert_eq!(plan.limit, Some(100));
        assert!(notes[0].contains("Yachts"));
    }

    #[test]
    fn validate_truncates_multibyte_utf8_without_panicking() {
        let (_dir, _path, _key, book) = setup();
        let ctx = Context::from_book(&book, sample::SAMPLE_TODAY);
        let mut plan = parse("groceries in october", &ctx).plan;
        // Put a 3-byte en-dash directly across byte 60 and a 4-byte emoji across byte 80.
        plan.periods[0].label = format!("{}–end", "a".repeat(59));
        plan.filters.text = Some(format!("{}💸end", "b".repeat(78)));
        let (plan, _) = validate(plan, &ctx);
        assert!(plan.periods[0].label.len() <= 60);
        assert_eq!(plan.periods[0].label, "a".repeat(59));
        let text = plan.filters.text.unwrap();
        assert!(text.len() <= 80);
        assert_eq!(text, "b".repeat(78));
    }
}
