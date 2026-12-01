//! `Book`: everything in the ledger, in memory, for the UI to read without touching the disk.
//!
//! The UI applies a [`crate::Command`] to its `Book` (instant), gets back the
//! [`ChangeSet`] to persist on the database worker, and an undo `ChangeSet`.

use std::collections::{BTreeMap, HashMap};

use chrono::NaiveDate;
use serde::{Deserialize, Serialize};

use crate::model::*;

/// One entity's new state, or its removal.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum Change {
    Account(Account),
    AccountDeleted(Id),
    Group(CategoryGroup),
    GroupDeleted(Id),
    Category(Category),
    CategoryDeleted(Id),
    Payee(Payee),
    PayeeDeleted(Id),
    Txn(Box<Transaction>),
    TxnDeleted(Id),
    Rule(Rule),
    RuleDeleted(Id),
    Budget { month: Month, category_id: Id, amount: Option<i64> },
    Goal(Goal),
    GoalDeleted(Id),
    Recurring(Recurring),
    RecurringDeleted(Id),
    Rate(Rate),
    RateDeleted { currency: String, date: NaiveDate },
    Valuation(Valuation),
    ValuationDeleted(Id),
    Import(ImportRecord),
    ImportDeleted(Id),
    Meta { key: String, value: Option<String> },
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct ChangeSet(pub Vec<Change>);

impl ChangeSet {
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }
    pub fn len(&self) -> usize {
        self.0.len()
    }
    pub fn push(&mut self, c: Change) {
        self.0.push(c);
    }
    pub fn extend(&mut self, other: ChangeSet) {
        self.0.extend(other.0);
    }
}

#[derive(Clone, Debug, Default)]
pub struct Book {
    pub accounts: Vec<Account>,
    pub groups: Vec<CategoryGroup>,
    pub categories: Vec<Category>,
    pub payees: Vec<Payee>,
    /// Newest first: `(date desc, id desc)`.
    pub txns: Vec<Transaction>,
    pub rules: Vec<Rule>,
    pub budgets: BTreeMap<(Month, Id), i64>,
    pub goals: Vec<Goal>,
    pub recurring: Vec<Recurring>,
    pub rates: Vec<Rate>,
    pub valuations: Vec<Valuation>,
    pub imports: Vec<ImportRecord>,
    pub meta: BTreeMap<String, String>,
    /// Bumped on every change; caches of derived data key off it.
    pub version: u64,
    txn_index: HashMap<Id, usize>,
    payee_by_name: HashMap<String, Id>,
}

pub const META_BASE_CURRENCY: &str = "base_currency";
pub const META_BUDGET_MODE: &str = "budget_mode";
pub const META_SAMPLE: &str = "sample_data";
pub const META_CREATED: &str = "created_at";
/// A copy of the trial clock (JSON), so deleting `license.json` doesn't restart the trial.
pub const META_TRIAL: &str = "trial_clock";

impl Book {
    pub fn base_currency(&self) -> &str {
        self.meta.get(META_BASE_CURRENCY).map(String::as_str).unwrap_or("USD")
    }

    pub fn budget_mode(&self) -> BudgetMode {
        match self.meta.get(META_BUDGET_MODE).map(String::as_str) {
            Some("envelope") => BudgetMode::Envelope,
            _ => BudgetMode::Monthly,
        }
    }

    pub fn is_sample(&self) -> bool {
        self.meta.get(META_SAMPLE).is_some_and(|v| v == "1")
    }

    /// Rebuild lookup indices after bulk loading.
    pub fn reindex(&mut self) {
        self.txns.sort_by(|a, b| b.date.cmp(&a.date).then(b.id.cmp(&a.id)));
        self.txn_index = self.txns.iter().enumerate().map(|(i, t)| (t.id, i)).collect();
        self.payee_by_name = self.payees.iter().map(|p| (p.name.to_lowercase(), p.id)).collect();
        self.accounts.sort_by(|a, b| a.sort.cmp(&b.sort).then(a.id.cmp(&b.id)));
        self.groups.sort_by(|a, b| a.sort.cmp(&b.sort).then(a.id.cmp(&b.id)));
        self.categories.sort_by(|a, b| a.sort.cmp(&b.sort).then(a.id.cmp(&b.id)));
        self.rules.sort_by(|a, b| b.priority.cmp(&a.priority).then(a.id.cmp(&b.id)));
        self.rates.sort_by(|a, b| a.currency.cmp(&b.currency).then(a.date.cmp(&b.date)));
        self.valuations.sort_by(|a, b| a.account_id.cmp(&b.account_id).then(a.date.cmp(&b.date)));
        self.version += 1;
    }

    pub fn account(&self, id: Id) -> Option<&Account> {
        self.accounts.iter().find(|a| a.id == id)
    }
    pub fn category(&self, id: Id) -> Option<&Category> {
        self.categories.iter().find(|c| c.id == id)
    }
    pub fn group(&self, id: Id) -> Option<&CategoryGroup> {
        self.groups.iter().find(|g| g.id == id)
    }
    pub fn payee(&self, id: Id) -> Option<&Payee> {
        self.payees.iter().find(|p| p.id == id)
    }
    pub fn txn(&self, id: Id) -> Option<&Transaction> {
        self.txn_index.get(&id).and_then(|&i| self.txns.get(i))
    }
    pub fn payee_named(&self, name: &str) -> Option<Id> {
        self.payee_by_name.get(&name.trim().to_lowercase()).copied()
    }
    pub fn category_named(&self, name: &str) -> Option<&Category> {
        let n = name.trim();
        self.categories.iter().find(|c| c.name.eq_ignore_ascii_case(n))
    }
    pub fn category_name(&self, id: Option<Id>) -> &str {
        id.and_then(|i| self.category(i)).map(|c| c.name.as_str()).unwrap_or("Uncategorized")
    }
    pub fn payee_name<'a>(&'a self, t: &'a Transaction) -> &'a str {
        t.payee_id.and_then(|i| self.payee(i)).map(|p| p.name.as_str()).unwrap_or(t.raw_payee.as_str())
    }
    pub fn account_currency(&self, account_id: Id) -> &str {
        self.account(account_id).map(|a| a.currency.as_str()).unwrap_or("USD")
    }

    /// Categories in display order: by group order, then category order.
    pub fn categories_ordered(&self) -> Vec<&Category> {
        let mut out: Vec<&Category> = Vec::with_capacity(self.categories.len());
        for g in &self.groups {
            out.extend(self.categories.iter().filter(|c| c.group_id == g.id));
        }
        out
    }

    pub fn expense_categories(&self) -> Vec<&Category> {
        self.categories_ordered().into_iter().filter(|c| !c.is_income && !c.hidden).collect()
    }

    /// The next free id for a table (ids are allocated here so the UI can apply changes first).
    pub fn next_id(&self, table: Table) -> Id {
        let max = match table {
            Table::Account => self.accounts.iter().map(|x| x.id).max(),
            Table::Group => self.groups.iter().map(|x| x.id).max(),
            Table::Category => self.categories.iter().map(|x| x.id).max(),
            Table::Payee => self.payees.iter().map(|x| x.id).max(),
            Table::Txn => self.txns.iter().map(|x| x.id).max(),
            Table::Rule => self.rules.iter().map(|x| x.id).max(),
            Table::Goal => self.goals.iter().map(|x| x.id).max(),
            Table::Recurring => self.recurring.iter().map(|x| x.id).max(),
            Table::Valuation => self.valuations.iter().map(|x| x.id).max(),
            Table::Import => self.imports.iter().map(|x| x.id).max(),
            Table::Transfer => self.txns.iter().filter_map(|x| x.transfer_id).max(),
        };
        max.unwrap_or(0) + 1
    }

    /// The exchange rate for `currency` into the base currency on `date`: the latest rate on or
    /// before the date, else the earliest one after it. `Some(1.0)` for the base currency.
    pub fn rate_on(&self, currency: &str, date: NaiveDate) -> Option<f64> {
        if currency.eq_ignore_ascii_case(self.base_currency()) {
            return Some(1.0);
        }
        let mut best: Option<&Rate> = None;
        let mut first_after: Option<&Rate> = None;
        for r in self.rates.iter().filter(|r| r.currency.eq_ignore_ascii_case(currency)) {
            if r.date <= date {
                if best.is_none_or(|b| r.date > b.date) {
                    best = Some(r);
                }
            } else if first_after.is_none_or(|b| r.date < b.date) {
                first_after = Some(r);
            }
        }
        best.or(first_after).map(|r| r.rate)
    }

    /// Compute `amount_base` for a transaction in `account_id`'s currency.
    pub fn base_amount(&self, account_id: Id, date: NaiveDate, amount: i64) -> Option<i64> {
        let cur = self.account_currency(account_id).to_string();
        let base = self.base_currency().to_string();
        self.rate_on(&cur, date).map(|r| crate::money::convert(amount, &cur, &base, r))
    }

    /// Set or remove entities as a [`ChangeSet`] says (used for loading, persisting and undo).
    pub fn apply_changes(&mut self, changes: &ChangeSet) {
        fn upsert<T: Clone>(v: &mut Vec<T>, item: &T, id: impl Fn(&T) -> Id) {
            let key = id(item);
            match v.iter_mut().find(|x| id(x) == key) {
                Some(slot) => *slot = item.clone(),
                None => v.push(item.clone()),
            }
        }
        let mut txns_changed = false;
        for c in &changes.0 {
            match c {
                Change::Account(a) => upsert(&mut self.accounts, a, |x| x.id),
                Change::AccountDeleted(id) => self.accounts.retain(|x| x.id != *id),
                Change::Group(g) => upsert(&mut self.groups, g, |x| x.id),
                Change::GroupDeleted(id) => self.groups.retain(|x| x.id != *id),
                Change::Category(cat) => upsert(&mut self.categories, cat, |x| x.id),
                Change::CategoryDeleted(id) => self.categories.retain(|x| x.id != *id),
                Change::Payee(p) => upsert(&mut self.payees, p, |x| x.id),
                Change::PayeeDeleted(id) => self.payees.retain(|x| x.id != *id),
                Change::Txn(t) => {
                    txns_changed = true;
                    match self.txn_index.get(&t.id) {
                        Some(&i) if self.txns.get(i).is_some_and(|x| x.id == t.id) => self.txns[i] = (**t).clone(),
                        _ => {
                            self.txns.push((**t).clone());
                            self.txn_index.insert(t.id, self.txns.len() - 1);
                        }
                    }
                }
                Change::TxnDeleted(id) => {
                    txns_changed = true;
                    self.txns.retain(|x| x.id != *id);
                    self.txn_index.remove(id);
                }
                Change::Rule(r) => upsert(&mut self.rules, r, |x| x.id),
                Change::RuleDeleted(id) => self.rules.retain(|x| x.id != *id),
                Change::Budget { month, category_id, amount } => match amount {
                    Some(a) => {
                        self.budgets.insert((*month, *category_id), *a);
                    }
                    None => {
                        self.budgets.remove(&(*month, *category_id));
                    }
                },
                Change::Goal(g) => upsert(&mut self.goals, g, |x| x.id),
                Change::GoalDeleted(id) => self.goals.retain(|x| x.id != *id),
                Change::Recurring(r) => upsert(&mut self.recurring, r, |x| x.id),
                Change::RecurringDeleted(id) => self.recurring.retain(|x| x.id != *id),
                Change::Rate(r) => {
                    self.rates.retain(|x| !(x.currency == r.currency && x.date == r.date));
                    self.rates.push(r.clone());
                }
                Change::RateDeleted { currency, date } => {
                    self.rates.retain(|x| !(&x.currency == currency && &x.date == date))
                }
                Change::Valuation(v) => upsert(&mut self.valuations, v, |x| x.id),
                Change::ValuationDeleted(id) => self.valuations.retain(|x| x.id != *id),
                Change::Import(i) => upsert(&mut self.imports, i, |x| x.id),
                Change::ImportDeleted(id) => self.imports.retain(|x| x.id != *id),
                Change::Meta { key, value } => match value {
                    Some(v) => {
                        self.meta.insert(key.clone(), v.clone());
                    }
                    None => {
                        self.meta.remove(key);
                    }
                },
            }
        }
        let _ = txns_changed;
        self.reindex();
    }

    /// The state an entity had before `changes`, for undo.
    pub fn inverse_of(&self, changes: &ChangeSet) -> ChangeSet {
        let mut inv = ChangeSet::default();
        for c in changes.0.iter().rev() {
            let back = match c {
                Change::Account(a) => {
                    self.account(a.id).cloned().map(Change::Account).unwrap_or(Change::AccountDeleted(a.id))
                }
                Change::AccountDeleted(id) => match self.account(*id) {
                    Some(a) => Change::Account(a.clone()),
                    None => continue,
                },
                Change::Group(g) => self.group(g.id).cloned().map(Change::Group).unwrap_or(Change::GroupDeleted(g.id)),
                Change::GroupDeleted(id) => match self.group(*id) {
                    Some(g) => Change::Group(g.clone()),
                    None => continue,
                },
                Change::Category(cat) => {
                    self.category(cat.id).cloned().map(Change::Category).unwrap_or(Change::CategoryDeleted(cat.id))
                }
                Change::CategoryDeleted(id) => match self.category(*id) {
                    Some(c) => Change::Category(c.clone()),
                    None => continue,
                },
                Change::Payee(p) => self.payee(p.id).cloned().map(Change::Payee).unwrap_or(Change::PayeeDeleted(p.id)),
                Change::PayeeDeleted(id) => match self.payee(*id) {
                    Some(p) => Change::Payee(p.clone()),
                    None => continue,
                },
                Change::Txn(t) => {
                    self.txn(t.id).cloned().map(|x| Change::Txn(Box::new(x))).unwrap_or(Change::TxnDeleted(t.id))
                }
                Change::TxnDeleted(id) => match self.txn(*id) {
                    Some(t) => Change::Txn(Box::new(t.clone())),
                    None => continue,
                },
                Change::Rule(r) => self
                    .rules
                    .iter()
                    .find(|x| x.id == r.id)
                    .cloned()
                    .map(Change::Rule)
                    .unwrap_or(Change::RuleDeleted(r.id)),
                Change::RuleDeleted(id) => match self.rules.iter().find(|x| x.id == *id) {
                    Some(r) => Change::Rule(r.clone()),
                    None => continue,
                },
                Change::Budget { month, category_id, .. } => Change::Budget {
                    month: *month,
                    category_id: *category_id,
                    amount: self.budgets.get(&(*month, *category_id)).copied(),
                },
                Change::Goal(g) => self
                    .goals
                    .iter()
                    .find(|x| x.id == g.id)
                    .cloned()
                    .map(Change::Goal)
                    .unwrap_or(Change::GoalDeleted(g.id)),
                Change::GoalDeleted(id) => match self.goals.iter().find(|x| x.id == *id) {
                    Some(g) => Change::Goal(g.clone()),
                    None => continue,
                },
                Change::Recurring(r) => self
                    .recurring
                    .iter()
                    .find(|x| x.id == r.id)
                    .cloned()
                    .map(Change::Recurring)
                    .unwrap_or(Change::RecurringDeleted(r.id)),
                Change::RecurringDeleted(id) => match self.recurring.iter().find(|x| x.id == *id) {
                    Some(r) => Change::Recurring(r.clone()),
                    None => continue,
                },
                Change::Rate(r) => match self.rates.iter().find(|x| x.currency == r.currency && x.date == r.date) {
                    Some(old) => Change::Rate(old.clone()),
                    None => Change::RateDeleted { currency: r.currency.clone(), date: r.date },
                },
                Change::RateDeleted { currency, date } => {
                    match self.rates.iter().find(|x| &x.currency == currency && &x.date == date) {
                        Some(old) => Change::Rate(old.clone()),
                        None => continue,
                    }
                }
                Change::Valuation(v) => self
                    .valuations
                    .iter()
                    .find(|x| x.id == v.id)
                    .cloned()
                    .map(Change::Valuation)
                    .unwrap_or(Change::ValuationDeleted(v.id)),
                Change::ValuationDeleted(id) => match self.valuations.iter().find(|x| x.id == *id) {
                    Some(v) => Change::Valuation(v.clone()),
                    None => continue,
                },
                Change::Import(i) => self
                    .imports
                    .iter()
                    .find(|x| x.id == i.id)
                    .cloned()
                    .map(Change::Import)
                    .unwrap_or(Change::ImportDeleted(i.id)),
                Change::ImportDeleted(id) => match self.imports.iter().find(|x| x.id == *id) {
                    Some(i) => Change::Import(i.clone()),
                    None => continue,
                },
                Change::Meta { key, .. } => Change::Meta { key: key.clone(), value: self.meta.get(key).cloned() },
            };
            inv.push(back);
        }
        inv
    }

    /// Balance of an account on `date` (inclusive) in its own currency: opening balance plus
    /// transactions, or the latest valuation for manual accounts.
    pub fn balance_on(&self, account_id: Id, date: NaiveDate) -> i64 {
        let Some(acct) = self.account(account_id) else { return 0 };
        if acct.kind.is_manual() {
            return self
                .valuations
                .iter()
                .filter(|v| v.account_id == account_id && v.date <= date)
                .max_by_key(|v| v.date)
                .map(|v| v.value)
                .unwrap_or(acct.opening_balance);
        }
        let opening = match acct.opening_date {
            Some(d) if d > date => 0,
            _ => acct.opening_balance,
        };
        opening
            + self.txns.iter().filter(|t| t.account_id == account_id && t.date <= date).map(|t| t.amount).sum::<i64>()
    }

    pub fn balance(&self, account_id: Id) -> i64 {
        self.balance_on(account_id, NaiveDate::MAX)
    }

    pub fn uncategorized_count(&self) -> usize {
        self.txns.iter().filter(|t| t.category_id.is_none() && !t.is_transfer() && !t.is_split()).count()
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Table {
    Account,
    Group,
    Category,
    Payee,
    Txn,
    Rule,
    Goal,
    Recurring,
    Valuation,
    Import,
    Transfer,
}
