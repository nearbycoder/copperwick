//! User rules: "when the payee contains X (and the amount is …), set category Y / rename the
//! payee". Rules run before the categoriser, highest priority first; the first match wins.

use crate::book::{Book, Change, ChangeSet, Table};
use crate::model::*;

fn field_text<'a>(book: &'a Book, rule: &Rule, t: &'a Transaction) -> &'a str {
    match rule.field {
        MatchField::Payee => book.payee_name(t),
        MatchField::Raw => &t.raw_payee,
        MatchField::Memo => &t.memo,
    }
}

/// Whether `rule` matches text and amount. Invalid regexes never match.
pub fn matches_text(rule: &Rule, text: &str, amount: i64, account_id: Id) -> bool {
    if !rule.enabled {
        return false;
    }
    if rule.account_id.is_some_and(|a| a != account_id) {
        return false;
    }
    if rule.amount_min.is_some_and(|m| amount < m) || rule.amount_max.is_some_and(|m| amount > m) {
        return false;
    }
    let value = rule.value.trim();
    if value.is_empty() {
        return false;
    }
    match rule.op {
        MatchOp::Contains => text.to_lowercase().contains(&value.to_lowercase()),
        MatchOp::Equals => text.trim().eq_ignore_ascii_case(value),
        MatchOp::StartsWith => text.trim().to_lowercase().starts_with(&value.to_lowercase()),
        MatchOp::Regex => regex::RegexBuilder::new(value)
            .case_insensitive(true)
            .size_limit(1 << 20)
            .build()
            .map(|re| re.is_match(text))
            .unwrap_or(false),
    }
}

pub fn matches(book: &Book, rule: &Rule, t: &Transaction) -> bool {
    matches_text(rule, field_text(book, rule, t), t.amount, t.account_id)
}

/// The first enabled rule (by priority) matching `t`.
pub fn first_match<'a>(book: &'a Book, t: &Transaction) -> Option<&'a Rule> {
    book.rules.iter().find(|r| matches(book, r, t))
}

/// Apply rules to the given transactions. `overwrite` also changes categories the person set.
pub fn apply(book: &Book, txn_ids: &[Id], overwrite: bool) -> ChangeSet {
    let mut cs = ChangeSet::default();
    let mut next_payee = book.next_id(Table::Payee);
    let mut new_payees: Vec<Payee> = vec![];
    for id in txn_ids {
        let Some(t) = book.txn(*id) else { continue };
        if t.is_transfer() || t.is_split() {
            continue;
        }
        if !overwrite && t.category_source == CategorySource::User {
            continue;
        }
        let Some(rule) = first_match(book, t) else { continue };
        let mut nt = t.clone();
        if let Some(c) = rule.set_category_id
            && book.category(c).is_some()
        {
            nt.category_id = Some(c);
            nt.category_source = CategorySource::Rule;
            nt.category_confidence = None;
        }
        if let Some(name) = rule.set_payee.as_deref().map(str::trim).filter(|n| !n.is_empty()) {
            let pid = book
                .payee_named(name)
                .or_else(|| new_payees.iter().find(|p| p.name.eq_ignore_ascii_case(name)).map(|p| p.id));
            let pid = pid.unwrap_or_else(|| {
                let p = Payee { id: next_payee, name: name.to_string() };
                next_payee += 1;
                new_payees.push(p.clone());
                cs.push(Change::Payee(p));
                next_payee - 1
            });
            nt.payee_id = Some(pid);
        }
        if &nt != t {
            cs.push(Change::Txn(Box::new(nt)));
        }
    }
    cs
}

/// Transactions an edited or new rule would change (for the rule editor's live preview).
pub fn preview<'a>(book: &'a Book, rule: &Rule, limit: usize) -> (usize, Vec<&'a Transaction>) {
    let all: Vec<&Transaction> = book.txns.iter().filter(|t| !t.is_transfer() && matches(book, rule, t)).collect();
    let n = all.len();
    (n, all.into_iter().take(limit).collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rule(op: MatchOp, value: &str) -> Rule {
        Rule {
            id: 1,
            enabled: true,
            priority: 0,
            field: MatchField::Payee,
            op,
            value: value.into(),
            amount_min: None,
            amount_max: None,
            account_id: None,
            set_category_id: Some(1),
            set_payee: None,
        }
    }

    #[test]
    fn match_operators() {
        assert!(matches_text(&rule(MatchOp::Contains, "coffee"), "Blue Bottle Coffee", -500, 1));
        assert!(!matches_text(&rule(MatchOp::Contains, "tea"), "Blue Bottle Coffee", -500, 1));
        assert!(matches_text(&rule(MatchOp::Equals, "safeway"), " Safeway ", -500, 1));
        assert!(matches_text(&rule(MatchOp::StartsWith, "amzn"), "AMZN Mktp US", -500, 1));
        assert!(matches_text(&rule(MatchOp::Regex, r"^uber\s*(trip|eats)?$"), "Uber Trip", -500, 1));
        assert!(!matches_text(&rule(MatchOp::Regex, r"(unclosed"), "anything", -500, 1));
        let mut r = rule(MatchOp::Contains, "rent");
        r.amount_max = Some(-100_000);
        assert!(matches_text(&r, "Rent", -150_000, 1));
        assert!(!matches_text(&r, "Rent", -5_000, 1));
        r.enabled = false;
        assert!(!matches_text(&r, "Rent", -150_000, 1));
    }
}
