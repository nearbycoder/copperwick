//! Recurring bills: find payees charged on a steady rhythm, predict the next date, and list
//! what's coming up.

use std::collections::HashMap;

use chrono::{Datelike, Duration, NaiveDate};

use crate::book::{Book, Change, ChangeSet, Table};
use crate::model::*;

fn add_cadence(d: NaiveDate, cadence: Cadence) -> NaiveDate {
    match cadence {
        Cadence::Weekly => d + Duration::days(7),
        Cadence::Biweekly => d + Duration::days(14),
        Cadence::Monthly => add_months(d, 1),
        Cadence::Quarterly => add_months(d, 3),
        Cadence::Yearly => add_months(d, 12),
    }
}

fn add_months(d: NaiveDate, n: i32) -> NaiveDate {
    let m = Month::of(d).add(n);
    let last = m.last_day().day();
    NaiveDate::from_ymd_opt(m.year, m.month, d.day().min(last)).unwrap_or(m.last_day())
}

fn classify(interval: f64) -> Option<Cadence> {
    match interval {
        x if (5.5..=8.5).contains(&x) => Some(Cadence::Weekly),
        x if (12.5..=16.5).contains(&x) => Some(Cadence::Biweekly),
        x if (26.0..=35.0).contains(&x) => Some(Cadence::Monthly),
        x if (84.0..=98.0).contains(&x) => Some(Cadence::Quarterly),
        x if (350.0..=380.0).contains(&x) => Some(Cadence::Yearly),
        _ => None,
    }
}

fn median(v: &mut [f64]) -> f64 {
    v.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    let n = v.len();
    if n == 0 {
        0.0
    } else if n % 2 == 1 {
        v[n / 2]
    } else {
        (v[n / 2 - 1] + v[n / 2]) / 2.0
    }
}

/// A detected series (not yet saved).
#[derive(Clone, Debug, PartialEq)]
pub struct Detected {
    pub name: String,
    pub payee_id: Option<Id>,
    pub account_id: Id,
    pub category_id: Option<Id>,
    pub amount: i64,
    pub currency: String,
    pub cadence: Cadence,
    pub last_date: NaiveDate,
    pub next_date: NaiveDate,
    pub occurrences: usize,
}

/// Look at the last 13 months of money going out and find steady series.
pub fn detect(book: &Book, today: NaiveDate) -> Vec<Detected> {
    let since = today - Duration::days(400);
    let mut groups: HashMap<(String, Id), Vec<&Transaction>> = HashMap::new();
    // `txns_in_range` is newest-first; pushing gives descending date order.
    for t in book.txns_in_range(since, today) {
        if t.amount >= 0 || t.is_transfer() {
            continue;
        }
        let key = book.payee_name(t).to_lowercase();
        groups.entry((key, t.account_id)).or_default().push(t);
    }
    let mut out = vec![];
    for ((_, account_id), mut ts) in groups {
        if ts.len() < 3 {
            continue;
        }
        ts.reverse(); // ascending by date in O(k)
        // Amounts must be steady: within 15% (or one unit) of the median.
        let mut amounts: Vec<f64> = ts.iter().map(|t| t.amount as f64).collect();
        let med_amount = median(&mut amounts);
        let tol = (med_amount.abs() * 0.15).max(100.0);
        let steady: Vec<&Transaction> =
            ts.iter().copied().filter(|t| ((t.amount as f64) - med_amount).abs() <= tol).collect();
        if steady.len() < 3 || steady.len() * 10 < ts.len() * 7 {
            continue;
        }
        let mut gaps: Vec<f64> =
            steady.windows(2).map(|w| (w[1].date - w[0].date).num_days() as f64).filter(|g| *g > 0.0).collect();
        if gaps.len() < 2 {
            continue;
        }
        let med_gap = median(&mut gaps);
        let Some(cadence) = classify(med_gap) else { continue };
        let fitting = gaps.iter().filter(|g| classify(**g) == Some(cadence)).count();
        if fitting * 10 < gaps.len() * 7 {
            continue;
        }
        let last = steady.last().expect("non-empty");
        // Stopped: nothing for more than two cycles.
        if (today - last.date).num_days() > cadence.days() * 2 + 5 {
            continue;
        }
        let next = advance_to_at_least(add_cadence(last.date, cadence), today, cadence);
        out.push(Detected {
            name: book.payee_name(last).to_string(),
            payee_id: last.payee_id,
            account_id,
            category_id: last.category_id,
            amount: med_amount.round() as i64,
            currency: book.account_currency(account_id).to_string(),
            cadence,
            last_date: last.date,
            next_date: next,
            occurrences: steady.len(),
        });
    }
    out.sort_by(|a, b| a.next_date.cmp(&b.next_date).then(a.name.cmp(&b.name)));
    out
}

/// Merge detected series into the saved list: new ones are added, known ones get fresh dates and
/// amounts, and the person's choices (ignored, reminders off) are kept.
pub fn refresh(book: &Book, today: NaiveDate) -> ChangeSet {
    let mut cs = ChangeSet::default();
    let mut next_id = book.next_id(Table::Recurring);
    for d in detect(book, today) {
        let existing = book.recurring.iter().find(|r| {
            r.account_id == Some(d.account_id)
                && (r.payee_id.is_some() && r.payee_id == d.payee_id || r.name.eq_ignore_ascii_case(&d.name))
        });
        match existing {
            Some(r) => {
                let updated = Recurring {
                    amount: if r.detected { d.amount } else { r.amount },
                    cadence: if r.detected { d.cadence } else { r.cadence },
                    next_date: d.next_date,
                    category_id: r.category_id.or(d.category_id),
                    status: if r.status == RecurringStatus::Ended { RecurringStatus::Active } else { r.status },
                    ..r.clone()
                };
                if &updated != r {
                    cs.push(Change::Recurring(updated));
                }
            }
            None => {
                cs.push(Change::Recurring(Recurring {
                    id: next_id,
                    name: d.name,
                    payee_id: d.payee_id,
                    account_id: Some(d.account_id),
                    category_id: d.category_id,
                    amount: d.amount,
                    currency: d.currency,
                    cadence: d.cadence,
                    next_date: d.next_date,
                    status: RecurringStatus::Active,
                    detected: true,
                    remind: true,
                }));
                next_id += 1;
            }
        }
    }
    // Saved detected series that have stopped.
    for r in book.recurring.iter().filter(|r| r.detected && r.status == RecurringStatus::Active) {
        if (r.next_date - today).num_days() < -(r.cadence.days() + 7) {
            cs.push(Change::Recurring(Recurring { status: RecurringStatus::Ended, ..r.clone() }));
        }
    }
    cs
}

fn advance_to_at_least(mut d: NaiveDate, target: NaiveDate, cadence: Cadence) -> NaiveDate {
    if d >= target {
        return d;
    }
    match cadence {
        Cadence::Weekly | Cadence::Biweekly => {
            let step = cadence.days();
            let diff = (target - d).num_days();
            let skips = (diff + step - 1) / step;
            d + Duration::days(skips * step)
        }
        Cadence::Monthly | Cadence::Quarterly | Cadence::Yearly => {
            let step_months: i32 = match cadence {
                Cadence::Monthly => 1,
                Cadence::Quarterly => 3,
                Cadence::Yearly => 12,
                _ => unreachable!(),
            };
            let month_diff = (target.year() - d.year()) * 12 + (target.month() as i32 - d.month() as i32);
            if month_diff > step_months {
                // Step in chunks of `step_months`, stopping just before `target`'s month so
                // clamping behavior on month-end dates matches iterative stepping.
                let jumps = (month_diff - 1) / step_months;
                if jumps > 0 {
                    // Notice: once a month-end date clamps (e.g., Jan 31 -> Feb 28), subsequent
                    // `add_months(d, 1)` stays on day 28. Perform the first step individually if
                    // day > 28, then jump directly.
                    if d.day() > 28 {
                        d = add_months(d, step_months);
                        if d >= target {
                            return d;
                        }
                    }
                    let rem = (target.year() - d.year()) * 12 + (target.month() as i32 - d.month() as i32);
                    let more = (rem - 1).max(0) / step_months;
                    if more > 0 {
                        d = add_months(d, more * step_months);
                    }
                }
            }
            while d < target {
                d = add_cadence(d, cadence);
            }
            d
        }
    }
}

/// Active bills due from `today` through `today + days`, soonest first, with each due date.
pub fn upcoming(book: &Book, today: NaiveDate, days: i64) -> Vec<(NaiveDate, &Recurring)> {
    if days < 0 {
        return vec![];
    }
    let until = today + Duration::days(days);
    let mut out = vec![];
    for r in book.recurring.iter().filter(|r| r.status == RecurringStatus::Active) {
        let mut d = advance_to_at_least(r.next_date, today, r.cadence);
        while d <= until {
            out.push((d, r));
            d = add_cadence(d, r.cadence);
        }
    }
    out.sort_by(|a, b| a.0.cmp(&b.0).then(a.1.name.cmp(&b.1.name)));
    out
}

/// What the active bills cost per month on average (base currency where convertible).
pub fn monthly_cost(book: &Book, today: NaiveDate) -> i64 {
    book.recurring
        .iter()
        .filter(|r| r.status == RecurringStatus::Active)
        .map(|r| {
            let per_month = r.amount as f64 * 30.44 / r.cadence.days() as f64;
            let rate = book.rate_on(&r.currency, today).unwrap_or(1.0);
            crate::money::convert(per_month.round() as i64, &r.currency, book.base_currency(), rate)
        })
        .sum::<i64>()
        .abs()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sample;

    #[test]
    fn finds_the_sample_households_bills() {
        let book = sample::build(sample::SampleOptions::default());
        let found = detect(&book, sample::SAMPLE_TODAY);
        let names: Vec<&str> = found.iter().map(|d| d.name.as_str()).collect();
        for expected in ["Northgate Property Mgmt", "Streamly", "Tunewave", "Brightline Energy"] {
            assert!(names.contains(&expected), "{expected} missing from {names:?}");
        }
        let rent = found.iter().find(|d| d.name == "Northgate Property Mgmt").unwrap();
        assert_eq!(rent.cadence, Cadence::Monthly);
        assert!(rent.next_date >= sample::SAMPLE_TODAY);
        // Groceries are frequent but irregular in amount: not a bill.
        assert!(!names.iter().any(|n| n.contains("Market")), "{names:?}");
    }

    #[test]
    fn month_arithmetic_clamps_to_month_end() {
        let d = NaiveDate::from_ymd_opt(2026, 1, 31).unwrap();
        assert_eq!(add_months(d, 1), NaiveDate::from_ymd_opt(2026, 2, 28).unwrap());
    }
}
