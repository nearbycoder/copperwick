//! Keep what the question actually supports in a plan the model wrote. Small models sometimes add
//! a filter nobody asked for ("at Metro Transit" for an electricity question) or group a total by
//! month; the rule-based parser's vocabulary decides what the question really mentions.

use chrono::Duration;

use crate::exec::validate;
use crate::parse::{Context, SYNONYMS, find_words, norm, variants};
use crate::{GroupBy, Measure, Plan, Sort};

/// Use the rule-based parse without asking the model at or above this confidence.
pub const RULES_CONFIDENT: f32 = 0.8;

fn mentions(q: &str, phrase: &str) -> bool {
    let p = norm(phrase);
    find_words(q, p.trim()).is_some()
}

fn category_mentioned(q: &str, name: &str) -> bool {
    if variants(name).iter().any(|v| mentions(q, v)) {
        return true;
    }
    SYNONYMS
        .iter()
        .filter(|(n, _)| n.eq_ignore_ascii_case(name))
        .flat_map(|(_, syns)| syns.iter())
        .any(|s| mentions(q, s))
}

fn merchant_mentioned(q: &str, name: &str) -> bool {
    if mentions(q, name) {
        return true;
    }
    norm(name).split_whitespace().filter(|w| w.len() >= 4).any(|w| mentions(q, w))
}

fn account_mentioned(q: &str, name: &str) -> bool {
    if mentions(q, name) {
        return true;
    }
    let lower = name.to_lowercase();
    ["checking", "savings", "visa", "credit card", "card", "euro", "cash"]
        .iter()
        .any(|kw| lower.contains(kw) && mentions(q, kw))
        || norm(name).split_whitespace().filter(|w| w.len() >= 5).any(|w| mentions(q, w))
}

fn asks_for_grouping(q: &str) -> bool {
    [
        " by ",
        " each ",
        " per ",
        " which ",
        " top ",
        " most ",
        " breakdown",
        " break down",
        " where ",
        " what categories",
        " what merchants",
        " what stores",
        " what shops",
        " month by month",
        " trend",
    ]
    .iter()
    .any(|w| q.contains(w))
}

pub fn ground(plan: Plan, question: &str, ctx: &Context) -> (Plan, Vec<String>) {
    let (mut plan, mut notes) = validate(plan, ctx);
    let q = norm(question);
    let before = plan.filters.clone();
    plan.filters.merchants.retain(|m| merchant_mentioned(&q, m));
    plan.filters.categories.retain(|c| category_mentioned(&q, c));
    plan.filters.groups.retain(|g| mentions(&q, g));
    plan.filters.accounts.retain(|a| account_mentioned(&q, a));
    for (what, a, b) in [
        ("merchant", &before.merchants, &plan.filters.merchants),
        ("category", &before.categories, &plan.filters.categories),
        ("account", &before.accounts, &plan.filters.accounts),
    ] {
        for x in a.iter().filter(|x| !b.contains(x)) {
            notes.push(format!("Ignored the {what} “{x}”, which the question doesn't mention."));
        }
    }
    if plan.measure != Measure::Transactions
        && plan.group_by.is_some()
        && (!asks_for_grouping(&q) || plan.periods.len() > 1 && plan.group_by == Some(GroupBy::Month))
    {
        plan.group_by = None;
        plan.limit = None;
    }
    if plan.group_by.is_none() && plan.measure != Measure::Transactions {
        plan.limit = None;
    }
    if q.contains(" since ") && plan.periods.len() == 1 {
        let p = &mut plan.periods[0];
        p.end = ctx.today;
        if !p.label.starts_with("Since") {
            p.label = format!("Since {}", p.label);
        }
    }
    let wants_list = ["biggest", "largest", "most expensive"].iter().any(|w| q.contains(w))
        && ["purchases", "transactions", "charges", "payments", "things", "buys"].iter().any(|w| q.contains(w));
    if wants_list && plan.group_by.is_none() {
        plan.measure = Measure::Transactions;
        plan.sort = Sort::AmountDesc;
        plan.limit = Some(plan.limit.unwrap_or(10));
    }
    if plan.periods.is_empty() {
        let today = ctx.today;
        plan.periods.push(crate::Period {
            label: "Last 30 days".into(),
            start: today - Duration::days(29),
            end: today,
        });
        notes.push("The model didn't give a period, so this covers the last 30 days.".into());
    }
    (plan, notes)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::parse::parse;
    use crate::{Filters, Period};
    use chrono::NaiveDate;

    fn ctx() -> Context {
        Context {
            today: NaiveDate::from_ymd_opt(2026, 11, 28).unwrap(),
            categories: ["Groceries", "Restaurants", "Utilities", "Paycheck", "Other income", "Shopping", "Travel"]
                .map(String::from)
                .to_vec(),
            groups: vec!["Food".into()],
            merchants: ["Metro Transit", "Parcel & Co.", "Brightline Energy"].map(String::from).to_vec(),
            accounts: vec!["Everyday Checking".into()],
        }
    }

    fn period(m: u32) -> Period {
        let d = NaiveDate::from_ymd_opt(2026, m, 1).unwrap();
        Period { label: format!("M{m}"), start: d, end: d + Duration::days(27) }
    }

    #[test]
    fn drops_filters_the_question_never_mentions() {
        let plan = Plan {
            measure: Measure::Spending,
            filters: Filters {
                categories: vec!["Utilities".into()],
                merchants: vec!["Metro Transit".into()],
                ..Default::default()
            },
            periods: vec![period(9), period(3)],
            group_by: Some(GroupBy::Month),
            limit: Some(1),
            sort: Sort::AmountDesc,
        };
        let (p, notes) = ground(plan, "Did my electricity bill go up this autumn compared with spring?", &ctx());
        assert_eq!(p.filters.categories, vec!["Utilities"]);
        assert!(p.filters.merchants.is_empty());
        assert_eq!(p.group_by, None);
        assert!(notes.iter().any(|n| n.contains("Metro Transit")));
    }

    #[test]
    fn keeps_mentioned_merchants_and_fixes_lists_and_since() {
        let plan = Plan {
            measure: Measure::Transactions,
            filters: Filters {
                categories: vec!["Other income".into()],
                merchants: vec!["Parcel & Co.".into()],
                ..Default::default()
            },
            periods: vec![period(10)],
            group_by: None,
            limit: None,
            sort: Sort::AmountDesc,
        };
        let (p, _) = ground(plan, "Show me everything I bought at Parcel & Co. in October", &ctx());
        assert_eq!(p.filters.merchants, vec!["Parcel & Co."]);
        assert!(p.filters.categories.is_empty());
        let plan = Plan {
            measure: Measure::Spending,
            filters: Filters::default(),
            periods: vec![period(8)],
            group_by: Some(GroupBy::Merchant),
            limit: Some(5),
            sort: Sort::AmountDesc,
        };
        let (p, _) = ground(plan, "Which shops got the most of my money since August?", &ctx());
        assert_eq!(p.periods[0].end, NaiveDate::from_ymd_opt(2026, 11, 28).unwrap());
        assert_eq!(p.group_by, Some(GroupBy::Merchant));
    }

    #[test]
    fn rules_now_understand_more() {
        let c = ctx();
        let p = parse("How much came in from my job in 2026?", &c);
        assert_eq!(p.plan.measure, Measure::Income);
        assert_eq!(p.plan.filters.categories, vec!["Paycheck"]);
        assert!(p.confidence >= RULES_CONFIDENT, "{p:?}");
        let p = parse("How much did we blow on takeout and restaurants over the summer?", &c);
        assert_eq!(p.plan.periods[0].label, "Summer 2026");
        assert_eq!(p.plan.filters.categories, vec!["Restaurants"]);
        let p = parse("Am I spending more on fuel lately?", &c);
        assert_eq!(p.plan.periods[0].label, "Last 90 days");
    }
}
