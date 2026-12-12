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
    account_index: HashMap<Id, usize>,
    group_index: HashMap<Id, usize>,
    category_index: HashMap<Id, usize>,
    payee_index: HashMap<Id, usize>,
    txn_index: HashMap<Id, usize>,
    payee_by_name: HashMap<String, Id>,
    max_ids: [Id; 11],
}

pub const META_BASE_CURRENCY: &str = "base_currency";
pub const META_BUDGET_MODE: &str = "budget_mode";
pub const META_SAMPLE: &str = "sample_data";
pub const META_CREATED: &str = "created_at";

/// Exchange rate lookup against a `(currency, date)`-sorted rate slice.
pub(crate) fn rate_in_slice(rates: &[Rate], base: &str, currency: &str, date: NaiveDate) -> Option<f64> {
    if currency.eq_ignore_ascii_case(base) {
        return Some(1.0);
    }
    let start = rates.partition_point(|r| r.currency.as_str() < currency);
    if start < rates.len() && rates[start].currency == currency {
        let end = start + rates[start..].partition_point(|r| r.currency == currency);
        let sub = &rates[start..end];
        let pos = sub.partition_point(|r| r.date <= date);
        return if pos > 0 { Some(sub[pos - 1].rate) } else { sub.first().map(|r| r.rate) };
    }
    let mut best: Option<&Rate> = None;
    let mut first_after: Option<&Rate> = None;
    for r in rates.iter().filter(|r| r.currency.eq_ignore_ascii_case(currency)) {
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

    fn rebuild_account_index(&mut self) {
        self.accounts.sort_by(|a, b| a.sort.cmp(&b.sort).then(a.id.cmp(&b.id)));
        self.account_index.clear();
        self.account_index.reserve(self.accounts.len());
        let mut max_id = 0;
        for (i, a) in self.accounts.iter().enumerate() {
            self.account_index.insert(a.id, i);
            max_id = max_id.max(a.id);
        }
        self.max_ids[Table::Account as usize] = max_id;
    }

    fn rebuild_group_index(&mut self) {
        self.groups.sort_by(|a, b| a.sort.cmp(&b.sort).then(a.id.cmp(&b.id)));
        self.group_index.clear();
        self.group_index.reserve(self.groups.len());
        let mut max_id = 0;
        for (i, g) in self.groups.iter().enumerate() {
            self.group_index.insert(g.id, i);
            max_id = max_id.max(g.id);
        }
        self.max_ids[Table::Group as usize] = max_id;
    }

    fn rebuild_category_index(&mut self) {
        self.categories.sort_by(|a, b| a.sort.cmp(&b.sort).then(a.id.cmp(&b.id)));
        self.category_index.clear();
        self.category_index.reserve(self.categories.len());
        let mut max_id = 0;
        for (i, c) in self.categories.iter().enumerate() {
            self.category_index.insert(c.id, i);
            max_id = max_id.max(c.id);
        }
        self.max_ids[Table::Category as usize] = max_id;
    }

    fn rebuild_payee_index(&mut self) {
        self.payee_index.clear();
        self.payee_index.reserve(self.payees.len());
        self.payee_by_name.clear();
        self.payee_by_name.reserve(self.payees.len());
        let mut max_id = 0;
        for (i, p) in self.payees.iter().enumerate() {
            self.payee_index.insert(p.id, i);
            self.payee_by_name.insert(p.name.to_lowercase(), p.id);
            max_id = max_id.max(p.id);
        }
        self.max_ids[Table::Payee as usize] = max_id;
    }

    fn rebuild_txn_index(&mut self) {
        self.txns.sort_by(|a, b| b.date.cmp(&a.date).then(b.id.cmp(&a.id)));
        self.txn_index.clear();
        self.txn_index.reserve(self.txns.len());
        let mut max_txn = 0;
        let mut max_transfer = 0;
        for (i, t) in self.txns.iter().enumerate() {
            self.txn_index.insert(t.id, i);
            max_txn = max_txn.max(t.id);
            if let Some(tid) = t.transfer_id {
                max_transfer = max_transfer.max(tid);
            }
        }
        self.max_ids[Table::Txn as usize] = max_txn;
        self.max_ids[Table::Transfer as usize] = max_transfer;
    }

    /// Rebuild lookup indices after bulk loading.
    pub fn reindex(&mut self) {
        self.rebuild_txn_index();
        self.rebuild_payee_index();
        self.rebuild_account_index();
        self.rebuild_group_index();
        self.rebuild_category_index();
        self.rules.sort_by(|a, b| b.priority.cmp(&a.priority).then(a.id.cmp(&b.id)));
        self.rates.sort_by(|a, b| a.currency.cmp(&b.currency).then(a.date.cmp(&b.date)));
        self.valuations.sort_by(|a, b| a.account_id.cmp(&b.account_id).then(a.date.cmp(&b.date)));
        self.max_ids[Table::Rule as usize] = self.rules.iter().map(|x| x.id).max().unwrap_or(0);
        self.max_ids[Table::Goal as usize] = self.goals.iter().map(|x| x.id).max().unwrap_or(0);
        self.max_ids[Table::Recurring as usize] = self.recurring.iter().map(|x| x.id).max().unwrap_or(0);
        self.max_ids[Table::Valuation as usize] = self.valuations.iter().map(|x| x.id).max().unwrap_or(0);
        self.max_ids[Table::Import as usize] = self.imports.iter().map(|x| x.id).max().unwrap_or(0);
        self.version += 1;
    }

    pub fn account(&self, id: Id) -> Option<&Account> {
        self.account_index.get(&id).and_then(|&i| self.accounts.get(i))
    }
    pub fn category(&self, id: Id) -> Option<&Category> {
        self.category_index.get(&id).and_then(|&i| self.categories.get(i))
    }
    pub fn group(&self, id: Id) -> Option<&CategoryGroup> {
        self.group_index.get(&id).and_then(|&i| self.groups.get(i))
    }
    pub fn payee(&self, id: Id) -> Option<&Payee> {
        self.payee_index.get(&id).and_then(|&i| self.payees.get(i))
    }
    pub fn txn(&self, id: Id) -> Option<&Transaction> {
        self.txn_index.get(&id).and_then(|&i| self.txns.get(i))
    }
    pub fn payee_named(&self, name: &str) -> Option<Id> {
        let trimmed = name.trim();
        if trimmed.bytes().all(|b| !b.is_ascii_uppercase() && b.is_ascii()) {
            self.payee_by_name.get(trimmed).copied()
        } else {
            self.payee_by_name.get(&trimmed.to_lowercase()).copied()
        }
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

    /// Transactions with `start <= date <= end`, newest first, via binary search on the sorted ledger.
    pub fn txns_in_range(&self, start: NaiveDate, end: NaiveDate) -> &[Transaction] {
        if start > end || self.txns.is_empty() {
            return &[];
        }
        let lo = self.txns.partition_point(|t| t.date > end);
        let hi = lo + self.txns[lo..].partition_point(|t| t.date >= start);
        &self.txns[lo..hi]
    }

    /// Transactions with `date <= end`, newest first, via binary search.
    pub fn txns_through(&self, end: NaiveDate) -> &[Transaction] {
        let lo = self.txns.partition_point(|t| t.date > end);
        &self.txns[lo..]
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
        self.max_ids[table as usize] + 1
    }

    /// The exchange rate for `currency` into the base currency on `date`: the latest rate on or
    /// before the date, else the earliest one after it. `Some(1.0)` for the base currency.
    pub fn rate_on(&self, currency: &str, date: NaiveDate) -> Option<f64> {
        rate_in_slice(&self.rates, self.base_currency(), currency, date)
    }

    /// Compute `amount_base` for an amount in `currency` on `date`.
    pub fn base_amount_for_currency(&self, currency: &str, date: NaiveDate, amount: i64) -> Option<i64> {
        let base = self.base_currency();
        self.rate_on(currency, date).map(|r| crate::money::convert(amount, currency, base, r))
    }

    /// Compute `amount_base` for a transaction in `account_id`'s currency.
    pub fn base_amount(&self, account_id: Id, date: NaiveDate, amount: i64) -> Option<i64> {
        self.base_amount_for_currency(self.account_currency(account_id), date, amount)
    }

    /// Set or remove entities as a [`ChangeSet`] says (used for loading, persisting and undo).
    pub fn apply_changes(&mut self, changes: &ChangeSet) {
        if changes.is_empty() {
            return;
        }
        fn upsert<T: Clone>(v: &mut Vec<T>, item: &T, id: impl Fn(&T) -> Id) {
            let key = id(item);
            match v.iter_mut().find(|x| id(x) == key) {
                Some(slot) => *slot = item.clone(),
                None => v.push(item.clone()),
            }
        }
        let mut accounts_dirty = false;
        let mut groups_dirty = false;
        let mut categories_dirty = false;
        let mut payees_dirty = false;
        let mut txns_order_dirty = false;
        let mut rules_dirty = false;
        let mut goals_dirty = false;
        let mut recurring_dirty = false;
        let mut rates_dirty = false;
        let mut valuations_dirty = false;
        let mut imports_dirty = false;

        for c in &changes.0 {
            match c {
                Change::Account(a) => {
                    accounts_dirty = true;
                    if let Some(&i) = self.account_index.get(&a.id)
                        && self.accounts.get(i).is_some_and(|x| x.id == a.id)
                    {
                        self.accounts[i] = a.clone();
                    } else {
                        upsert(&mut self.accounts, a, |x| x.id);
                    }
                }
                Change::AccountDeleted(id) => {
                    accounts_dirty = true;
                    self.accounts.retain(|x| x.id != *id);
                }
                Change::Group(g) => {
                    groups_dirty = true;
                    if let Some(&i) = self.group_index.get(&g.id)
                        && self.groups.get(i).is_some_and(|x| x.id == g.id)
                    {
                        self.groups[i] = g.clone();
                    } else {
                        upsert(&mut self.groups, g, |x| x.id);
                    }
                }
                Change::GroupDeleted(id) => {
                    groups_dirty = true;
                    self.groups.retain(|x| x.id != *id);
                }
                Change::Category(cat) => {
                    categories_dirty = true;
                    if let Some(&i) = self.category_index.get(&cat.id)
                        && self.categories.get(i).is_some_and(|x| x.id == cat.id)
                    {
                        self.categories[i] = cat.clone();
                    } else {
                        upsert(&mut self.categories, cat, |x| x.id);
                    }
                }
                Change::CategoryDeleted(id) => {
                    categories_dirty = true;
                    self.categories.retain(|x| x.id != *id);
                }
                Change::Payee(p) => {
                    payees_dirty = true;
                    if let Some(&i) = self.payee_index.get(&p.id)
                        && self.payees.get(i).is_some_and(|x| x.id == p.id)
                    {
                        self.payees[i] = p.clone();
                    } else {
                        self.payees.push(p.clone());
                        self.payee_index.insert(p.id, self.payees.len() - 1);
                    }
                }
                Change::PayeeDeleted(id) => {
                    payees_dirty = true;
                    if let Some(idx) = self.payee_index.remove(id) {
                        self.payees.swap_remove(idx);
                        if let Some(moved) = self.payees.get(idx) {
                            self.payee_index.insert(moved.id, idx);
                        }
                    } else {
                        self.payees.retain(|x| x.id != *id);
                    }
                }
                Change::Txn(t) => {
                    self.max_ids[Table::Txn as usize] = self.max_ids[Table::Txn as usize].max(t.id);
                    if let Some(tid) = t.transfer_id {
                        self.max_ids[Table::Transfer as usize] = self.max_ids[Table::Transfer as usize].max(tid);
                    }
                    match self.txn_index.get(&t.id).copied() {
                        Some(i) if self.txns.get(i).is_some_and(|x| x.id == t.id) => {
                            if self.txns[i].date != t.date {
                                txns_order_dirty = true;
                            }
                            self.txns[i] = (**t).clone();
                        }
                        _ => {
                            self.txns.push((**t).clone());
                            self.txn_index.insert(t.id, self.txns.len() - 1);
                            txns_order_dirty = true;
                        }
                    }
                }
                Change::TxnDeleted(id) => {
                    if let Some(idx) = self.txn_index.remove(id) {
                        self.txns.swap_remove(idx);
                        if let Some(moved) = self.txns.get(idx) {
                            self.txn_index.insert(moved.id, idx);
                        }
                        txns_order_dirty = true;
                    }
                }
                Change::Rule(r) => {
                    rules_dirty = true;
                    upsert(&mut self.rules, r, |x| x.id);
                }
                Change::RuleDeleted(id) => {
                    rules_dirty = true;
                    self.rules.retain(|x| x.id != *id);
                }
                Change::Budget { month, category_id, amount } => match amount {
                    Some(a) => {
                        self.budgets.insert((*month, *category_id), *a);
                    }
                    None => {
                        self.budgets.remove(&(*month, *category_id));
                    }
                },
                Change::Goal(g) => {
                    goals_dirty = true;
                    upsert(&mut self.goals, g, |x| x.id);
                }
                Change::GoalDeleted(id) => {
                    goals_dirty = true;
                    self.goals.retain(|x| x.id != *id);
                }
                Change::Recurring(r) => {
                    recurring_dirty = true;
                    upsert(&mut self.recurring, r, |x| x.id);
                }
                Change::RecurringDeleted(id) => {
                    recurring_dirty = true;
                    self.recurring.retain(|x| x.id != *id);
                }
                Change::Rate(r) => {
                    rates_dirty = true;
                    self.rates.retain(|x| !(x.currency == r.currency && x.date == r.date));
                    self.rates.push(r.clone());
                }
                Change::RateDeleted { currency, date } => {
                    rates_dirty = true;
                    self.rates.retain(|x| !(&x.currency == currency && &x.date == date));
                }
                Change::Valuation(v) => {
                    valuations_dirty = true;
                    upsert(&mut self.valuations, v, |x| x.id);
                }
                Change::ValuationDeleted(id) => {
                    valuations_dirty = true;
                    self.valuations.retain(|x| x.id != *id);
                }
                Change::Import(i) => {
                    imports_dirty = true;
                    upsert(&mut self.imports, i, |x| x.id);
                }
                Change::ImportDeleted(id) => {
                    imports_dirty = true;
                    self.imports.retain(|x| x.id != *id);
                }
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
        if txns_order_dirty {
            self.rebuild_txn_index();
        }
        if payees_dirty {
            self.rebuild_payee_index();
        }
        if accounts_dirty {
            self.rebuild_account_index();
        }
        if groups_dirty {
            self.rebuild_group_index();
        }
        if categories_dirty {
            self.rebuild_category_index();
        }
        if rules_dirty {
            self.rules.sort_by(|a, b| b.priority.cmp(&a.priority).then(a.id.cmp(&b.id)));
            self.max_ids[Table::Rule as usize] = self.rules.iter().map(|x| x.id).max().unwrap_or(0);
        }
        if goals_dirty {
            self.max_ids[Table::Goal as usize] = self.goals.iter().map(|x| x.id).max().unwrap_or(0);
        }
        if recurring_dirty {
            self.max_ids[Table::Recurring as usize] = self.recurring.iter().map(|x| x.id).max().unwrap_or(0);
        }
        if rates_dirty {
            self.rates.sort_by(|a, b| a.currency.cmp(&b.currency).then(a.date.cmp(&b.date)));
        }
        if valuations_dirty {
            self.valuations.sort_by(|a, b| a.account_id.cmp(&b.account_id).then(a.date.cmp(&b.date)));
            self.max_ids[Table::Valuation as usize] = self.valuations.iter().map(|x| x.id).max().unwrap_or(0);
        }
        if imports_dirty {
            self.max_ids[Table::Import as usize] = self.imports.iter().map(|x| x.id).max().unwrap_or(0);
        }
        self.version += 1;
    }

    /// The state an entity had before `changes`, for undo.
    pub fn inverse_of(&self, changes: &ChangeSet) -> ChangeSet {
        let mut inv = ChangeSet(Vec::with_capacity(changes.len()));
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
            // `valuations` is sorted by `(account_id, date)`.
            let start = self.valuations.partition_point(|v| v.account_id < account_id);
            let end = start + self.valuations[start..].partition_point(|v| v.account_id == account_id);
            let sub = &self.valuations[start..end];
            let pos = sub.partition_point(|v| v.date <= date);
            return if pos > 0 { sub[pos - 1].value } else { acct.opening_balance };
        }
        let opening = match acct.opening_date {
            Some(d) if d > date => 0,
            _ => acct.opening_balance,
        };
        opening + self.txns_through(date).iter().filter(|t| t.account_id == account_id).map(|t| t.amount).sum::<i64>()
    }

    pub fn balance(&self, account_id: Id) -> i64 {
        self.balance_on(account_id, NaiveDate::MAX)
    }

    pub fn uncategorized_count(&self) -> usize {
        self.txns.iter().filter(|t| t.category_id.is_none() && !t.is_transfer() && !t.is_split()).count()
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(usize)]
pub enum Table {
    Account = 0,
    Group = 1,
    Category = 2,
    Payee = 3,
    Txn = 4,
    Rule = 5,
    Goal = 6,
    Recurring = 7,
    Valuation = 8,
    Import = 9,
    Transfer = 10,
}
