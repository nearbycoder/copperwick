//! The on-device categoriser. Two layers, both learning from the person's own choices:
//!
//! 1. **Merchant memory**: once you file a merchant under a category, its next transactions go
//!    there too (the strongest signal by far).
//! 2. **A naive Bayes text model** over words and character n-grams of the merchant and
//!    description, plus the amount's sign and size. It starts from a few hundred seed examples and
//!    re-weights towards your corrections (each correction counts 4× a seed example).
//!
//! Everything runs locally in microseconds per transaction; there is nothing to download. The
//! optional language model can be asked about what this model is unsure of (see `cw-ask`).

use std::collections::{HashMap, HashSet};
use std::hash::{Hash, Hasher};

use chrono::NaiveDate;
use serde::Serialize;

use crate::book::{Book, Change, ChangeSet};
use crate::defaults::SEED_EXAMPLES;
use crate::model::*;

const SEED_WEIGHT: f32 = 1.0;
const USER_WEIGHT: f32 = 4.0;
const ALPHA: f32 = 0.2;
/// Assign automatically at or above this confidence; below it, only suggest.
pub const AUTO_THRESHOLD: f32 = 0.6;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub enum Reason {
    /// You filed this merchant under this category before.
    Memory,
    /// The text model.
    Model,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
pub struct Prediction {
    pub category_id: Id,
    pub confidence: f32,
    pub reason: Reason,
}

#[derive(Clone, Debug, Default)]
struct MemoryEntry {
    counts: HashMap<Id, u32>,
    last: Option<(Id, NaiveDate)>,
}

#[derive(Clone, Debug, Default)]
pub struct Categorizer {
    classes: Vec<Id>,
    class_index: HashMap<Id, usize>,
    feature_counts: Vec<HashMap<u64, f32>>,
    class_totals: Vec<f32>,
    class_docs: Vec<f32>,
    vocab: HashSet<u64>,
    memory: HashMap<String, MemoryEntry>,
    /// How many of the person's own labels it has learned from.
    pub learned: usize,
}

// Sorted alphabetically for O(log n) binary search.
const STOP: &[&str] = &[
    "ach",
    "and",
    "ca",
    "card",
    "checkcard",
    "co",
    "com",
    "credit",
    "dbt",
    "debit",
    "fl",
    "for",
    "from",
    "id",
    "il",
    "inc",
    "llc",
    "ltd",
    "mastercard",
    "mc",
    "ny",
    "of",
    "online",
    "paypal",
    "pin",
    "pmt",
    "pos",
    "purchase",
    "recurring",
    "ref",
    "sp",
    "sq",
    "the",
    "to",
    "transaction",
    "trn",
    "tst",
    "tx",
    "us",
    "usa",
    "visa",
    "wa",
    "web",
    "www",
];

#[inline]
fn is_stop(w: &str) -> bool {
    STOP.binary_search(&w).is_ok()
}

#[inline]
fn hash_str(tag: u8, s: &str) -> u64 {
    let mut h = std::hash::DefaultHasher::new();
    tag.hash(&mut h);
    s.hash(&mut h);
    h.finish()
}

#[inline]
fn hash_bigram(a: &str, b: &str) -> u64 {
    let mut h = std::hash::DefaultHasher::new();
    b'b'.hash(&mut h);
    a.hash(&mut h);
    b' '.hash(&mut h);
    b.hash(&mut h);
    h.finish()
}

#[inline]
fn hash_ngram(n: u8, chars: &[char]) -> u64 {
    let mut h = std::hash::DefaultHasher::new();
    n.hash(&mut h);
    for &c in chars {
        c.hash(&mut h);
    }
    h.finish()
}

#[inline]
fn hash_amount_sign(neg: bool) -> u64 {
    let mut h = std::hash::DefaultHasher::new();
    b's'.hash(&mut h);
    neg.hash(&mut h);
    h.finish()
}

#[inline]
fn hash_amount_bucket(neg: bool, size: i64) -> u64 {
    let mut h = std::hash::DefaultHasher::new();
    b'a'.hash(&mut h);
    neg.hash(&mut h);
    size.hash(&mut h);
    h.finish()
}

fn clean_into(s: &str, out: &mut String) {
    for c in s.chars() {
        if c.is_ascii_digit() {
            continue;
        }
        if c.is_alphanumeric() || c == '&' || c == '\'' {
            out.push(c.to_ascii_lowercase());
        } else {
            out.push(' ');
        }
    }
}

/// The key merchant memory uses: the cleaned merchant name.
pub fn merchant_key(merchant: &str) -> String {
    let mut out = String::with_capacity(merchant.len());
    let mut need_space = false;
    for c in merchant.chars() {
        if c.is_ascii_digit() {
            continue;
        }
        if c.is_alphanumeric() || c == '&' || c == '\'' {
            if need_space && !out.is_empty() {
                out.push(' ');
            }
            need_space = false;
            out.push(c.to_ascii_lowercase());
        } else {
            need_space = true;
        }
    }
    out
}

#[derive(Default)]
struct FeatureScratch {
    padded: Vec<char>,
    extra: String,
    feats: Vec<u64>,
}

fn fill_features(m: &str, raw: &str, memo: &str, amount: i64, scratch: &mut FeatureScratch) {
    scratch.feats.clear();
    let mut words: Vec<&str> = Vec::with_capacity(8);
    for w in m.split_whitespace() {
        if is_stop(w) {
            continue;
        }
        words.push(w);
        if w.len() >= 2 {
            scratch.feats.push(hash_str(b'w', w));
        }
    }
    // Word pairs catch "whole foods", "gas station".
    for p in words.windows(2) {
        scratch.feats.push(hash_bigram(p[0], p[1]));
    }
    // Character 3- and 4-grams of the merchant, for spellings banks mangle.
    scratch.padded.clear();
    scratch.padded.push(' ');
    for (i, w) in words.iter().enumerate() {
        if i > 0 {
            scratch.padded.push(' ');
        }
        scratch.padded.extend(w.chars());
    }
    scratch.padded.push(' ');
    for n in [3usize, 4] {
        if scratch.padded.len() >= n {
            for g in scratch.padded.windows(n) {
                let start = g.iter().position(|c| !c.is_whitespace()).unwrap_or(g.len());
                let end = g.iter().rposition(|c| !c.is_whitespace()).map_or(start, |i| i + 1);
                let trimmed_len: usize = g[start..end].iter().map(|c| c.len_utf8()).sum();
                if trimmed_len >= 2 {
                    scratch.feats.push(hash_ngram(n as u8, g));
                }
            }
        }
    }
    scratch.extra.clear();
    clean_into(raw, &mut scratch.extra);
    if !memo.is_empty() {
        scratch.extra.push(' ');
        clean_into(memo, &mut scratch.extra);
    }
    let mut seen: HashSet<&str> = HashSet::new();
    for w in scratch.extra.split_whitespace() {
        if w.len() >= 3 && !is_stop(w) && seen.insert(w) {
            scratch.feats.push(hash_str(b'r', w));
        }
    }
    let neg = amount < 0;
    let size = ((amount.unsigned_abs() as f64 / 100.0).max(1.0).log10().floor() as i64).min(5);
    scratch.feats.push(hash_amount_sign(neg));
    scratch.feats.push(hash_amount_bucket(neg, size));
}

fn features(merchant: &str, raw: &str, memo: &str, amount: i64) -> Vec<u64> {
    let m = merchant_key(merchant);
    let mut scratch = FeatureScratch {
        padded: Vec::with_capacity(m.len() + 2),
        extra: String::with_capacity(raw.len() + memo.len() + 1),
        feats: Vec::with_capacity(48),
    };
    fill_features(&m, raw, memo, amount, &mut scratch);
    scratch.feats
}

impl Categorizer {
    fn class(&mut self, id: Id) -> usize {
        if let Some(i) = self.class_index.get(&id) {
            return *i;
        }
        self.classes.push(id);
        self.feature_counts.push(HashMap::new());
        self.class_totals.push(0.0);
        self.class_docs.push(0.0);
        let i = self.classes.len() - 1;
        self.class_index.insert(id, i);
        i
    }

    fn add_example(&mut self, feats: &[u64], category: Id, weight: f32) {
        let c = self.class(category);
        for f in feats {
            *self.feature_counts[c].entry(*f).or_insert(0.0) += weight;
            self.class_totals[c] += weight;
            self.vocab.insert(*f);
        }
        self.class_docs[c] += weight;
    }

    /// Build from the seed examples and every transaction the person categorised.
    pub fn train(book: &Book) -> Categorizer {
        let mut c = Categorizer::default();
        let cat_by_name: HashMap<String, (Id, bool)> =
            book.categories.iter().map(|cat| (cat.name.trim().to_ascii_lowercase(), (cat.id, cat.is_income))).collect();
        let mut scratch = FeatureScratch {
            padded: Vec::with_capacity(64),
            extra: String::with_capacity(128),
            feats: Vec::with_capacity(64),
        };
        for (text, cat_name) in SEED_EXAMPLES {
            if let Some(&(id, is_income)) = cat_by_name.get(&cat_name.trim().to_ascii_lowercase()) {
                let amount = if is_income { 100_000 } else { -2_500 };
                let m = merchant_key(text);
                fill_features(&m, text, "", amount, &mut scratch);
                c.add_example(&scratch.feats, id, SEED_WEIGHT);
            }
        }
        // Oldest first, so memory's "last" is the latest choice.
        for t in book.txns.iter().rev() {
            if t.category_source == CategorySource::User
                && let Some(cat) = t.category_id
                && book.category(cat).is_some()
            {
                let key = merchant_key(book.payee_name(t));
                fill_features(&key, &t.raw_payee, &t.memo, t.amount, &mut scratch);
                c.record_user_choice(key, &scratch.feats, cat, t.date);
            }
        }
        c
    }

    fn record_user_choice(&mut self, key: String, feats: &[u64], category: Id, date: NaiveDate) {
        self.add_example(feats, category, USER_WEIGHT);
        if !key.is_empty() {
            let e = self.memory.entry(key).or_default();
            *e.counts.entry(category).or_insert(0) += 1;
            if e.last.is_none_or(|(_, d)| date >= d) {
                e.last = Some((category, date));
            }
        }
        self.learned += 1;
    }

    /// Learn from one choice the person made.
    pub fn learn(&mut self, merchant: &str, raw: &str, memo: &str, amount: i64, category: Id, date: NaiveDate) {
        let key = merchant_key(merchant);
        let mut scratch = FeatureScratch {
            padded: Vec::with_capacity(key.len() + 2),
            extra: String::with_capacity(raw.len() + memo.len() + 1),
            feats: Vec::with_capacity(48),
        };
        fill_features(&key, raw, memo, amount, &mut scratch);
        self.record_user_choice(key, &scratch.feats, category, date);
    }

    /// Merchant memory lookup without running the text model.
    pub fn memory_predict(&self, merchant: &str) -> Option<Prediction> {
        let e = self.memory.get(&merchant_key(merchant))?;
        let total: u32 = e.counts.values().sum();
        let (last, _) = e.last?;
        let agree = e.counts.get(&last).copied().unwrap_or(0);
        // The latest choice wins when it's also the usual one (or the only one).
        if agree * 2 >= total {
            let confidence = if total >= 2 && agree == total { 0.97 } else { 0.9 };
            Some(Prediction { category_id: last, confidence, reason: Reason::Memory })
        } else {
            None
        }
    }

    /// Scores for every class, as probabilities summing to 1, best first.
    pub fn rank(&self, merchant: &str, raw: &str, memo: &str, amount: i64) -> Vec<(Id, f32)> {
        if self.classes.is_empty() {
            return vec![];
        }
        let mut feats = features(merchant, raw, memo, amount);
        // Unknown features carry no information; filter once outside the class loop.
        feats.retain(|f| self.vocab.contains(f));
        let known_count = feats.len();
        let v = self.vocab.len().max(1) as f32;
        let total_docs: f32 = self.class_docs.iter().sum::<f32>().max(1.0);
        let k = self.classes.len() as f32;
        let inv_alpha = 1.0 / ALPHA;
        let mut scores: Vec<f32> = (0..self.classes.len())
            .map(|c| {
                let prior = ((self.class_docs[c] + 1.0) / (total_docs + k)).ln() * 0.5;
                let denom = self.class_totals[c] + ALPHA * v;
                // Every known feature starts at the missing-feature log-prob; hits add only the delta.
                let mut s = prior + (ALPHA / denom).ln() * (known_count as f32);
                let counts = &self.feature_counts[c];
                if !counts.is_empty() {
                    for f in &feats {
                        if let Some(&n) = counts.get(f) {
                            s += ((n + ALPHA) * inv_alpha).ln();
                        }
                    }
                }
                s
            })
            .collect();
        // Soften: naive Bayes is famously over-confident with correlated n-grams.
        let known = known_count.max(1) as f32;
        let temp = (known / 6.0).max(1.0);
        let max = scores.iter().cloned().fold(f32::NEG_INFINITY, f32::max);
        let mut sum = 0.0;
        for s in &mut scores {
            *s = ((*s - max) / temp).exp();
            sum += *s;
        }
        let mut out: Vec<(Id, f32)> = self.classes.iter().zip(scores).map(|(id, s)| (*id, s / sum)).collect();
        out.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap_or(std::cmp::Ordering::Equal));
        out
    }

    pub fn predict(&self, merchant: &str, raw: &str, memo: &str, amount: i64) -> Option<Prediction> {
        if let Some(p) = self.memory_predict(merchant) {
            return Some(p);
        }
        let ranked = self.rank(merchant, raw, memo, amount);
        ranked.first().map(|(id, p)| Prediction { category_id: *id, confidence: *p, reason: Reason::Model })
    }

    /// Category suggestions for the picker: memory first, then the model's top `k`.
    pub fn suggestions(&self, merchant: &str, raw: &str, memo: &str, amount: i64, k: usize) -> Vec<Id> {
        let mut out = Vec::with_capacity(k);
        if let Some(p) = self.memory_predict(merchant) {
            out.push(p.category_id);
        }
        for (id, _) in self.rank(merchant, raw, memo, amount) {
            if out.len() >= k {
                break;
            }
            if !out.contains(&id) {
                out.push(id);
            }
        }
        out
    }

    /// Categorise the given transactions that have no category yet (or only a guess), assigning
    /// those at or above `threshold`. Rules are applied first by the caller.
    pub fn categorize(&self, book: &Book, txn_ids: &[Id], threshold: f32) -> ChangeSet {
        let mut cs = ChangeSet::default();
        for id in txn_ids {
            let Some(t) = book.txn(*id) else { continue };
            if t.is_transfer() || t.is_split() {
                continue;
            }
            if matches!(t.category_source, CategorySource::User | CategorySource::Rule) && t.category_id.is_some() {
                continue;
            }
            let Some(p) = self.predict(book.payee_name(t), &t.raw_payee, &t.memo, t.amount) else { continue };
            if book.category(p.category_id).is_none() {
                continue;
            }
            let mut nt = t.clone();
            if p.confidence >= threshold {
                nt.category_id = Some(p.category_id);
                nt.category_source = CategorySource::Ai;
                nt.category_confidence = Some(p.confidence);
            } else if t.category_source == CategorySource::Ai {
                // A previous guess the model no longer believes in.
                nt.category_id = None;
                nt.category_source = CategorySource::None;
                nt.category_confidence = None;
            }
            if &nt != t {
                cs.push(Change::Txn(Box::new(nt)));
            }
        }
        cs
    }
}

/// Accuracy of a categoriser on labelled examples: (correct, assigned, total).
pub fn evaluate(c: &Categorizer, examples: &[(String, String, i64, Id)], threshold: f32) -> (usize, usize, usize) {
    let mut correct = 0;
    let mut assigned = 0;
    for (merchant, raw, amount, truth) in examples {
        if let Some(p) = c.predict(merchant, raw, "", *amount)
            && p.confidence >= threshold
        {
            assigned += 1;
            if p.category_id == *truth {
                correct += 1;
            }
        }
    }
    (correct, assigned, examples.len())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::defaults::new_book;

    fn cat(b: &Book, n: &str) -> Id {
        b.category_named(n).unwrap().id
    }

    #[test]
    fn stop_words_are_strictly_sorted() {
        assert!(STOP.windows(2).all(|w| w[0] < w[1]), "STOP must stay strictly sorted for binary_search");
    }

    #[test]
    fn seeds_alone_get_common_merchants_right() {
        let b = new_book("USD", "2026-01-01");
        let c = Categorizer::train(&b);
        for (merchant, raw, amount, expected) in [
            ("Whole Foods Market", "WHOLE FOODS MKT #10234", -8_734, "Groceries"),
            ("Shell", "SHELL OIL 57444", -4_500, "Fuel"),
            ("Netflix", "NETFLIX.COM", -1_549, "Subscriptions"),
            ("Blue Bottle Coffee", "SQ *BLUE BOTTLE COFFEE", -575, "Coffee"),
            ("Acme Corp Payroll", "DIRECT DEP PAYROLL ACME CORP", 285_000, "Paycheck"),
            ("Walgreens", "WALGREENS #1234", -1_299, "Health & pharmacy"),
            ("Lyft", "LYFT *RIDE TUE 8PM", -1_850, "Rideshare & taxi"),
        ] {
            let p = c.predict(merchant, raw, "", amount).unwrap();
            assert_eq!(p.category_id, cat(&b, expected), "{merchant}: got {}", b.category_name(Some(p.category_id)));
        }
    }

    #[test]
    fn learns_from_a_single_correction() {
        let b = new_book("USD", "2026-01-01");
        let mut c = Categorizer::train(&b);
        let gifts = cat(&b, "Gifts & donations");
        // "Pemberton's" is unknown; the person files it under Gifts.
        let d = NaiveDate::from_ymd_opt(2026, 3, 1).unwrap();
        c.learn("Pemberton's", "PEMBERTONS 0042 PORTLAND OR", "", -3_200, gifts, d);
        let p = c.predict("Pemberton's", "PEMBERTONS 0099 PORTLAND OR", "", -4_100).unwrap();
        assert_eq!(p.category_id, gifts);
        assert_eq!(p.reason, Reason::Memory);
        assert!(p.confidence >= AUTO_THRESHOLD);
        // A later correction wins over the earlier one.
        let kids = cat(&b, "Kids");
        c.learn("Pemberton's", "PEMBERTONS", "", -1_000, kids, d.succ_opt().unwrap());
        assert_eq!(c.predict("Pemberton's", "", "", -1_000).unwrap().category_id, kids);
    }

    #[test]
    fn sample_data_accuracy_is_high() {
        use crate::sample;
        let book = sample::build(sample::SampleOptions::default());
        // Train on the person's labels from before the last 60 days, test on the last 60 days.
        let cutoff = sample::SAMPLE_TODAY - chrono::Duration::days(60);
        let mut train = book.clone();
        for t in &mut train.txns {
            if t.date >= cutoff {
                t.category_source = CategorySource::None;
            }
        }
        let c = Categorizer::train(&train);
        let test: Vec<(String, String, i64, Id)> = book
            .txns
            .iter()
            .filter(|t| {
                t.date >= cutoff
                    && t.category_source == CategorySource::User
                    && t.category_id.is_some()
                    && !t.is_transfer()
            })
            .map(|t| (book.payee_name(t).to_string(), t.raw_payee.clone(), t.amount, t.category_id.unwrap()))
            .collect();
        let (correct, assigned, total) = evaluate(&c, &test, AUTO_THRESHOLD);
        assert!(total > 50);
        let precision = correct as f64 / assigned.max(1) as f64;
        let coverage = assigned as f64 / total as f64;
        assert!(
            precision > 0.95 && coverage > 0.9,
            "precision {precision:.3} coverage {coverage:.3} ({correct}/{assigned}/{total})"
        );
    }
}
