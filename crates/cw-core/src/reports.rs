//! Reports: spending by category, merchant and time; cash flow; trends. All amounts are in the
//! base currency (`amount_base`); transactions without an exchange rate are counted in
//! `unconverted` so the UI can say so.

use std::collections::{BTreeMap, HashMap};

use chrono::NaiveDate;
use serde::Serialize;

use crate::book::Book;
use crate::model::*;

/// A date range, inclusive on both ends.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub struct Range {
    pub start: NaiveDate,
    pub end: NaiveDate,
}

impl Range {
    pub fn new(start: NaiveDate, end: NaiveDate) -> Range {
        Range { start: start.min(end), end: start.max(end) }
    }
    pub fn month(m: Month) -> Range {
        Range::new(m.first_day(), m.last_day())
    }
    /// `n` whole months ending with `last`.
    pub fn months(last: Month, n: i32) -> Range {
        Range::new(last.add(-(n - 1)).first_day(), last.last_day())
    }
    pub fn contains(&self, d: NaiveDate) -> bool {
        d >= self.start && d <= self.end
    }
    pub fn month_list(&self) -> Vec<Month> {
        let mut out = vec![];
        let mut m = Month::of(self.start);
        while m.first_day() <= self.end {
            out.push(m);
            m = m.next();
        }
        out
    }
}

/// One categorised piece of money: a whole transaction, or one split line of it.
#[derive(Clone, Copy, Debug)]
pub struct Line<'a> {
    pub txn: &'a Transaction,
    pub category_id: Option<Id>,
    /// Signed, account currency.
    pub amount: i64,
    /// Signed, base currency.
    pub amount_base: Option<i64>,
}

/// Every line in `range` that isn't a transfer.
pub fn lines<'a>(book: &'a Book, range: Range) -> impl Iterator<Item = Line<'a>> + 'a {
    book.txns.iter().filter(move |t| range.contains(t.date) && !t.is_transfer()).flat_map(|t| {
        let v: Vec<Line<'a>> = if t.splits.is_empty() {
            vec![Line { txn: t, category_id: t.category_id, amount: t.amount, amount_base: t.amount_base }]
        } else {
            t.splits
                .iter()
                .map(|s| Line {
                    txn: t,
                    category_id: s.category_id,
                    amount: s.amount,
                    amount_base: match (t.amount_base, t.amount) {
                        (Some(b), a) if a != 0 => Some(((s.amount as f64) * (b as f64) / (a as f64)).round() as i64),
                        _ => None,
                    },
                })
                .collect()
        };
        v.into_iter()
    })
}

fn is_income_cat(book: &Book, id: Option<Id>) -> bool {
    id.and_then(|i| book.category(i)).is_some_and(|c| c.is_income)
}

/// Spending: money out in non-income categories (uncategorised included), net of refunds.
/// Returns positive numbers for net spending.
#[derive(Clone, Debug, Default, Serialize)]
pub struct Totals {
    pub income: i64,
    pub spending: i64,
    /// `income - spending`.
    pub net: i64,
    /// Lines without an exchange rate, left out of every total.
    pub unconverted: usize,
}

pub fn totals(book: &Book, range: Range) -> Totals {
    let mut t = Totals::default();
    for l in lines(book, range) {
        let Some(b) = l.amount_base else {
            t.unconverted += 1;
            continue;
        };
        if is_income_cat(book, l.category_id) {
            t.income += b;
        } else if l.category_id.is_none() && b > 0 {
            // Uncategorised money in counts as income, not negative spending.
            t.income += b;
        } else {
            t.spending -= b;
        }
    }
    t.net = t.income - t.spending;
    t
}

#[derive(Clone, Debug, Serialize)]
pub struct CategoryAmount {
    pub category_id: Option<Id>,
    pub name: String,
    pub group: String,
    /// Positive = net spending.
    pub amount: i64,
    pub count: usize,
}

pub fn spending_by_category(book: &Book, range: Range) -> Vec<CategoryAmount> {
    let mut sums: HashMap<Option<Id>, (i64, usize)> = HashMap::new();
    for l in lines(book, range) {
        if is_income_cat(book, l.category_id) {
            continue;
        }
        let Some(b) = l.amount_base else { continue };
        if l.category_id.is_none() && b > 0 {
            continue;
        }
        let e = sums.entry(l.category_id).or_default();
        e.0 -= b;
        e.1 += 1;
    }
    let mut out: Vec<CategoryAmount> = sums
        .into_iter()
        .filter(|(_, (a, _))| *a != 0)
        .map(|(id, (amount, count))| {
            let cat = id.and_then(|i| book.category(i));
            CategoryAmount {
                category_id: id,
                name: cat.map(|c| c.name.clone()).unwrap_or_else(|| "Uncategorized".into()),
                group: cat.and_then(|c| book.group(c.group_id)).map(|g| g.name.clone()).unwrap_or_default(),
                amount,
                count,
            }
        })
        .collect();
    out.sort_by(|a, b| b.amount.cmp(&a.amount).then(a.name.cmp(&b.name)));
    out
}

#[derive(Clone, Debug, Serialize)]
pub struct MerchantAmount {
    pub payee_id: Option<Id>,
    pub name: String,
    pub amount: i64,
    pub count: usize,
}

pub fn spending_by_merchant(book: &Book, range: Range, limit: usize) -> Vec<MerchantAmount> {
    let mut sums: HashMap<String, (Option<Id>, i64, usize)> = HashMap::new();
    for l in lines(book, range) {
        if is_income_cat(book, l.category_id) {
            continue;
        }
        let Some(b) = l.amount_base else { continue };
        if l.category_id.is_none() && b > 0 {
            continue;
        }
        let name = book.payee_name(l.txn).to_string();
        let e = sums.entry(name.to_lowercase()).or_insert((l.txn.payee_id, 0, 0));
        e.1 -= b;
        e.2 += 1;
    }
    let mut out: Vec<MerchantAmount> = sums
        .into_values()
        .filter(|(_, a, _)| *a > 0)
        .map(|(pid, amount, count)| {
            let name = pid.and_then(|p| book.payee(p)).map(|p| p.name.clone()).unwrap_or_default();
            MerchantAmount { payee_id: pid, name, amount, count }
        })
        .collect();
    // Names for raw payees without a payee row.
    for m in out.iter_mut().filter(|m| m.name.is_empty()) {
        m.name = "Unknown".into();
    }
    out.sort_by(|a, b| b.amount.cmp(&a.amount).then(a.name.cmp(&b.name)));
    out.truncate(limit);
    out
}

#[derive(Clone, Debug, Serialize)]
pub struct MonthFlow {
    pub month: Month,
    pub income: i64,
    pub spending: i64,
    pub net: i64,
}

pub fn cash_flow(book: &Book, last: Month, months: i32) -> Vec<MonthFlow> {
    (0..months)
        .rev()
        .map(|i| {
            let m = last.add(-i);
            let t = totals(book, Range::month(m));
            MonthFlow { month: m, income: t.income, spending: t.spending, net: t.net }
        })
        .collect()
}

/// Monthly spending for one category (or all spending with `None`), oldest first.
pub fn spending_series(book: &Book, last: Month, months: i32, category: Option<Option<Id>>) -> Vec<(Month, i64)> {
    let range = Range::months(last, months);
    let mut by_month: BTreeMap<Month, i64> = range.month_list().into_iter().map(|m| (m, 0)).collect();
    for l in lines(book, range) {
        if is_income_cat(book, l.category_id) {
            continue;
        }
        if let Some(c) = category
            && l.category_id != c
        {
            continue;
        }
        let Some(b) = l.amount_base else { continue };
        if l.category_id.is_none() && b > 0 {
            continue;
        }
        *by_month.entry(Month::of(l.txn.date)).or_default() -= b;
    }
    by_month.into_iter().collect()
}

#[derive(Clone, Debug, Serialize)]
pub struct Trend {
    pub category_id: Option<Id>,
    pub name: String,
    pub this_month: i64,
    /// Average of the previous `window` months.
    pub average: i64,
    /// `this_month - average`.
    pub change: i64,
    /// Percent change vs the average (0 when the average is 0).
    pub change_pct: f64,
}

/// Categories whose spending in `month` differs most from their recent average.
pub fn trends(book: &Book, month: Month, window: i32) -> Vec<Trend> {
    let now = spending_by_category(book, Range::month(month));
    let before = spending_by_category(book, Range::new(month.add(-window).first_day(), month.prev().last_day()));
    let mut avg: HashMap<Option<Id>, i64> = HashMap::new();
    for c in &before {
        avg.insert(c.category_id, c.amount / window as i64);
    }
    let mut seen = std::collections::HashSet::new();
    let mut out = vec![];
    for c in &now {
        seen.insert(c.category_id);
        let a = avg.get(&c.category_id).copied().unwrap_or(0);
        out.push(Trend {
            category_id: c.category_id,
            name: c.name.clone(),
            this_month: c.amount,
            average: a,
            change: c.amount - a,
            change_pct: if a != 0 { (c.amount - a) as f64 * 100.0 / a as f64 } else { 0.0 },
        });
    }
    for c in &before {
        if !seen.contains(&c.category_id) {
            let a = c.amount / window as i64;
            out.push(Trend {
                category_id: c.category_id,
                name: c.name.clone(),
                this_month: 0,
                average: a,
                change: -a,
                change_pct: -100.0,
            });
        }
    }
    out.sort_by(|a, b| b.change.abs().cmp(&a.change.abs()));
    out
}

/// The largest single spending transactions in `range`.
pub fn largest(book: &Book, range: Range, limit: usize) -> Vec<&Transaction> {
    let mut v: Vec<&Transaction> = book
        .txns
        .iter()
        .filter(|t| range.contains(t.date) && !t.is_transfer() && t.amount < 0 && !is_income_cat(book, t.category_id))
        .collect();
    v.sort_by_key(|t| t.amount_base.unwrap_or(0));
    v.truncate(limit);
    v
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sample;

    #[test]
    fn sample_book_reports_add_up() {
        let book = sample::build(sample::SampleOptions::default());
        let m = Month::of(sample::SAMPLE_TODAY).prev();
        let r = Range::month(m);
        let t = totals(&book, r);
        assert!(t.income > 0, "{t:?}");
        assert!(t.spending > 0, "{t:?}");
        let by_cat = spending_by_category(&book, r);
        let sum: i64 = by_cat.iter().map(|c| c.amount).sum();
        // Category totals sum to total spending (uncategorised money-in is income).
        assert_eq!(sum, t.spending);
        let flow = cash_flow(&book, m, 6);
        assert_eq!(flow.len(), 6);
        assert_eq!(flow.last().unwrap().spending, t.spending);
        let series = spending_series(&book, m, 6, None);
        assert_eq!(series.last().unwrap().1, t.spending);
        assert!(!spending_by_merchant(&book, r, 10).is_empty());
        assert!(!trends(&book, m, 3).is_empty());
    }
}
