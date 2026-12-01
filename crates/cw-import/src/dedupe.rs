//! Duplicate detection: which incoming rows are already in the account.

use std::collections::{HashMap, HashSet};

use serde::{Deserialize, Serialize};

use crate::merchant::normalize_merchant;
use crate::text::{contains_words, fold_key};
use crate::{LedgerTxn, RawTxn};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum DuplicateReason {
    /// Same bank transaction id (OFX FITID / reference column).
    SameBankId,
    /// Same amount, date within a few days, similar description.
    SameAmountNearDate { day_gap: i64, payee_similarity: f32 },
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct DuplicateMatch {
    /// Index into the incoming slice.
    pub incoming: usize,
    /// `LedgerTxn::id` of the existing transaction.
    pub existing_id: i64,
    /// 0.0–1.0. The wizard pre-skips matches ≥ 0.9 and asks about the rest.
    pub confidence: f32,
    pub reason: DuplicateReason,
}

/// Largest date difference (days) for a match without a shared bank id.
pub const DUPLICATE_MAX_DAY_GAP: i64 = 3;
/// Weakest match reported.
const MIN_CONFIDENCE: f32 = 0.5;
/// Candidates kept per incoming row, so thousands of same-amount rows stay fast.
const MAX_CANDIDATES_PER_ROW: usize = 32;

/// (confidence, day gap, incoming index, existing index, reason, tie rank).
type Candidate = (f32, i64, usize, usize, DuplicateReason, usize);

/// Keep only the best candidates of the row whose candidates start at `from`. Ties are ordered
/// by `rank`, a rotation that makes incoming row *i* prefer the *i*-th same-amount row, so a
/// run of identical rows still pairs up one to one.
fn keep_best(candidates: &mut Vec<Candidate>, from: usize) {
    if candidates.len() - from > MAX_CANDIDATES_PER_ROW {
        candidates[from..]
            .sort_by(|a, b| b.0.total_cmp(&a.0).then(a.1.cmp(&b.1)).then(a.5.cmp(&b.5)));
        candidates.truncate(from + MAX_CANDIDATES_PER_ROW);
    }
}

/// The comparison key of a payee: the cleaned merchant name, folded.
pub(crate) fn payee_key(payee: &str) -> String {
    fold_key(&normalize_merchant(payee))
}

/// 0.0–1.0 similarity of two payee keys (from [`payee_key`]): word overlap or letter-trigram
/// overlap, whichever is higher; one name containing the other scores 0.9.
pub(crate) fn key_similarity(a: &str, b: &str) -> f32 {
    if a.is_empty() || b.is_empty() {
        return 0.0;
    }
    if a == b {
        return 1.0;
    }
    if contains_words(a, b) || contains_words(b, a) {
        return 0.9;
    }
    let wa: HashSet<&str> = a.split(' ').collect();
    let wb: HashSet<&str> = b.split(' ').collect();
    let words = wa.intersection(&wb).count() as f32 / wa.union(&wb).count().max(1) as f32;
    let tri = |s: &str| -> HashSet<[char; 3]> {
        let chars: Vec<char> = s.chars().filter(|c| *c != ' ').collect();
        chars.windows(3).map(|w| [w[0], w[1], w[2]]).collect()
    };
    let (ta, tb) = (tri(a), tri(b));
    let trigrams = if ta.is_empty() || tb.is_empty() {
        0.0
    } else {
        2.0 * ta.intersection(&tb).count() as f32 / (ta.len() + tb.len()) as f32
    };
    words.max(trigrams)
}

/// Similarity of two raw payee strings.
pub fn payee_similarity(a: &str, b: &str) -> f32 {
    key_similarity(&payee_key(a), &payee_key(b))
}

/// Compare `incoming` rows for `account_id` with `existing` ledger rows (any account; only the
/// same account's rows can match). Each existing row matches at most one incoming row, so two
/// genuine identical purchases on the same day both survive when only one is already imported.
///
/// A shared bank id scores 1.0. Otherwise the amount must be equal, the currencies compatible and
/// the dates at most [`DUPLICATE_MAX_DAY_GAP`] days apart; the score is
/// 0.3 + 0.45 × payee similarity + 0.25 × (1 − day gap / 3), capped at 0.98 (and at 0.6 when both
/// rows carry different bank ids); scores under 0.5 are not reported. Pairs are taken greedily from the best score down. `day_gap` is the absolute difference.
pub fn find_duplicates(
    account_id: i64,
    existing: &[LedgerTxn],
    incoming: &[RawTxn],
) -> Vec<DuplicateMatch> {
    let mine: Vec<&LedgerTxn> = existing
        .iter()
        .filter(|e| e.account_id == account_id)
        .collect();
    let mut by_amount: HashMap<i64, Vec<usize>> = HashMap::new();
    let mut by_id: HashMap<&str, Vec<usize>> = HashMap::new();
    for (i, e) in mine.iter().enumerate() {
        by_amount.entry(e.amount_minor).or_default().push(i);
        if let Some(id) = e
            .bank_id
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
        {
            by_id.entry(id).or_default().push(i);
        }
    }
    let mut keys: Vec<Option<String>> = vec![None; mine.len()];
    let mut candidates: Vec<Candidate> = Vec::new();
    for (i, inc) in incoming.iter().enumerate() {
        let row_start = candidates.len();
        let inc_id = inc
            .bank_id
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty());
        if let Some(id) = inc_id {
            for &e in by_id.get(id).into_iter().flatten() {
                let gap = (inc.date - mine[e].date).num_days().abs();
                candidates.push((1.0, gap, i, e, DuplicateReason::SameBankId, 0));
            }
        }
        let Some(same_amount) = by_amount.get(&inc.amount_minor) else {
            keep_best(&mut candidates, row_start);
            continue;
        };
        let inc_key = payee_key(&inc.payee);
        let len = same_amount.len();
        for (k, &e) in same_amount.iter().enumerate() {
            let ex = mine[e];
            let ex_id = ex
                .bank_id
                .as_deref()
                .map(str::trim)
                .filter(|s| !s.is_empty());
            if inc_id.is_some() && inc_id == ex_id {
                continue; // already a bank-id match
            }
            if let Some(c) = inc.currency.as_deref()
                && !ex.currency.is_empty()
                && !c.eq_ignore_ascii_case(&ex.currency)
            {
                continue;
            }
            let gap = (inc.date - ex.date).num_days().abs();
            if gap > DUPLICATE_MAX_DAY_GAP {
                continue;
            }
            let key = keys[e].get_or_insert_with(|| payee_key(&ex.payee));
            let sim = key_similarity(&inc_key, key);
            // 0 days → 1.0, 1 → 0.67, 2 → 0.33, 3 → 0: only same-day or next-day rows with
            // matching payees reach the 0.9 pre-skip level.
            let date_factor = 1.0 - gap as f32 / DUPLICATE_MAX_DAY_GAP as f32;
            let mut confidence = (0.3 + 0.45 * sim + 0.25 * date_factor).min(0.98);
            if inc_id.is_some() && ex_id.is_some() {
                confidence = confidence.min(0.6);
            }
            if confidence >= MIN_CONFIDENCE {
                let reason = DuplicateReason::SameAmountNearDate {
                    day_gap: gap,
                    payee_similarity: sim,
                };
                candidates.push((confidence, gap, i, e, reason, (k + len - i % len) % len));
            }
        }
        keep_best(&mut candidates, row_start);
    }
    candidates.sort_by(|a, b| {
        b.0.total_cmp(&a.0)
            .then(a.1.cmp(&b.1))
            .then(a.2.cmp(&b.2))
            .then(mine[a.3].id.cmp(&mine[b.3].id))
    });
    let mut used_in = HashSet::new();
    let mut used_ex = HashSet::new();
    let mut out = Vec::new();
    for (confidence, _, i, e, reason, _) in candidates {
        if used_in.contains(&i) || used_ex.contains(&e) {
            continue;
        }
        used_in.insert(i);
        used_ex.insert(e);
        out.push(DuplicateMatch {
            incoming: i,
            existing_id: mine[e].id,
            confidence,
            reason,
        });
    }
    out.sort_by_key(|m| m.incoming);
    out
}
