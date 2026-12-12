//! Everything a person can change, as commands. `Book::apply` turns a command into the entity
//! changes to persist plus the changes that undo it.

use std::collections::{HashMap, HashSet};

use chrono::NaiveDate;
use serde::{Deserialize, Serialize};

use crate::book::{Book, Change, ChangeSet, META_BUDGET_MODE, Table, rate_in_slice};
use crate::model::*;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct NewTxn {
    pub account_id: Id,
    pub date: NaiveDate,
    pub amount: i64,
    pub payee: String,
    pub memo: String,
    pub category_id: Option<Id>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct TxnEdit {
    pub id: Id,
    pub account_id: Id,
    pub date: NaiveDate,
    pub amount: i64,
    pub payee: String,
    pub memo: String,
    pub category_id: Option<Id>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct NewAccount {
    pub name: String,
    pub kind: AccountKind,
    pub currency: String,
    pub institution: Option<String>,
    pub number_masked: Option<String>,
    pub opening_balance: i64,
    pub opening_date: Option<NaiveDate>,
    pub on_budget: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum Command {
    SetCategory {
        txn_ids: Vec<Id>,
        category_id: Option<Id>,
    },
    UpdateTxn(TxnEdit),
    AddTxn(NewTxn),
    DeleteTxns(Vec<Id>),
    SetSplits {
        id: Id,
        splits: Vec<Split>,
    },
    LinkTransfer {
        a: Id,
        b: Id,
    },
    UnlinkTransfer {
        id: Id,
    },
    AddAccount(NewAccount),
    UpdateAccount(Account),
    /// Deletes an account with no transactions; otherwise closes it.
    RemoveAccount(Id),
    AddGroup {
        name: String,
        is_income: bool,
    },
    UpdateGroup(CategoryGroup),
    DeleteGroup {
        id: Id,
        reassign_to: Option<Id>,
    },
    AddCategory {
        group_id: Id,
        name: String,
    },
    UpdateCategory(Category),
    DeleteCategory {
        id: Id,
        reassign_to: Option<Id>,
    },
    RenamePayee {
        id: Id,
        name: String,
    },
    SetBudget {
        month: Month,
        category_id: Id,
        amount: Option<i64>,
    },
    CopyBudgets {
        from: Month,
        to: Month,
    },
    SetBudgetMode(BudgetMode),
    SetMeta {
        key: String,
        value: Option<String>,
    },
    AddRule(Rule),
    UpdateRule(Rule),
    DeleteRule(Id),
    AddGoal(Goal),
    UpdateGoal(Goal),
    DeleteGoal(Id),
    UpsertRecurring(Recurring),
    DeleteRecurring(Id),
    SetRate {
        currency: String,
        date: NaiveDate,
        rate: f64,
    },
    DeleteRate {
        currency: String,
        date: NaiveDate,
    },
    AddValuation {
        account_id: Id,
        date: NaiveDate,
        value: i64,
    },
    DeleteValuation(Id),
    /// Remove every transaction an import added, and its record.
    UndoImport(Id),
    /// Pre-computed changes (imports, bulk categorisation, detected recurring bills).
    Raw {
        label: String,
        changes: ChangeSet,
    },
}

impl Command {
    /// A short past-tense description for the undo menu and toasts.
    pub fn label(&self) -> String {
        match self {
            Command::SetCategory { txn_ids, .. } if txn_ids.len() == 1 => "Change category".into(),
            Command::SetCategory { txn_ids, .. } => format!("Categorize {} transactions", txn_ids.len()),
            Command::UpdateTxn(_) => "Edit transaction".into(),
            Command::AddTxn(_) => "Add transaction".into(),
            Command::DeleteTxns(ids) if ids.len() == 1 => "Delete transaction".into(),
            Command::DeleteTxns(ids) => format!("Delete {} transactions", ids.len()),
            Command::SetSplits { .. } => "Split transaction".into(),
            Command::LinkTransfer { .. } => "Mark as transfer".into(),
            Command::UnlinkTransfer { .. } => "Unlink transfer".into(),
            Command::AddAccount(_) => "Add account".into(),
            Command::UpdateAccount(_) => "Edit account".into(),
            Command::RemoveAccount(_) => "Remove account".into(),
            Command::AddGroup { .. } => "Add group".into(),
            Command::UpdateGroup(_) => "Edit group".into(),
            Command::DeleteGroup { .. } => "Delete group".into(),
            Command::AddCategory { .. } => "Add category".into(),
            Command::UpdateCategory(_) => "Edit category".into(),
            Command::DeleteCategory { .. } => "Delete category".into(),
            Command::RenamePayee { .. } => "Rename payee".into(),
            Command::SetBudget { .. } => "Change budget".into(),
            Command::CopyBudgets { .. } => "Copy budgets".into(),
            Command::SetBudgetMode(_) => "Change budget mode".into(),
            Command::SetMeta { .. } => "Change setting".into(),
            Command::AddRule(_) => "Add rule".into(),
            Command::UpdateRule(_) => "Edit rule".into(),
            Command::DeleteRule(_) => "Delete rule".into(),
            Command::AddGoal(_) => "Add goal".into(),
            Command::UpdateGoal(_) => "Edit goal".into(),
            Command::DeleteGoal(_) => "Delete goal".into(),
            Command::UpsertRecurring(_) => "Edit bill".into(),
            Command::DeleteRecurring(_) => "Delete bill".into(),
            Command::SetRate { .. } => "Set exchange rate".into(),
            Command::DeleteRate { .. } => "Delete exchange rate".into(),
            Command::AddValuation { .. } => "Update value".into(),
            Command::DeleteValuation(_) => "Delete value".into(),
            Command::UndoImport(_) => "Undo import".into(),
            Command::Raw { label, .. } => label.clone(),
        }
    }
}

#[derive(Debug, thiserror::Error, PartialEq, Eq)]
pub enum CommandError {
    #[error("That transaction no longer exists.")]
    NoSuchTxn,
    #[error("That account no longer exists.")]
    NoSuchAccount,
    #[error("That category no longer exists.")]
    NoSuchCategory,
    #[error("Split amounts must add up to the transaction amount ({expected}); they add up to {got}.")]
    SplitMismatch { expected: String, got: String },
    #[error("A transfer joins money leaving one account with the same amount arriving in another.")]
    BadTransfer,
    #[error("Give it a name.")]
    EmptyName,
    #[error("A category named \"{0}\" already exists.")]
    DuplicateName(String),
    #[error("The exchange rate must be a positive number.")]
    BadRate,
}

/// What applying a command did.
#[derive(Clone, Debug, PartialEq)]
pub struct Applied {
    pub label: String,
    pub changes: ChangeSet,
    pub undo: ChangeSet,
}

impl Book {
    /// Apply `cmd`: returns the changes to persist and the changes that undo it.
    pub fn apply(&mut self, cmd: Command) -> Result<Applied, CommandError> {
        let label = cmd.label();
        let changes = self.plan(cmd)?;
        let undo = self.inverse_of(&changes);
        self.apply_changes(&changes);
        Ok(Applied { label, changes, undo })
    }

    fn txn_or(&self, id: Id) -> Result<Transaction, CommandError> {
        self.txn(id).cloned().ok_or(CommandError::NoSuchTxn)
    }

    /// Find or create the payee named `name` (trimmed). Returns `None` for an empty name.
    fn payee_for(&self, name: &str, changes: &mut ChangeSet, next_payee: &mut Id) -> Option<Id> {
        let name = name.trim();
        if name.is_empty() {
            return None;
        }
        if let Some(id) = self.payee_named(name) {
            return Some(id);
        }
        // A payee created earlier in this same change set.
        for c in &changes.0 {
            if let Change::Payee(p) = c
                && p.name.eq_ignore_ascii_case(name)
            {
                return Some(p.id);
            }
        }
        let id = *next_payee;
        *next_payee += 1;
        changes.push(Change::Payee(Payee { id, name: name.to_string() }));
        Some(id)
    }

    fn plan(&self, cmd: Command) -> Result<ChangeSet, CommandError> {
        let mut out = ChangeSet::default();
        let mut next_payee = self.next_id(Table::Payee);
        match cmd {
            Command::SetCategory { txn_ids, category_id } => {
                if let Some(c) = category_id {
                    self.category(c).ok_or(CommandError::NoSuchCategory)?;
                }
                for id in txn_ids {
                    let mut t = self.txn_or(id)?;
                    t.category_id = category_id;
                    t.category_source = if category_id.is_some() { CategorySource::User } else { CategorySource::None };
                    t.category_confidence = None;
                    t.splits.clear();
                    out.push(Change::Txn(Box::new(t)));
                }
            }
            Command::UpdateTxn(e) => {
                let mut t = self.txn_or(e.id)?;
                self.account(e.account_id).ok_or(CommandError::NoSuchAccount)?;
                let category_changed = t.category_id != e.category_id;
                t.account_id = e.account_id;
                t.date = e.date;
                if t.amount != e.amount && t.is_split() {
                    t.splits.clear();
                }
                t.amount = e.amount;
                t.amount_base = self.base_amount(e.account_id, e.date, e.amount);
                t.payee_id = self.payee_for(&e.payee, &mut out, &mut next_payee);
                if t.raw_payee.is_empty() {
                    t.raw_payee = e.payee.trim().to_string();
                }
                t.memo = e.memo;
                if category_changed {
                    t.category_id = e.category_id;
                    t.category_source =
                        if e.category_id.is_some() { CategorySource::User } else { CategorySource::None };
                    t.category_confidence = None;
                    t.splits.clear();
                }
                out.push(Change::Txn(Box::new(t)));
            }
            Command::AddTxn(n) => {
                self.account(n.account_id).ok_or(CommandError::NoSuchAccount)?;
                let payee_id = self.payee_for(&n.payee, &mut out, &mut next_payee);
                let t = Transaction {
                    id: self.next_id(Table::Txn),
                    account_id: n.account_id,
                    date: n.date,
                    amount: n.amount,
                    amount_base: self.base_amount(n.account_id, n.date, n.amount),
                    payee_id,
                    raw_payee: n.payee.trim().to_string(),
                    memo: n.memo,
                    category_id: n.category_id,
                    category_source: if n.category_id.is_some() { CategorySource::User } else { CategorySource::None },
                    category_confidence: None,
                    transfer_id: None,
                    splits: vec![],
                    bank_id: None,
                    check_number: None,
                    import_id: None,
                };
                out.push(Change::Txn(Box::new(t)));
            }
            Command::DeleteTxns(ids) => {
                // Verify all exist and deduplicate so deleting both sides of a transfer
                // never emits a conflicting unlink `Change::Txn` for a deleted row.
                let mut to_delete: HashSet<Id> = HashSet::with_capacity(ids.len());
                let mut ordered: Vec<Id> = Vec::with_capacity(ids.len());
                for id in ids {
                    self.txn(id).ok_or(CommandError::NoSuchTxn)?;
                    if to_delete.insert(id) {
                        ordered.push(id);
                    }
                }
                let mut transfer_ids: HashSet<Id> = HashSet::new();
                for &id in &ordered {
                    if let Some(tid) = self.txn(id).and_then(|t| t.transfer_id) {
                        transfer_ids.insert(tid);
                    }
                }
                if !transfer_ids.is_empty() {
                    for o in &self.txns {
                        if let Some(tid) = o.transfer_id
                            && transfer_ids.contains(&tid)
                            && !to_delete.contains(&o.id)
                        {
                            let mut unlinked = o.clone();
                            unlinked.transfer_id = None;
                            out.push(Change::Txn(Box::new(unlinked)));
                        }
                    }
                }
                for id in ordered {
                    out.push(Change::TxnDeleted(id));
                }
            }
            Command::SetSplits { id, splits } => {
                let mut t = self.txn_or(id)?;
                if !splits.is_empty() {
                    let sum: i64 = splits.iter().map(|s| s.amount).sum();
                    if sum != t.amount {
                        let cur = self.account_currency(t.account_id).to_string();
                        return Err(CommandError::SplitMismatch {
                            expected: crate::money::format_minor(t.amount, &cur),
                            got: crate::money::format_minor(sum, &cur),
                        });
                    }
                    t.category_id = None;
                    t.category_source = CategorySource::User;
                }
                t.splits = splits;
                out.push(Change::Txn(Box::new(t)));
            }
            Command::LinkTransfer { a, b } => {
                let mut ta = self.txn_or(a)?;
                let mut tb = self.txn_or(b)?;
                if ta.account_id == tb.account_id || (ta.amount >= 0) == (tb.amount >= 0) {
                    return Err(CommandError::BadTransfer);
                }
                let tid = self.next_id(Table::Transfer);
                for t in [&mut ta, &mut tb] {
                    t.transfer_id = Some(tid);
                    t.category_id = None;
                    t.category_source = CategorySource::User;
                    t.splits.clear();
                }
                out.push(Change::Txn(Box::new(ta)));
                out.push(Change::Txn(Box::new(tb)));
            }
            Command::UnlinkTransfer { id } => {
                let t = self.txn_or(id)?;
                if let Some(tid) = t.transfer_id {
                    for o in self.txns.iter().filter(|o| o.transfer_id == Some(tid)) {
                        let mut o = o.clone();
                        o.transfer_id = None;
                        o.category_source = CategorySource::None;
                        out.push(Change::Txn(Box::new(o)));
                    }
                }
            }
            Command::AddAccount(n) => {
                if n.name.trim().is_empty() {
                    return Err(CommandError::EmptyName);
                }
                let id = self.next_id(Table::Account);
                out.push(Change::Account(Account {
                    id,
                    name: n.name.trim().to_string(),
                    kind: n.kind,
                    currency: n.currency.to_ascii_uppercase(),
                    institution: n.institution,
                    number_masked: n.number_masked,
                    on_budget: n.on_budget,
                    closed: false,
                    opening_balance: n.opening_balance,
                    opening_date: n.opening_date,
                    sort: self.accounts.iter().map(|a| a.sort).max().unwrap_or(0) + 1,
                }));
            }
            Command::UpdateAccount(a) => {
                let old = self.account(a.id).ok_or(CommandError::NoSuchAccount)?;
                if a.name.trim().is_empty() {
                    return Err(CommandError::EmptyName);
                }
                let currency_changed = old.currency != a.currency;
                let new_currency = a.currency.clone();
                let aid = a.id;
                out.push(Change::Account(a));
                if currency_changed {
                    // Recompute base amounts directly with the new currency's rates (no Book clone).
                    for t in self.txns.iter().filter(|t| t.account_id == aid) {
                        let nb = self.base_amount_for_currency(&new_currency, t.date, t.amount);
                        if nb != t.amount_base {
                            let mut t = t.clone();
                            t.amount_base = nb;
                            out.push(Change::Txn(Box::new(t)));
                        }
                    }
                }
            }
            Command::RemoveAccount(id) => {
                let a = self.account(id).ok_or(CommandError::NoSuchAccount)?.clone();
                if self.txns.iter().any(|t| t.account_id == id) || self.valuations.iter().any(|v| v.account_id == id) {
                    out.push(Change::Account(Account { closed: true, ..a }));
                } else {
                    out.push(Change::AccountDeleted(id));
                }
            }
            Command::AddGroup { name, is_income } => {
                if name.trim().is_empty() {
                    return Err(CommandError::EmptyName);
                }
                out.push(Change::Group(CategoryGroup {
                    id: self.next_id(Table::Group),
                    name: name.trim().to_string(),
                    sort: self.groups.iter().map(|g| g.sort).max().unwrap_or(0) + 1,
                    is_income,
                    hidden: false,
                }));
            }
            Command::UpdateGroup(g) => {
                if g.name.trim().is_empty() {
                    return Err(CommandError::EmptyName);
                }
                out.push(Change::Group(g));
            }
            Command::DeleteGroup { id, reassign_to } => {
                let cat_ids: Vec<Id> = self.categories.iter().filter(|c| c.group_id == id).map(|c| c.id).collect();
                if !cat_ids.is_empty() {
                    let cat_set: HashSet<Id> = cat_ids.iter().copied().collect();
                    // Single pass over transactions so split rows touching multiple categories in
                    // this group are updated atomically without overwriting earlier edits.
                    for t in &self.txns {
                        let top_hit = t.category_id.is_some_and(|c| cat_set.contains(&c));
                        let split_hit = t.splits.iter().any(|s| s.category_id.is_some_and(|c| cat_set.contains(&c)));
                        if top_hit || split_hit {
                            let mut nt = t.clone();
                            if top_hit {
                                nt.category_id = reassign_to;
                                if reassign_to.is_none() {
                                    nt.category_source = CategorySource::None;
                                }
                            }
                            if split_hit {
                                for s in &mut nt.splits {
                                    if s.category_id.is_some_and(|c| cat_set.contains(&c)) {
                                        s.category_id = reassign_to;
                                    }
                                }
                            }
                            out.push(Change::Txn(Box::new(nt)));
                        }
                    }
                    // Accumulate reassigned budgets per month so multiple budgeted categories
                    // moving to `reassign_to` sum together instead of overwriting each other.
                    let mut merged_budgets: HashMap<Month, i64> = HashMap::new();
                    for (&(m, c), &amt) in &self.budgets {
                        if cat_set.contains(&c) {
                            out.push(Change::Budget { month: m, category_id: c, amount: None });
                            if reassign_to.is_some() {
                                *merged_budgets.entry(m).or_insert(0) += amt;
                            }
                        }
                    }
                    if let Some(to) = reassign_to {
                        for (m, added) in merged_budgets {
                            let existing = if cat_set.contains(&to) {
                                0
                            } else {
                                self.budgets.get(&(m, to)).copied().unwrap_or(0)
                            };
                            out.push(Change::Budget { month: m, category_id: to, amount: Some(existing + added) });
                        }
                    }
                    for r in self.rules.iter().filter(|r| r.set_category_id.is_some_and(|c| cat_set.contains(&c))) {
                        match reassign_to {
                            Some(to) => out.push(Change::Rule(Rule { set_category_id: Some(to), ..r.clone() })),
                            None => out.push(Change::RuleDeleted(r.id)),
                        }
                    }
                    for cid in cat_ids {
                        out.push(Change::CategoryDeleted(cid));
                    }
                }
                out.push(Change::GroupDeleted(id));
            }
            Command::AddCategory { group_id, name } => {
                let name = name.trim().to_string();
                if name.is_empty() {
                    return Err(CommandError::EmptyName);
                }
                if self.category_named(&name).is_some() {
                    return Err(CommandError::DuplicateName(name));
                }
                let g = self.group(group_id).ok_or(CommandError::NoSuchCategory)?;
                out.push(Change::Category(Category {
                    id: self.next_id(Table::Category),
                    group_id,
                    name,
                    sort: self.categories.iter().filter(|c| c.group_id == group_id).map(|c| c.sort).max().unwrap_or(0)
                        + 1,
                    hidden: false,
                    is_income: g.is_income,
                }));
            }
            Command::UpdateCategory(c) => {
                if c.name.trim().is_empty() {
                    return Err(CommandError::EmptyName);
                }
                if self.categories.iter().any(|o| o.id != c.id && o.name.eq_ignore_ascii_case(c.name.trim())) {
                    return Err(CommandError::DuplicateName(c.name.trim().to_string()));
                }
                out.push(Change::Category(c));
            }
            Command::DeleteCategory { id, reassign_to } => {
                self.category(id).ok_or(CommandError::NoSuchCategory)?;
                for t in self
                    .txns
                    .iter()
                    .filter(|t| t.category_id == Some(id) || t.splits.iter().any(|s| s.category_id == Some(id)))
                {
                    let mut t = t.clone();
                    if t.category_id == Some(id) {
                        t.category_id = reassign_to;
                        if reassign_to.is_none() {
                            t.category_source = CategorySource::None;
                        }
                    }
                    for s in &mut t.splits {
                        if s.category_id == Some(id) {
                            s.category_id = reassign_to;
                        }
                    }
                    out.push(Change::Txn(Box::new(t)));
                }
                for ((m, c), amt) in &self.budgets {
                    if *c == id {
                        out.push(Change::Budget { month: *m, category_id: id, amount: None });
                        if let Some(to) = reassign_to {
                            let existing = self.budgets.get(&(*m, to)).copied().unwrap_or(0);
                            out.push(Change::Budget { month: *m, category_id: to, amount: Some(existing + amt) });
                        }
                    }
                }
                for r in self.rules.iter().filter(|r| r.set_category_id == Some(id)) {
                    match reassign_to {
                        Some(to) => out.push(Change::Rule(Rule { set_category_id: Some(to), ..r.clone() })),
                        None => out.push(Change::RuleDeleted(r.id)),
                    }
                }
                out.push(Change::CategoryDeleted(id));
            }
            Command::RenamePayee { id, name } => {
                let name = name.trim().to_string();
                if name.is_empty() {
                    return Err(CommandError::EmptyName);
                }
                match self.payee_named(&name) {
                    // Merge into the existing payee of that name.
                    Some(existing) if existing != id => {
                        for t in self.txns.iter().filter(|t| t.payee_id == Some(id)) {
                            let mut t = t.clone();
                            t.payee_id = Some(existing);
                            out.push(Change::Txn(Box::new(t)));
                        }
                        out.push(Change::PayeeDeleted(id));
                    }
                    _ => out.push(Change::Payee(Payee { id, name })),
                }
            }
            Command::SetBudget { month, category_id, amount } => {
                out.push(Change::Budget { month, category_id, amount: amount.filter(|a| *a != 0) });
            }
            Command::CopyBudgets { from, to } => {
                for (&(_, c), &a) in self.budgets.range((from, Id::MIN)..=(from, Id::MAX)) {
                    out.push(Change::Budget { month: to, category_id: c, amount: Some(a) });
                }
            }
            Command::SetBudgetMode(mode) => {
                let v = match mode {
                    BudgetMode::Monthly => "monthly",
                    BudgetMode::Envelope => "envelope",
                };
                out.push(Change::Meta { key: META_BUDGET_MODE.into(), value: Some(v.into()) });
            }
            Command::SetMeta { key, value } => out.push(Change::Meta { key, value }),
            Command::AddRule(mut r) => {
                r.id = self.next_id(Table::Rule);
                out.push(Change::Rule(r));
            }
            Command::UpdateRule(r) => out.push(Change::Rule(r)),
            Command::DeleteRule(id) => out.push(Change::RuleDeleted(id)),
            Command::AddGoal(mut g) => {
                if g.name.trim().is_empty() {
                    return Err(CommandError::EmptyName);
                }
                g.id = self.next_id(Table::Goal);
                out.push(Change::Goal(g));
            }
            Command::UpdateGoal(g) => out.push(Change::Goal(g)),
            Command::DeleteGoal(id) => out.push(Change::GoalDeleted(id)),
            Command::UpsertRecurring(mut r) => {
                if r.id == 0 {
                    r.id = self.next_id(Table::Recurring);
                }
                out.push(Change::Recurring(r));
            }
            Command::DeleteRecurring(id) => out.push(Change::RecurringDeleted(id)),
            Command::SetRate { currency, date, rate } => {
                if !(rate.is_finite() && rate > 0.0) {
                    return Err(CommandError::BadRate);
                }
                let currency = currency.to_ascii_uppercase();
                let r = Rate { currency: currency.clone(), date, rate };
                out.push(Change::Rate(r.clone()));
                out.extend(self.rebase(&currency, ChangeSet(vec![Change::Rate(r)])));
            }
            Command::DeleteRate { currency, date } => {
                out.push(Change::RateDeleted { currency: currency.clone(), date });
                out.extend(
                    self.rebase(&currency, ChangeSet(vec![Change::RateDeleted { currency: currency.clone(), date }])),
                );
            }
            Command::AddValuation { account_id, date, value } => {
                self.account(account_id).ok_or(CommandError::NoSuchAccount)?;
                // One value per account per day.
                let id = self
                    .valuations
                    .iter()
                    .find(|v| v.account_id == account_id && v.date == date)
                    .map(|v| v.id)
                    .unwrap_or_else(|| self.next_id(Table::Valuation));
                out.push(Change::Valuation(Valuation { id, account_id, date, value }));
            }
            Command::DeleteValuation(id) => out.push(Change::ValuationDeleted(id)),
            Command::UndoImport(import_id) => {
                let mut transfer_ids: HashSet<Id> = HashSet::new();
                for t in &self.txns {
                    if t.import_id == Some(import_id) {
                        if let Some(tid) = t.transfer_id {
                            transfer_ids.insert(tid);
                        }
                        out.push(Change::TxnDeleted(t.id));
                    }
                }
                if !transfer_ids.is_empty() {
                    for o in &self.txns {
                        if let Some(tid) = o.transfer_id
                            && transfer_ids.contains(&tid)
                            && o.import_id != Some(import_id)
                        {
                            let mut unlinked = o.clone();
                            unlinked.transfer_id = None;
                            out.push(Change::Txn(Box::new(unlinked)));
                        }
                    }
                }
                out.push(Change::ImportDeleted(import_id));
            }
            Command::Raw { changes, .. } => out = changes,
        }
        Ok(out)
    }

    /// Recompute `amount_base` for every transaction in accounts using `currency`, as if
    /// `rate_changes` had been applied.
    fn rebase(&self, currency: &str, rate_changes: ChangeSet) -> ChangeSet {
        let mut rates = self.rates.clone();
        for c in &rate_changes.0 {
            match c {
                Change::Rate(r) => {
                    rates.retain(|x| !(x.currency == r.currency && x.date == r.date));
                    rates.push(r.clone());
                }
                Change::RateDeleted { currency: cur, date } => {
                    rates.retain(|x| !(x.currency == *cur && x.date == *date));
                }
                _ => {}
            }
        }
        rates.sort_by(|a, b| a.currency.cmp(&b.currency).then(a.date.cmp(&b.date)));

        let base = self.base_currency();
        let accounts: HashSet<Id> =
            self.accounts.iter().filter(|a| a.currency.eq_ignore_ascii_case(currency)).map(|a| a.id).collect();
        let mut out = ChangeSet::default();
        if accounts.is_empty() {
            return out;
        }
        for t in self.txns.iter().filter(|t| accounts.contains(&t.account_id)) {
            let cur = self.account_currency(t.account_id);
            let nb = rate_in_slice(&rates, base, cur, t.date).map(|r| crate::money::convert(t.amount, cur, base, r));
            if nb != t.amount_base {
                let mut t = t.clone();
                t.amount_base = nb;
                out.push(Change::Txn(Box::new(t)));
            }
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::defaults::new_book;

    #[test]
    fn delete_group_merges_budgets_and_split_txns() {
        let mut book = new_book("USD", "2026-01-01");
        let acct = book.next_id(Table::Account);
        book.apply(Command::AddAccount(NewAccount {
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
        let food = book.groups.iter().find(|g| g.name == "Food").unwrap().id;
        let groceries = book.category_named("Groceries").unwrap().id;
        let restaurants = book.category_named("Restaurants").unwrap().id;
        let target = book.category_named("Shopping").unwrap().id;
        let m = Month::new(2026, 5);
        book.apply(Command::SetBudget { month: m, category_id: groceries, amount: Some(40_000) }).unwrap();
        book.apply(Command::SetBudget { month: m, category_id: restaurants, amount: Some(25_000) }).unwrap();
        book.apply(Command::SetBudget { month: m, category_id: target, amount: Some(10_000) }).unwrap();
        let d = NaiveDate::from_ymd_opt(2026, 5, 10).unwrap();
        book.apply(Command::AddTxn(NewTxn {
            account_id: acct,
            date: d,
            amount: -10_000,
            payee: "Combo Market".into(),
            memo: String::new(),
            category_id: Some(groceries),
        }))
        .unwrap();
        let tid = book.txns[0].id;
        book.apply(Command::SetSplits {
            id: tid,
            splits: vec![
                Split { category_id: Some(groceries), amount: -6_000, memo: String::new() },
                Split { category_id: Some(restaurants), amount: -4_000, memo: String::new() },
            ],
        })
        .unwrap();

        book.apply(Command::DeleteGroup { id: food, reassign_to: Some(target) }).unwrap();
        // Both deleted categories' budgets must sum into target's existing budget.
        assert_eq!(book.budgets.get(&(m, target)), Some(&75_000));
        assert_eq!(book.budgets.get(&(m, groceries)), None);
        assert_eq!(book.budgets.get(&(m, restaurants)), None);
        // Both split lines must be reassigned cleanly without clobbering each other.
        let t = book.txn(tid).unwrap();
        assert_eq!(t.splits.len(), 2);
        assert!(t.splits.iter().all(|s| s.category_id == Some(target)));
    }

    #[test]
    fn delete_txns_both_sides_of_transfer_deletes_both() {
        let mut book = new_book("USD", "2026-01-01");
        let a1 = book.next_id(Table::Account);
        book.apply(Command::AddAccount(NewAccount {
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
        let a2 = book.next_id(Table::Account);
        book.apply(Command::AddAccount(NewAccount {
            name: "Savings".into(),
            kind: AccountKind::Savings,
            currency: "USD".into(),
            institution: None,
            number_masked: None,
            opening_balance: 0,
            opening_date: None,
            on_budget: false,
        }))
        .unwrap();
        let d = NaiveDate::from_ymd_opt(2026, 6, 1).unwrap();
        book.apply(Command::AddTxn(NewTxn {
            account_id: a1,
            date: d,
            amount: -50_000,
            payee: "Transfer".into(),
            memo: String::new(),
            category_id: None,
        }))
        .unwrap();
        book.apply(Command::AddTxn(NewTxn {
            account_id: a2,
            date: d,
            amount: 50_000,
            payee: "Transfer".into(),
            memo: String::new(),
            category_id: None,
        }))
        .unwrap();
        let (t1, t2) = (book.txns[0].id, book.txns[1].id);
        book.apply(Command::LinkTransfer { a: t1, b: t2 }).unwrap();
        book.apply(Command::DeleteTxns(vec![t1, t2])).unwrap();
        assert!(book.txns.is_empty(), "both transfer legs must be gone");
    }

    #[test]
    fn update_account_currency_and_set_rate_rebase_txns() {
        let mut book = new_book("USD", "2026-01-01");
        let a = book.next_id(Table::Account);
        book.apply(Command::AddAccount(NewAccount {
            name: "Travel".into(),
            kind: AccountKind::Checking,
            currency: "USD".into(),
            institution: None,
            number_masked: None,
            opening_balance: 0,
            opening_date: None,
            on_budget: true,
        }))
        .unwrap();
        let d = NaiveDate::from_ymd_opt(2026, 4, 15).unwrap();
        book.apply(Command::AddTxn(NewTxn {
            account_id: a,
            date: d,
            amount: -10_000,
            payee: "Hotel".into(),
            memo: String::new(),
            category_id: None,
        }))
        .unwrap();
        book.apply(Command::SetRate { currency: "EUR".into(), date: d, rate: 1.1 }).unwrap();
        let mut acct = book.account(a).unwrap().clone();
        acct.currency = "EUR".into();
        book.apply(Command::UpdateAccount(acct)).unwrap();
        assert_eq!(book.txns[0].amount_base, Some(-11_000));
        book.apply(Command::SetRate { currency: "EUR".into(), date: d, rate: 1.2 }).unwrap();
        assert_eq!(book.txns[0].amount_base, Some(-12_000));
    }
}
