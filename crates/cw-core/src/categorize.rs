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

const STOP: &[&str] = &[
    "pos",
    "debit",
    "credit",
    "card",
    "purchase",
    "ach",
    "the",
    "and",
    "inc",
    "llc",
    "ltd",
    "co",
    "com",
    "www",
    "online",
    "web",
    "pmt",
    "trn",
    "ref",
    "id",
    "us",
    "usa",
    "ca",
    "ny",
    "tx",
    "fl",
    "wa",
    "il",
    "visa",
    "mastercard",
    "mc",
    "checkcard",
    "recurring",
    "transaction",
    "dbt",
    "pin",
    "sq",
    "tst",
    "sp",
    "paypal",
    "of",
    "to",
    "from",
    "for",
];

fn hash(s: &str) -> u64 {
    let mut h = std::hash::DefaultHasher::new();
    s.hash(&mut h);
    h.finish()
}

fn clean(s: &str) -> String {
    s.chars()
        .map(|c| if c.is_alphanumeric() || c == '&' || c == '\'' { c.to_ascii_lowercase() } else { ' ' })
        .filter(|c| !c.is_ascii_digit())
        .collect()
}

/// The key merchant memory uses: the cleaned merchant name.
pub fn merchant_key(merchant: &str) -> String {
    clean(merchant).split_whitespace().collect::<Vec<_>>().join(" ")
}

fn features(merchant: &str, raw: &str, memo: &str, amount: i64) -> Vec<u64> {
    let mut f = Vec::with_capacity(48);
    let m = merchant_key(merchant);
    for w in m.split_whitespace().filter(|w| w.len() >= 2 && !STOP.contains(w)) {
        f.push(hash(&format!("w:{w}")));
    }
    // Word pairs catch "whole foods", "gas station".
    let words: Vec<&str> = m.split_whitespace().filter(|w| !STOP.contains(w)).collect();
    for p in words.windows(2) {
        f.push(hash(&format!("b:{} {}", p[0], p[1])));
    }
    // Character 3- and 4-grams of the merchant, for spellings banks mangle.
    let padded: Vec<char> = format!(" {} ", words.join(" ")).chars().collect();
    for n in [3usize, 4] {
        if padded.len() >= n {
            for g in padded.windows(n) {
                let s: String = g.iter().collect();
                if s.trim().len() >= 2 {
                    f.push(hash(&format!("g{n}:{s}")));
                }
            }
        }
    }
    let extra = clean(&format!("{raw} {memo}"));
    let mut seen = HashSet::new();
    for w in extra.split_whitespace().filter(|w| w.len() >= 3 && !STOP.contains(w)) {
        if seen.insert(w.to_string()) {
            f.push(hash(&format!("r:{w}")));
        }
    }
    let sign = if amount < 0 { "out" } else { "in" };
    let size = ((amount.unsigned_abs() as f64 / 100.0).max(1.0).log10().floor() as i64).min(5);
    f.push(hash(&format!("a:{sign}")));
    f.push(hash(&format!("a:{sign}:{size}")));
    f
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
        for (text, cat_name) in SEED_EXAMPLES {
            if let Some(cat) = book.category_named(cat_name) {
                let income = cat.is_income;
                let amount = if income { 100_000 } else { -2_500 };
                c.add_example(&features(text, text, "", amount), cat.id, SEED_WEIGHT);
            }
        }
        // Oldest first, so memory's "last" is the latest choice.
        for t in book.txns.iter().rev() {
            if t.category_source == CategorySource::User
                && let Some(cat) = t.category_id
                && book.category(cat).is_some()
            {
                c.learn(book.payee_name(t), &t.raw_payee, &t.memo, t.amount, cat, t.date);
            }
        }
        c
    }

    /// Learn from one choice the person made.
    pub fn learn(&mut self, merchant: &str, raw: &str, memo: &str, amount: i64, category: Id, date: NaiveDate) {
        let feats = features(merchant, raw, memo, amount);
        self.add_example(&feats, category, USER_WEIGHT);
        let key = merchant_key(merchant);
        if !key.is_empty() {
            let e = self.memory.entry(key).or_default();
            *e.counts.entry(category).or_insert(0) += 1;
            if e.last.is_none_or(|(_, d)| date >= d) {
                e.last = Some((category, date));
            }
        }
        self.learned += 1;
    }

    /// Scores for every class, as probabilities summing to 1, best first.
    pub fn rank(&self, merchant: &str, raw: &str, memo: &str, amount: i64) -> Vec<(Id, f32)> {
        if self.classes.is_empty() {
            return vec![];
        }
        let feats = features(merchant, raw, memo, amount);
        let v = self.vocab.len().max(1) as f32;
        let total_docs: f32 = self.class_docs.iter().sum::<f32>().max(1.0);
        let k = self.classes.len() as f32;
        let mut scores: Vec<f32> = (0..self.classes.len())
            .map(|c| {
                let prior = ((self.class_docs[c] + 1.0) / (total_docs + k)).ln() * 0.5;
                let denom = self.class_totals[c] + ALPHA * v;
                let mut s = prior;
                for f in &feats {
                    // Unknown features carry no information; skip them for every class alike.
                    if !self.vocab.contains(f) {
                        continue;
                    }
                    let n = self.feature_counts[c].get(f).copied().unwrap_or(0.0);
                    s += ((n + ALPHA) / denom).ln();
                }
                s
            })
            .collect();
        // Soften: naive Bayes is famously over-confident with correlated n-grams.
        let known = feats.iter().filter(|f| self.vocab.contains(f)).count().max(1) as f32;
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
        if let Some(e) = self.memory.get(&merchant_key(merchant)) {
            let total: u32 = e.counts.values().sum();
            if let Some((last, _)) = e.last {
                let agree = e.counts.get(&last).copied().unwrap_or(0);
                // The latest choice wins when it's also the usual one (or the only one).
                if agree * 2 >= total {
                    let confidence = if total >= 2 && agree == total { 0.97 } else { 0.9 };
                    return Some(Prediction { category_id: last, confidence, reason: Reason::Memory });
                }
            }
        }
        let ranked = self.rank(merchant, raw, memo, amount);
        ranked.first().map(|(id, p)| Prediction { category_id: *id, confidence: *p, reason: Reason::Model })
    }

    /// Category suggestions for the picker: memory first, then the model's top `k`.
    pub fn suggestions(&self, merchant: &str, raw: &str, memo: &str, amount: i64, k: usize) -> Vec<Id> {
        let mut out = vec![];
        if let Some(Prediction { category_id, reason: Reason::Memory, .. }) = self.predict(merchant, raw, memo, amount)
        {
            out.push(category_id);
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
