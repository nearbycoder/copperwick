//! User rules: "when the payee contains X (and the amount is …), set category Y / rename the
//! payee". Rules run before the categoriser, highest priority first; the first match wins.

use std::collections::HashMap;

use crate::book::{Book, Change, ChangeSet, Table};
use crate::model::*;

fn field_text<'a>(book: &'a Book, field: MatchField, t: &'a Transaction) -> &'a str {
    match field {
        MatchField::Payee => book.payee_name(t),
        MatchField::Raw => &t.raw_payee,
        MatchField::Memo => &t.memo,
    }
}

/// Validate a regex pattern using the same builder and limits as rule matching.
pub fn validate_regex(pattern: &str) -> Result<(), String> {
    let p = pattern.trim();
    if p.is_empty() {
        return Ok(());
    }
    regex::RegexBuilder::new(p)
        .case_insensitive(true)
        .size_limit(1 << 20)
        .build()
        .map(|_| ())
        .map_err(|e| e.to_string())
}

#[inline]
fn contains_ascii_ci(haystack: &str, needle_lower: &str) -> bool {
    let h = haystack.as_bytes();
    let n = needle_lower.as_bytes();
    if n.is_empty() {
        return true;
    }
    if h.len() < n.len() {
        return false;
    }
    h.windows(n.len()).any(|w| w.eq_ignore_ascii_case(n))
}

#[inline]
fn starts_with_ascii_ci(haystack: &str, needle_lower: &str) -> bool {
    let h = haystack.as_bytes();
    let n = needle_lower.as_bytes();
    h.len() >= n.len() && h[..n.len()].eq_ignore_ascii_case(n)
}

enum CompiledMatcher {
    Contains { needle: String, ascii: bool },
    Equals { needle: String },
    StartsWith { needle: String, ascii: bool },
    Regex(regex::Regex),
}

/// A pre-compiled single rule, avoiding repeated lowercasing and regex compilation.
pub struct CompiledRule<'a> {
    pub rule: &'a Rule,
    matcher: CompiledMatcher,
}

impl<'a> CompiledRule<'a> {
    /// Returns `None` if the rule is disabled, has an empty value, or has an invalid regex.
    pub fn compile(rule: &'a Rule) -> Option<Self> {
        if !rule.enabled {
            return None;
        }
        let value = rule.value.trim();
        if value.is_empty() {
            return None;
        }
        let matcher = match rule.op {
            MatchOp::Contains => {
                let needle = value.to_lowercase();
                let ascii = needle.is_ascii();
                CompiledMatcher::Contains { needle, ascii }
            }
            MatchOp::Equals => CompiledMatcher::Equals { needle: value.to_string() },
            MatchOp::StartsWith => {
                let needle = value.to_lowercase();
                let ascii = needle.is_ascii();
                CompiledMatcher::StartsWith { needle, ascii }
            }
            MatchOp::Regex => {
                let re = regex::RegexBuilder::new(value).case_insensitive(true).size_limit(1 << 20).build().ok()?;
                CompiledMatcher::Regex(re)
            }
        };
        Some(Self { rule, matcher })
    }

    pub fn matches_text(&self, text: &str, amount: i64, account_id: Id) -> bool {
        if self.rule.account_id.is_some_and(|a| a != account_id) {
            return false;
        }
        if self.rule.amount_min.is_some_and(|m| amount < m) || self.rule.amount_max.is_some_and(|m| amount > m) {
            return false;
        }
        match &self.matcher {
            CompiledMatcher::Contains { needle, ascii } => {
                if *ascii && text.is_ascii() {
                    contains_ascii_ci(text, needle)
                } else {
                    text.to_lowercase().contains(needle.as_str())
                }
            }
            CompiledMatcher::Equals { needle } => text.trim().eq_ignore_ascii_case(needle),
            CompiledMatcher::StartsWith { needle, ascii } => {
                let t = text.trim();
                if *ascii && t.is_ascii() {
                    starts_with_ascii_ci(t, needle)
                } else {
                    t.to_lowercase().starts_with(needle.as_str())
                }
            }
            CompiledMatcher::Regex(re) => re.is_match(text),
        }
    }

    pub fn matches(&self, book: &Book, t: &Transaction) -> bool {
        self.matches_text(field_text(book, self.rule.field, t), t.amount, t.account_id)
    }
}

/// Pre-compiled list of enabled, valid rules in priority order.
pub struct CompiledRules<'a> {
    rules: Vec<CompiledRule<'a>>,
}

impl<'a> CompiledRules<'a> {
    pub fn compile(rules: &'a [Rule]) -> Self {
        Self { rules: rules.iter().filter_map(CompiledRule::compile).collect() }
    }

    pub fn first_match(&self, book: &Book, t: &Transaction) -> Option<&'a Rule> {
        self.rules.iter().find(|r| r.matches(book, t)).map(|r| r.rule)
    }

    pub fn first_match_fields(
        &self,
        payee: &str,
        raw: &str,
        memo: &str,
        amount: i64,
        account_id: Id,
    ) -> Option<&'a Rule> {
        self.rules
            .iter()
            .find(|r| {
                let text = match r.rule.field {
                    MatchField::Payee => payee,
                    MatchField::Raw => raw,
                    MatchField::Memo => memo,
                };
                r.matches_text(text, amount, account_id)
            })
            .map(|r| r.rule)
    }
}

/// Whether `rule` matches text and amount. Invalid regexes never match.
pub fn matches_text(rule: &Rule, text: &str, amount: i64, account_id: Id) -> bool {
    CompiledRule::compile(rule).is_some_and(|c| c.matches_text(text, amount, account_id))
}

pub fn matches(book: &Book, rule: &Rule, t: &Transaction) -> bool {
    matches_text(rule, field_text(book, rule.field, t), t.amount, t.account_id)
}

/// The first enabled rule (by priority) matching `t`.
pub fn first_match<'a>(book: &'a Book, t: &Transaction) -> Option<&'a Rule> {
    book.rules.iter().find(|r| matches(book, r, t))
}

/// Apply rules to the given transactions. `overwrite` also changes categories the person set.
pub fn apply(book: &Book, txn_ids: &[Id], overwrite: bool) -> ChangeSet {
    let mut cs = ChangeSet::default();
    let compiled = CompiledRules::compile(&book.rules);
    if compiled.rules.is_empty() {
        return cs;
    }
    let mut next_payee = book.next_id(Table::Payee);
    let mut new_payees: HashMap<String, Id> = HashMap::new();
    for id in txn_ids {
        let Some(t) = book.txn(*id) else { continue };
        if t.is_transfer() || t.is_split() {
            continue;
        }
        if !overwrite && t.category_source == CategorySource::User {
            continue;
        }
        let Some(rule) = compiled.first_match(book, t) else { continue };
        let mut nt = t.clone();
        if let Some(c) = rule.set_category_id
            && book.category(c).is_some()
        {
            nt.category_id = Some(c);
            nt.category_source = CategorySource::Rule;
            nt.category_confidence = None;
        }
        if let Some(name) = rule.set_payee.as_deref().map(str::trim).filter(|n| !n.is_empty()) {
            let pid = book.payee_named(name).or_else(|| {
                let key = name.to_lowercase();
                if let Some(&id) = new_payees.get(&key) {
                    Some(id)
                } else {
                    let p = Payee { id: next_payee, name: name.to_string() };
                    let pid = p.id;
                    next_payee += 1;
                    new_payees.insert(key, pid);
                    cs.push(Change::Payee(p));
                    Some(pid)
                }
            });
            nt.payee_id = pid;
        }
        if &nt != t {
            cs.push(Change::Txn(Box::new(nt)));
        }
    }
    cs
}

/// Transactions an edited or new rule would change (for the rule editor's live preview).
pub fn preview<'a>(book: &'a Book, rule: &Rule, limit: usize) -> (usize, Vec<&'a Transaction>) {
    let Some(compiled) = CompiledRule::compile(rule) else {
        return (0, Vec::new());
    };
    let mut count = 0usize;
    let mut sample = Vec::with_capacity(limit.min(32));
    for t in &book.txns {
        if !t.is_transfer() && compiled.matches(book, t) {
            count += 1;
            if sample.len() < limit {
                sample.push(t);
            }
        }
    }
    (count, sample)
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
        assert!(validate_regex(r"^uber\s*(trip|eats)?$").is_ok());
        assert!(validate_regex("*invalid").is_err());
        assert!(validate_regex("(unclosed").is_err());
    }
}
