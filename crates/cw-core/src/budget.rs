//! Budgets. Two modes:
//!
//! - **Monthly**: a spending limit per category per month. `remaining = budgeted - spent`.
//! - **Envelope** (zero-based): every unit of income gets assigned to a category. A category's
//!   `available` carries over month to month: `available = max(previous, 0) + assigned + activity`.
//!   Overspending (negative available at month end) comes out of the next month's money left to
//!   assign. `left_to_assign = income so far - assigned so far - overspending in earlier months`.

use std::collections::HashMap;

use serde::Serialize;

use crate::book::Book;
use crate::model::*;
use crate::reports::{Range, lines};

#[derive(Clone, Debug, Serialize)]
pub struct BudgetRow {
    pub category_id: Id,
    pub name: String,
    pub group_id: Id,
    /// Monthly: the limit. Envelope: assigned this month.
    pub budgeted: i64,
    /// Net spending this month (positive = spent).
    pub spent: i64,
    /// Monthly: `budgeted - spent`. Envelope: available (with carry-over).
    pub remaining: i64,
    /// Envelope: what carried in from last month.
    pub carried: i64,
}

impl BudgetRow {
    /// 0.0 = nothing spent; 1.0 = all of it; above 1.0 = over.
    pub fn progress(&self) -> f64 {
        let base = self.budgeted + self.carried;
        if base <= 0 { if self.spent > 0 { 1.5 } else { 0.0 } } else { self.spent as f64 / base as f64 }
    }
    pub fn is_over(&self) -> bool {
        self.remaining < 0
    }
}

#[derive(Clone, Debug, Serialize)]
pub struct BudgetGroupRows {
    pub group_id: Id,
    pub name: String,
    pub rows: Vec<BudgetRow>,
    pub budgeted: i64,
    pub spent: i64,
    pub remaining: i64,
}

#[derive(Clone, Debug, Serialize)]
pub struct BudgetMonth {
    pub month: Month,
    pub mode: BudgetMode,
    pub groups: Vec<BudgetGroupRows>,
    pub income: i64,
    pub budgeted: i64,
    pub spent: i64,
    /// Envelope only: money not yet given a job (negative = over-assigned).
    pub left_to_assign: i64,
    /// Envelope only: overspending from last month that reduced this month's money.
    pub overspent_last_month: i64,
}

/// Single-pass activity per (month, category) and monthly income, both in base currency (on-budget accounts only).
fn activity_and_income(book: &Book, range: Range) -> (HashMap<(Month, Id), i64>, HashMap<Month, i64>) {
    let mut act = HashMap::new();
    let mut inc = HashMap::new();
    for l in lines(book, range) {
        let (Some(c), Some(b)) = (l.category_id, l.amount_base) else { continue };
        if !l.txn.account_id_on_budget(book) {
            continue;
        }
        let m = Month::of(l.txn.date);
        *act.entry((m, c)).or_insert(0) += b;
        if book.category(c).is_some_and(|cat| cat.is_income) {
            *inc.entry(m).or_insert(0) += b;
        }
    }
    (act, inc)
}

impl Transaction {
    fn account_id_on_budget(&self, book: &Book) -> bool {
        book.account(self.account_id).is_none_or(|a| a.on_budget)
    }
}

/// The earliest month the budget has to look at (O(1) on sorted `txns` and `BTreeMap` `budgets`).
fn first_month(book: &Book, month: Month) -> Month {
    let first_txn = book.txns.last().map(|t| Month::of(t.date)).unwrap_or(month);
    let first_budget = book.budgets.keys().next().map(|(m, _)| *m).unwrap_or(month);
    first_txn.min(first_budget).min(month)
}

pub fn month(book: &Book, month: Month) -> BudgetMonth {
    let mode = book.budget_mode();
    let start = match mode {
        BudgetMode::Monthly => month,
        BudgetMode::Envelope => first_month(book, month),
    };
    let range = Range::new(start.first_day(), month.last_day());
    let (act, income) = activity_and_income(book, range);

    // Pre-group non-income categories by group_id to avoid repeated O(G * C) scans.
    let mut by_group: HashMap<Id, Vec<&Category>> = HashMap::new();
    for c in &book.categories {
        if !c.is_income {
            by_group.entry(c.group_id).or_default().push(c);
        }
    }

    // Envelope carry-over, month by month.
    let mut available: HashMap<Id, i64> = HashMap::new();
    let mut carried_in: HashMap<Id, i64> = HashMap::new();
    let mut tba: i64 = 0;
    let mut overspent_prev: i64 = 0;
    let mut overspent_last_month = 0;
    if mode == BudgetMode::Envelope {
        let cats: Vec<&Category> =
            book.groups.iter().flat_map(|g| by_group.get(&g.id).into_iter().flat_map(|v| v.iter().copied())).collect();
        let mut m = start;
        loop {
            tba += income.get(&m).copied().unwrap_or(0);
            tba -= overspent_prev;
            if m == month {
                overspent_last_month = overspent_prev;
            }
            let mut overspent_now = 0;
            for c in &cats {
                let carry = available.get(&c.id).copied().unwrap_or(0).max(0);
                let assigned = book.budgets.get(&(m, c.id)).copied().unwrap_or(0);
                tba -= assigned;
                let a = carry + assigned + act.get(&(m, c.id)).copied().unwrap_or(0);
                if m == month {
                    carried_in.insert(c.id, carry);
                }
                if a < 0 {
                    overspent_now += -a;
                }
                available.insert(c.id, a);
            }
            if m == month {
                break;
            }
            overspent_prev = overspent_now;
            m = m.next();
        }
    }

    let mut groups = Vec::with_capacity(book.groups.len());
    let mut totals = (0i64, 0i64);
    for g in book.groups.iter().filter(|g| !g.is_income && !g.hidden) {
        let Some(group_cats) = by_group.get(&g.id) else { continue };
        let mut rows = Vec::with_capacity(group_cats.len());
        let (mut b, mut s, mut r) = (0i64, 0i64, 0i64);
        for c in group_cats.iter().filter(|c| !c.hidden) {
            let budgeted = book.budgets.get(&(month, c.id)).copied().unwrap_or(0);
            let spent = -act.get(&(month, c.id)).copied().unwrap_or(0);
            let (remaining, carried) = match mode {
                BudgetMode::Monthly => (budgeted - spent, 0),
                BudgetMode::Envelope => {
                    (available.get(&c.id).copied().unwrap_or(0), carried_in.get(&c.id).copied().unwrap_or(0))
                }
            };
            b += budgeted;
            s += spent;
            r += remaining;
            rows.push(BudgetRow {
                category_id: c.id,
                name: c.name.clone(),
                group_id: g.id,
                budgeted,
                spent,
                remaining,
                carried,
            });
        }
        if rows.is_empty() {
            continue;
        }
        totals.0 += b;
        totals.1 += s;
        groups.push(BudgetGroupRows {
            group_id: g.id,
            name: g.name.clone(),
            rows,
            budgeted: b,
            spent: s,
            remaining: r,
        });
    }

    BudgetMonth {
        month,
        mode,
        groups,
        income: income.get(&month).copied().unwrap_or(0),
        budgeted: totals.0,
        spent: totals.1,
        left_to_assign: if mode == BudgetMode::Envelope { tba } else { 0 },
        overspent_last_month,
    }
}

/// A starting budget for `month`: each category's average spending over the previous three
/// months, rounded up to a whole unit (for "Fill from history").
pub fn suggest(book: &Book, month: Month) -> Vec<(Id, i64)> {
    let range = Range::new(month.add(-3).first_day(), month.prev().last_day());
    let mut sums: HashMap<Id, i64> = HashMap::new();
    for l in lines(book, range) {
        let (Some(c), Some(b)) = (l.category_id, l.amount_base) else { continue };
        if !l.txn.account_id_on_budget(book) {
            continue;
        }
        *sums.entry(c).or_default() -= b;
    }
    let unit = 10i64.pow(crate::money::minor_digits(book.base_currency()));
    let mut out: Vec<(Id, i64)> = sums
        .into_iter()
        .filter(|(c, s)| *s > 0 && book.category(*c).is_some_and(|c| !c.is_income))
        .map(|(c, s)| {
            let avg = s / 3;
            (c, ((avg + unit - 1) / unit) * unit)
        })
        .collect();
    out.sort();
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::command::{Command, NewAccount, NewTxn};
    use crate::defaults::new_book;
    use chrono::NaiveDate;

    fn d(m: u32, day: u32) -> NaiveDate {
        NaiveDate::from_ymd_opt(2026, m, day).unwrap()
    }

    fn setup() -> (Book, Id, Id, Id) {
        let mut b = new_book("USD", "2026-01-01");
        b.apply(Command::AddAccount(NewAccount {
            name: "Checking".into(),
            kind: AccountKind::Checking,
            currency: "USD".into(),
            institution: None,
            number_masked: None,
            opening_balance: 0,
            opening_date: None,
            on_budget: true,
        }))
        .unwrap();
        let acct = b.accounts[0].id;
        let groceries = b.category_named("Groceries").unwrap().id;
        let paycheck = b.category_named("Paycheck").unwrap().id;
        (b, acct, groceries, paycheck)
    }

    fn add(b: &mut Book, acct: Id, date: NaiveDate, amount: i64, cat: Id) {
        b.apply(Command::AddTxn(NewTxn {
            account_id: acct,
            date,
            amount,
            payee: "x".into(),
            memo: String::new(),
            category_id: Some(cat),
        }))
        .unwrap();
    }

    #[test]
    fn monthly_mode_tracks_limits() {
        let (mut b, acct, groceries, _) = setup();
        b.apply(Command::SetBudget { month: Month::new(2026, 3), category_id: groceries, amount: Some(40_000) })
            .unwrap();
        add(&mut b, acct, d(3, 2), -12_000, groceries);
        add(&mut b, acct, d(3, 20), -33_000, groceries);
        add(&mut b, acct, d(3, 21), 2_000, groceries); // a refund
        let m = month(&b, Month::new(2026, 3));
        let row = m.groups.iter().flat_map(|g| &g.rows).find(|r| r.category_id == groceries).unwrap();
        assert_eq!(row.budgeted, 40_000);
        assert_eq!(row.spent, 43_000);
        assert_eq!(row.remaining, -3_000);
        assert!(row.is_over());
    }

    #[test]
    fn envelope_mode_carries_over_and_charges_overspending_to_next_month() {
        let (mut b, acct, groceries, paycheck) = setup();
        b.apply(Command::SetBudgetMode(BudgetMode::Envelope)).unwrap();
        add(&mut b, acct, d(1, 1), 300_000, paycheck);
        b.apply(Command::SetBudget { month: Month::new(2026, 1), category_id: groceries, amount: Some(50_000) })
            .unwrap();
        add(&mut b, acct, d(1, 10), -30_000, groceries);

        let jan = month(&b, Month::new(2026, 1));
        assert_eq!(jan.left_to_assign, 250_000);
        let row = |m: &BudgetMonth| {
            m.groups.iter().flat_map(|g| &g.rows).find(|r| r.category_id == groceries).unwrap().clone()
        };
        assert_eq!(row(&jan).remaining, 20_000);

        // February: nothing assigned, 20k carried, 35k spent -> 15k overspent.
        add(&mut b, acct, d(2, 5), -35_000, groceries);
        let feb = month(&b, Month::new(2026, 2));
        assert_eq!(row(&feb).carried, 20_000);
        assert_eq!(row(&feb).remaining, -15_000);
        assert_eq!(feb.left_to_assign, 250_000);

        // March: the overspending comes out of money to assign; the category starts at 0.
        let mar = month(&b, Month::new(2026, 3));
        assert_eq!(mar.overspent_last_month, 15_000);
        assert_eq!(mar.left_to_assign, 235_000);
        assert_eq!(row(&mar).carried, 0);
    }
}
