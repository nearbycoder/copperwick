//! Net worth: assets minus liabilities, month by month, in the base currency.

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

pub fn balances(book: &Book, on: NaiveDate) -> Vec<AccountBalance> {
    book.accounts
        .iter()
        .filter(|a| !a.closed)
        .map(|a| {
            let bal = book.balance_on(a.id, on);
            // Manual liabilities are entered as positive amounts owed.
            let signed = if a.kind == AccountKind::Liability { -bal.abs() } else { bal };
            let base = book
                .rate_on(&a.currency, on)
                .map(|r| crate::money::convert(signed, &a.currency, book.base_currency(), r));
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

/// Month-end net worth for `months` months ending with `last` (the last point uses `today`).
pub fn series(book: &Book, last: Month, months: i32, today: NaiveDate) -> Vec<NetWorthPoint> {
    (0..months)
        .rev()
        .map(|i| {
            let m = last.add(-i);
            let on = if i == 0 { today.min(m.last_day()) } else { m.last_day() };
            point(book, m, on)
        })
        .collect()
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
