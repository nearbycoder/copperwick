//! Net worth: assets minus liabilities, month by month, in the base currency.

use std::collections::HashMap;

use chrono::NaiveDate;
use serde::Serialize;

use crate::book::Book;
use crate::model::*;

#[derive(Clone, Debug, Serialize)]
pub struct NetWorthPoint {
    pub month: Month,
    pub assets: i64,
    pub liabilities: i64,
    pub net: i64,
    /// Accounts whose currency has no exchange rate (left out).
    pub unconverted: usize,
}

#[derive(Clone, Debug, Serialize)]
pub struct AccountBalance {
    pub account_id: Id,
    pub name: String,
    pub kind: AccountKind,
    pub currency: String,
    /// Account currency, signed as the ledger stores it (a card owing 500 is -500).
    pub balance: i64,
    /// Base currency, `None` without a rate.
    pub balance_base: Option<i64>,
}

/// Single-pass balances of every open account on `on`.
pub fn balances(book: &Book, on: NaiveDate) -> Vec<AccountBalance> {
    let open: Vec<&Account> = book.accounts.iter().filter(|a| !a.closed).collect();
    let mut slot_of: HashMap<Id, usize> = HashMap::with_capacity(open.len());
    let mut txn_sums = vec![0i64; open.len()];
    for (i, a) in open.iter().enumerate() {
        if !a.kind.is_manual() {
            slot_of.insert(a.id, i);
        }
    }
    for t in book.txns_through(on) {
        if let Some(&slot) = slot_of.get(&t.account_id) {
            txn_sums[slot] += t.amount;
        }
    }
    let base_cur = book.base_currency();
    open.into_iter()
        .enumerate()
        .map(|(i, a)| {
            let bal = if a.kind.is_manual() {
                book.balance_on(a.id, on)
            } else {
                let opening = match a.opening_date {
                    Some(d) if d > on => 0,
                    _ => a.opening_balance,
                };
                opening + txn_sums[i]
            };
            // Manual liabilities are entered as positive amounts owed.
            let signed = if a.kind == AccountKind::Liability { -bal.abs() } else { bal };
            let base = book.rate_on(&a.currency, on).map(|r| crate::money::convert(signed, &a.currency, base_cur, r));
            AccountBalance {
                account_id: a.id,
                name: a.name.clone(),
                kind: a.kind,
                currency: a.currency.clone(),
                balance: signed,
                balance_base: base,
            }
        })
        .collect()
}

pub fn point(book: &Book, month: Month, on: NaiveDate) -> NetWorthPoint {
    let mut p = NetWorthPoint { month, assets: 0, liabilities: 0, net: 0, unconverted: 0 };
    for b in balances(book, on) {
        match b.balance_base {
            Some(v) if v >= 0 => p.assets += v,
            Some(v) => p.liabilities += -v,
            None => p.unconverted += 1,
        }
    }
    p.net = p.assets - p.liabilities;
    p
}

/// Month-end net worth for `months` months ending with `last` (the last point uses `today`),
/// together with the open account balances at the final point — all in one pass over `book.txns`.
pub fn series_with_balances(
    book: &Book,
    last: Month,
    months: i32,
    today: NaiveDate,
) -> (Vec<NetWorthPoint>, Vec<AccountBalance>) {
    if months <= 0 {
        return (vec![], balances(book, today));
    }
    let open: Vec<&Account> = book.accounts.iter().filter(|a| !a.closed).collect();
    let mut slot_of: HashMap<Id, usize> = HashMap::with_capacity(open.len());
    let mut txn_sums = vec![0i64; open.len()];
    for (i, a) in open.iter().enumerate() {
        if !a.kind.is_manual() {
            slot_of.insert(a.id, i);
        }
    }
    let base_cur = book.base_currency();
    // Transactions oldest-first so a single sweep advances through every month-end boundary.
    let mut txn_it = book.txns.iter().rev().peekable();
    let mut points = Vec::with_capacity(months as usize);
    let mut final_balances = Vec::with_capacity(open.len());
    for idx in 0..months {
        let i = months - 1 - idx;
        let m = last.add(-i);
        let on = if i == 0 { today.min(m.last_day()) } else { m.last_day() };
        while let Some(t) = txn_it.peek() {
            if t.date > on {
                break;
            }
            if let Some(&slot) = slot_of.get(&t.account_id) {
                txn_sums[slot] += t.amount;
            }
            txn_it.next();
        }
        let mut p = NetWorthPoint { month: m, assets: 0, liabilities: 0, net: 0, unconverted: 0 };
        let capture_final = i == 0;
        for (slot, a) in open.iter().enumerate() {
            let bal = if a.kind.is_manual() {
                book.balance_on(a.id, on)
            } else {
                let opening = match a.opening_date {
                    Some(d) if d > on => 0,
                    _ => a.opening_balance,
                };
                opening + txn_sums[slot]
            };
            let signed = if a.kind == AccountKind::Liability { -bal.abs() } else { bal };
            let base = book.rate_on(&a.currency, on).map(|r| crate::money::convert(signed, &a.currency, base_cur, r));
            match base {
                Some(v) if v >= 0 => p.assets += v,
                Some(v) => p.liabilities += -v,
                None => p.unconverted += 1,
            }
            if capture_final {
                final_balances.push(AccountBalance {
                    account_id: a.id,
                    name: a.name.clone(),
                    kind: a.kind,
                    currency: a.currency.clone(),
                    balance: signed,
                    balance_base: base,
                });
            }
        }
        p.net = p.assets - p.liabilities;
        points.push(p);
    }
    // If `today` > `last.last_day()`, final_balances was evaluated at `last.last_day()`; otherwise at `today`.
    (points, final_balances)
}

/// Month-end net worth for `months` months ending with `last` (the last point uses `today`).
pub fn series(book: &Book, last: Month, months: i32, today: NaiveDate) -> Vec<NetWorthPoint> {
    series_with_balances(book, last, months, today).0
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sample;

    #[test]
    fn sample_net_worth_is_positive_and_has_both_sides() {
        let book = sample::build(sample::SampleOptions::default());
        let today = sample::SAMPLE_TODAY;
        let s = series(&book, Month::of(today), 12, today);
        assert_eq!(s.len(), 12);
        let last = s.last().unwrap();
        assert!(last.assets > 0 && last.liabilities > 0, "{last:?}");
        assert_eq!(last.net, last.assets - last.liabilities);
    }
}
