//! Plain-English questions about your money, answered from the local database.
//!
//! A question becomes a [`Plan`] — a small, closed query language — either by the rule-based
//! parser ([`parse`]) or by the on-device model, whose output is constrained by a grammar to
//! exactly this JSON shape ([`prompt`]). The plan is validated against the ledger's own category,
//! merchant and account names, then [`compile`]d into parameterised `SELECT`s over the read-only
//! `qa_*` views and run on a connection that cannot write (read-only open, `query_only`, and an
//! authorizer that denies everything but reading those views). The model never writes SQL and
//! never sees a connection. The [`Answer`] keeps the plan, the SQL and the matching transactions
//! so the app can show its work.

#![forbid(unsafe_code)]

use chrono::NaiveDate;
use serde::{Deserialize, Serialize};

pub mod answer;
pub mod compile;
pub mod exec;
pub mod ground;
pub mod parse;
pub mod prompt;

pub use answer::{Answer, AnswerRow};
pub use compile::{CompiledQuery, compile};
pub use exec::{AskError, run};
pub use ground::{RULES_CONFIDENT, ground};
pub use parse::{Context, Parsed, parse};

/// What to compute.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Measure {
    /// Money out, net of refunds, leaving out transfers and income.
    Spending,
    /// Money in (income categories, plus uncategorised money in), leaving out transfers.
    Income,
    /// Income minus spending.
    Net,
    /// Number of matching transactions.
    Count,
    /// Spending per month on average over each period.
    AveragePerMonth,
    /// The matching transactions themselves.
    Transactions,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum GroupBy {
    Category,
    Merchant,
    Month,
    Account,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Sort {
    #[default]
    AmountDesc,
    AmountAsc,
    DateDesc,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Filters {
    /// Category names (exact names from the ledger after validation).
    #[serde(default)]
    pub categories: Vec<String>,
    /// Category group names.
    #[serde(default)]
    pub groups: Vec<String>,
    /// Merchant (payee) names; matched case-insensitively as substrings.
    #[serde(default)]
    pub merchants: Vec<String>,
    #[serde(default)]
    pub accounts: Vec<String>,
    /// Words to find in the description or memo.
    #[serde(default)]
    pub text: Option<String>,
    /// Bounds on the size of each transaction, in major units of the base currency (e.g. 100.0
    /// for "over $100"), applied to the absolute amount.
    #[serde(default)]
    pub min_amount: Option<f64>,
    #[serde(default)]
    pub max_amount: Option<f64>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Period {
    /// "October 2026", "Last 30 days".
    pub label: String,
    pub start: NaiveDate,
    pub end: NaiveDate,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Plan {
    pub measure: Measure,
    #[serde(default)]
    pub filters: Filters,
    /// One period, or several to compare (oldest last is fine; answers keep this order).
    pub periods: Vec<Period>,
    #[serde(default)]
    pub group_by: Option<GroupBy>,
    #[serde(default)]
    pub limit: Option<u32>,
    #[serde(default)]
    pub sort: Sort,
}

impl Plan {
    /// A one-line, human description: "Spending · Groceries · Oct 2026 vs Sep 2026".
    pub fn describe(&self) -> String {
        let mut parts = vec![match self.measure {
            Measure::Spending => "Spending".to_string(),
            Measure::Income => "Income".to_string(),
            Measure::Net => "Income minus spending".to_string(),
            Measure::Count => "Number of transactions".to_string(),
            Measure::AveragePerMonth => "Average spending per month".to_string(),
            Measure::Transactions => "Transactions".to_string(),
        }];
        let f = &self.filters;
        let mut what = vec![];
        what.extend(f.categories.iter().cloned());
        what.extend(f.groups.iter().map(|g| format!("{g} (group)")));
        what.extend(f.merchants.iter().map(|m| format!("at {m}")));
        what.extend(f.accounts.iter().map(|a| format!("in {a}")));
        if let Some(t) = &f.text {
            what.push(format!("mentioning “{t}”"));
        }
        if let Some(m) = f.min_amount {
            what.push(format!("over {m:.2}"));
        }
        if let Some(m) = f.max_amount {
            what.push(format!("under {m:.2}"));
        }
        if !what.is_empty() {
            parts.push(what.join(", "));
        }
        if let Some(g) = self.group_by {
            parts.push(format!(
                "by {}",
                match g {
                    GroupBy::Category => "category",
                    GroupBy::Merchant => "merchant",
                    GroupBy::Month => "month",
                    GroupBy::Account => "account",
                }
            ));
        }
        if let Some(l) = self.limit {
            parts.push(format!("top {l}"));
        }
        parts.push(self.periods.iter().map(|p| p.label.clone()).collect::<Vec<_>>().join(" vs "));
        parts.join(" · ")
    }
}
