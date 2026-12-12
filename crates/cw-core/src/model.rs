//! Domain types. Ids are SQLite rowids, allocated by the [`crate::Book`] so the UI can apply a
//! change before the database has it.

use chrono::NaiveDate;
use serde::{Deserialize, Serialize};

pub type Id = i64;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AccountKind {
    Checking,
    Savings,
    Credit,
    Cash,
    Investment,
    Loan,
    /// A manually valued asset (a home, a car).
    Asset,
    /// A manually valued liability.
    Liability,
    Other,
}

impl AccountKind {
    pub const ALL: [AccountKind; 9] = [
        AccountKind::Checking,
        AccountKind::Savings,
        AccountKind::Credit,
        AccountKind::Cash,
        AccountKind::Investment,
        AccountKind::Loan,
        AccountKind::Asset,
        AccountKind::Liability,
        AccountKind::Other,
    ];
    pub fn as_str(self) -> &'static str {
        match self {
            AccountKind::Checking => "checking",
            AccountKind::Savings => "savings",
            AccountKind::Credit => "credit",
            AccountKind::Cash => "cash",
            AccountKind::Investment => "investment",
            AccountKind::Loan => "loan",
            AccountKind::Asset => "asset",
            AccountKind::Liability => "liability",
            AccountKind::Other => "other",
        }
    }
    pub fn label(self) -> &'static str {
        match self {
            AccountKind::Checking => "Checking",
            AccountKind::Savings => "Savings",
            AccountKind::Credit => "Credit card",
            AccountKind::Cash => "Cash",
            AccountKind::Investment => "Investment",
            AccountKind::Loan => "Loan",
            AccountKind::Asset => "Asset",
            AccountKind::Liability => "Liability",
            AccountKind::Other => "Other",
        }
    }
    pub fn parse(s: &str) -> AccountKind {
        AccountKind::ALL.into_iter().find(|k| k.as_str() == s).unwrap_or(AccountKind::Other)
    }
    /// Valued by hand rather than by transactions.
    pub fn is_manual(self) -> bool {
        matches!(self, AccountKind::Asset | AccountKind::Liability)
    }
    /// Counts against net worth when positive balance means owing.
    pub fn is_liability(self) -> bool {
        matches!(self, AccountKind::Credit | AccountKind::Loan | AccountKind::Liability)
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Account {
    pub id: Id,
    pub name: String,
    pub kind: AccountKind,
    pub currency: String,
    pub institution: Option<String>,
    pub number_masked: Option<String>,
    /// Counted in budgets ("on budget"); savings or investment accounts can be tracked only.
    pub on_budget: bool,
    pub closed: bool,
    pub opening_balance: i64,
    pub opening_date: Option<NaiveDate>,
    pub sort: i64,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct CategoryGroup {
    pub id: Id,
    pub name: String,
    pub sort: i64,
    pub is_income: bool,
    pub hidden: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Category {
    pub id: Id,
    pub group_id: Id,
    pub name: String,
    pub sort: i64,
    pub hidden: bool,
    pub is_income: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Payee {
    pub id: Id,
    pub name: String,
}

/// Where a transaction's category came from.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CategorySource {
    None,
    /// Set or confirmed by the person. Training data for the categoriser.
    User,
    Rule,
    /// The on-device categoriser.
    Ai,
    /// The bank's own category column.
    Import,
}

impl CategorySource {
    pub fn as_str(self) -> &'static str {
        match self {
            CategorySource::None => "none",
            CategorySource::User => "user",
            CategorySource::Rule => "rule",
            CategorySource::Ai => "ai",
            CategorySource::Import => "import",
        }
    }
    pub fn parse(s: &str) -> CategorySource {
        match s {
            "user" => CategorySource::User,
            "rule" => CategorySource::Rule,
            "ai" => CategorySource::Ai,
            "import" => CategorySource::Import,
            _ => CategorySource::None,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Split {
    pub category_id: Option<Id>,
    pub amount: i64,
    pub memo: String,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Transaction {
    pub id: Id,
    pub account_id: Id,
    pub date: NaiveDate,
    /// Minor units of the account's currency; negative = money out.
    pub amount: i64,
    /// The amount in the base currency (`None` when no exchange rate is known).
    pub amount_base: Option<i64>,
    pub payee_id: Option<Id>,
    /// The bank's description, as imported.
    pub raw_payee: String,
    pub memo: String,
    pub category_id: Option<Id>,
    pub category_source: CategorySource,
    pub category_confidence: Option<f32>,
    /// Both sides of a transfer share this id.
    pub transfer_id: Option<Id>,
    /// Non-empty when the transaction is split across categories (amounts sum to `amount`).
    pub splits: Vec<Split>,
    pub bank_id: Option<String>,
    pub check_number: Option<String>,
    pub import_id: Option<Id>,
}

impl Transaction {
    pub fn is_transfer(&self) -> bool {
        self.transfer_id.is_some()
    }
    pub fn is_split(&self) -> bool {
        !self.splits.is_empty()
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MatchField {
    /// The cleaned payee name.
    Payee,
    /// The bank's raw description.
    Raw,
    Memo,
}

impl MatchField {
    pub fn as_str(self) -> &'static str {
        match self {
            MatchField::Payee => "payee",
            MatchField::Raw => "raw",
            MatchField::Memo => "memo",
        }
    }
    pub fn parse(s: &str) -> MatchField {
        match s {
            "raw" => MatchField::Raw,
            "memo" => MatchField::Memo,
            _ => MatchField::Payee,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MatchOp {
    Contains,
    Equals,
    StartsWith,
    Regex,
}

impl MatchOp {
    pub fn as_str(self) -> &'static str {
        match self {
            MatchOp::Contains => "contains",
            MatchOp::Equals => "equals",
            MatchOp::StartsWith => "starts_with",
            MatchOp::Regex => "regex",
        }
    }
    pub fn parse(s: &str) -> MatchOp {
        match s {
            "equals" => MatchOp::Equals,
            "starts_with" => MatchOp::StartsWith,
            "regex" => MatchOp::Regex,
            _ => MatchOp::Contains,
        }
    }
}

/// "When the payee contains AMAZON, set category Shopping."
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Rule {
    pub id: Id,
    pub enabled: bool,
    pub priority: i64,
    pub field: MatchField,
    pub op: MatchOp,
    pub value: String,
    /// Optional amount bounds in the account's minor units (inclusive, on the signed amount).
    pub amount_min: Option<i64>,
    pub amount_max: Option<i64>,
    pub account_id: Option<Id>,
    pub set_category_id: Option<Id>,
    pub set_payee: Option<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BudgetMode {
    /// A spending limit per category per month.
    Monthly,
    /// Zero-based envelopes: assign every unit of income; balances roll over.
    Envelope,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum GoalKind {
    /// Save `target` by `target_date`.
    SaveByDate,
    /// Put aside `target` every month.
    Monthly,
    /// Reach a balance of `target` in an account.
    Balance,
}

impl GoalKind {
    pub fn as_str(self) -> &'static str {
        match self {
            GoalKind::SaveByDate => "save_by_date",
            GoalKind::Monthly => "monthly",
            GoalKind::Balance => "balance",
        }
    }
    pub fn parse(s: &str) -> GoalKind {
        match s {
            "monthly" => GoalKind::Monthly,
            "balance" => GoalKind::Balance,
            _ => GoalKind::SaveByDate,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Goal {
    pub id: Id,
    pub name: String,
    pub kind: GoalKind,
    pub target: i64,
    pub target_date: Option<NaiveDate>,
    pub category_id: Option<Id>,
    pub account_id: Option<Id>,
    pub archived: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Cadence {
    Weekly,
    Biweekly,
    Monthly,
    Quarterly,
    Yearly,
}

impl Cadence {
    pub fn as_str(self) -> &'static str {
        match self {
            Cadence::Weekly => "weekly",
            Cadence::Biweekly => "biweekly",
            Cadence::Monthly => "monthly",
            Cadence::Quarterly => "quarterly",
            Cadence::Yearly => "yearly",
        }
    }
    pub fn parse(s: &str) -> Cadence {
        match s {
            "weekly" => Cadence::Weekly,
            "biweekly" => Cadence::Biweekly,
            "quarterly" => Cadence::Quarterly,
            "yearly" => Cadence::Yearly,
            _ => Cadence::Monthly,
        }
    }
    pub fn label(self) -> &'static str {
        match self {
            Cadence::Weekly => "Weekly",
            Cadence::Biweekly => "Every 2 weeks",
            Cadence::Monthly => "Monthly",
            Cadence::Quarterly => "Quarterly",
            Cadence::Yearly => "Yearly",
        }
    }
    pub fn days(self) -> i64 {
        match self {
            Cadence::Weekly => 7,
            Cadence::Biweekly => 14,
            Cadence::Monthly => 30,
            Cadence::Quarterly => 91,
            Cadence::Yearly => 365,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RecurringStatus {
    Active,
    Ignored,
    Ended,
}

impl RecurringStatus {
    pub fn as_str(self) -> &'static str {
        match self {
            RecurringStatus::Active => "active",
            RecurringStatus::Ignored => "ignored",
            RecurringStatus::Ended => "ended",
        }
    }
    pub fn parse(s: &str) -> RecurringStatus {
        match s {
            "ignored" => RecurringStatus::Ignored,
            "ended" => RecurringStatus::Ended,
            _ => RecurringStatus::Active,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Recurring {
    pub id: Id,
    pub name: String,
    pub payee_id: Option<Id>,
    pub account_id: Option<Id>,
    pub category_id: Option<Id>,
    /// Typical amount (signed, account currency).
    pub amount: i64,
    pub currency: String,
    pub cadence: Cadence,
    pub next_date: NaiveDate,
    pub status: RecurringStatus,
    /// Found by detection rather than added by hand.
    pub detected: bool,
    pub remind: bool,
}

/// 1 `currency` = `rate` base currency, from `date` on.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Rate {
    pub currency: String,
    pub date: NaiveDate,
    pub rate: f64,
}

/// A manual account's value on a date (homes, cars, loans tracked by balance).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Valuation {
    pub id: Id,
    pub account_id: Id,
    pub date: NaiveDate,
    pub value: i64,
}

/// One past import, for the history list and undo.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ImportRecord {
    pub id: Id,
    pub account_id: Id,
    pub file_name: String,
    pub format: String,
    pub imported_at: String,
    pub rows: i64,
    pub added: i64,
    pub skipped: i64,
}

/// `YYYY-MM` month key.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub struct Month {
    pub year: i32,
    pub month: u32,
}

impl Month {
    pub fn of(date: NaiveDate) -> Month {
        use chrono::Datelike;
        Month { year: date.year(), month: date.month() }
    }
    pub fn new(year: i32, month: u32) -> Month {
        Month { year, month }
    }
    pub fn first_day(self) -> NaiveDate {
        NaiveDate::from_ymd_opt(self.year, self.month, 1).expect("valid month")
    }
    pub fn last_day(self) -> NaiveDate {
        self.next().first_day().pred_opt().expect("valid date")
    }
    pub fn next(self) -> Month {
        if self.month == 12 { Month::new(self.year + 1, 1) } else { Month::new(self.year, self.month + 1) }
    }
    pub fn prev(self) -> Month {
        if self.month == 1 { Month::new(self.year - 1, 12) } else { Month::new(self.year, self.month - 1) }
    }
    #[allow(clippy::should_implement_trait)]
    pub fn add(self, n: i32) -> Month {
        let idx = self.year * 12 + self.month as i32 - 1 + n;
        Month::new(idx.div_euclid(12), (idx.rem_euclid(12) + 1) as u32)
    }
    pub fn key(self) -> String {
        format!("{:04}-{:02}", self.year, self.month)
    }
    pub fn parse(s: &str) -> Option<Month> {
        let (y, m) = s.split_once('-')?;
        let m: u32 = m.get(..2).unwrap_or(m).parse().ok()?;
        let y: i32 = y.parse().ok()?;
        (1..=12).contains(&m).then_some(Month::new(y, m))
    }
    pub fn contains(self, d: NaiveDate) -> bool {
        Month::of(d) == self
    }
    /// "October 2026"
    pub fn label(self) -> String {
        format!("{} {}", MONTH_NAMES[(self.month - 1) as usize], self.year)
    }
    /// "Oct"
    pub fn short(self) -> &'static str {
        &MONTH_NAMES[(self.month - 1) as usize][..3]
    }
}

pub const MONTH_NAMES: [&str; 12] = [
    "January",
    "February",
    "March",
    "April",
    "May",
    "June",
    "July",
    "August",
    "September",
    "October",
    "November",
    "December",
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn months_step_and_bound() {
        let m = Month::new(2026, 12);
        assert_eq!(m.next(), Month::new(2027, 1));
        assert_eq!(Month::new(2026, 1).prev(), Month::new(2025, 12));
        assert_eq!(m.add(-13), Month::new(2025, 11));
        assert_eq!(m.add(14), Month::new(2028, 2));
        assert_eq!(Month::new(2024, 2).last_day(), NaiveDate::from_ymd_opt(2024, 2, 29).unwrap());
        assert_eq!(Month::parse("2026-03"), Some(Month::new(2026, 3)));
        assert_eq!(Month::parse("2026-13"), None);
        assert_eq!(m.label(), "December 2026");
        assert_eq!(m.short(), "Dec");
    }
}
