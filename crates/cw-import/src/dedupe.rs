//! Duplicate detection: which incoming rows are already in the account.

use std::collections::HashMap;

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
        candidates[from..].sort_by(|a, b| b.0.total_cmp(&a.0).then(a.1.cmp(&b.1)).then(a.5.cmp(&b.5)));
        candidates.truncate(from + MAX_CANDIDATES_PER_ROW);
    }
}

/// The comparison key of a payee: the cleaned merchant name, folded.
pub(crate) fn payee_key(payee: &str) -> String {
    fold_key(&normalize_merchant(payee))
}

fn dedup_slice<T: PartialEq>(s: &mut [T]) -> usize {
    if s.is_empty() {
        return 0;
    }
    let mut write = 1usize;
    for read in 1..s.len() {
        if s[read] != s[write - 1] {
            if write != read {
                s.swap(write, read);
            }
            write += 1;
        }
    }
    write
}

fn sorted_intersection_count<T: Ord>(a: &[T], b: &[T]) -> usize {
    let (mut i, mut j, mut inter) = (0, 0, 0);
    while i < a.len() && j < b.len() {
        match a[i].cmp(&b[j]) {
            std::cmp::Ordering::Equal => {
                inter += 1;
                i += 1;
                j += 1;
            }
            std::cmp::Ordering::Less => i += 1,
            std::cmp::Ordering::Greater => j += 1,
        }
    }
    inter
}

fn word_jaccard(a: &str, b: &str) -> f32 {
    let mut sa = [""; 16];
    let mut sb = [""; 16];
    let mut la = 0usize;
    let mut lb = 0usize;
    for w in a.split(' ') {
        if la < sa.len() {
            sa[la] = w;
            la += 1;
        } else {
            return word_jaccard_heap(a, b);
        }
    }
    for w in b.split(' ') {
        if lb < sb.len() {
            sb[lb] = w;
            lb += 1;
        } else {
            return word_jaccard_heap(a, b);
        }
    }
    sa[..la].sort_unstable();
    let la = dedup_slice(&mut sa[..la]);
    sb[..lb].sort_unstable();
    let lb = dedup_slice(&mut sb[..lb]);
    let inter = sorted_intersection_count(&sa[..la], &sb[..lb]);
    let union = la + lb - inter;
    inter as f32 / union.max(1) as f32
}

fn word_jaccard_heap(a: &str, b: &str) -> f32 {
    let mut va: Vec<&str> = a.split(' ').collect();
    let mut vb: Vec<&str> = b.split(' ').collect();
    va.sort_unstable();
    va.dedup();
    vb.sort_unstable();
    vb.dedup();
    let inter = sorted_intersection_count(&va, &vb);
    let union = va.len() + vb.len() - inter;
    inter as f32 / union.max(1) as f32
}

fn trigram_dice(a: &str, b: &str) -> f32 {
    if a.is_ascii() && b.is_ascii() && a.len() <= 96 && b.len() <= 96 {
        let mut ca = [0u8; 96];
        let mut cb = [0u8; 96];
        let mut na = 0usize;
        for &ch in a.as_bytes() {
            if ch != b' ' {
                ca[na] = ch;
                na += 1;
            }
        }
        let mut nb = 0usize;
        for &ch in b.as_bytes() {
            if ch != b' ' {
                cb[nb] = ch;
                nb += 1;
            }
        }
        if na < 3 || nb < 3 {
            return 0.0;
        }
        let mut ta = [0u32; 94];
        let mut tb = [0u32; 94];
        let mut la = 0usize;
        for w in ca[..na].windows(3) {
            ta[la] = (u32::from(w[0]) << 16) | (u32::from(w[1]) << 8) | u32::from(w[2]);
            la += 1;
        }
        let mut lb = 0usize;
        for w in cb[..nb].windows(3) {
            tb[lb] = (u32::from(w[0]) << 16) | (u32::from(w[1]) << 8) | u32::from(w[2]);
            lb += 1;
        }
        ta[..la].sort_unstable();
        let la = dedup_slice(&mut ta[..la]);
        tb[..lb].sort_unstable();
        let lb = dedup_slice(&mut tb[..lb]);
        let inter = sorted_intersection_count(&ta[..la], &tb[..lb]);
        return 2.0 * inter as f32 / (la + lb) as f32;
    }
    let tri = |s: &str| -> Vec<[char; 3]> {
        let chars: Vec<char> = s.chars().filter(|c| *c != ' ').collect();
        let mut v: Vec<[char; 3]> = chars.windows(3).map(|w| [w[0], w[1], w[2]]).collect();
        v.sort_unstable();
        v.dedup();
        v
    };
    let (ta, tb) = (tri(a), tri(b));
    if ta.is_empty() || tb.is_empty() {
        0.0
    } else {
        2.0 * sorted_intersection_count(&ta, &tb) as f32 / (ta.len() + tb.len()) as f32
    }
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
    word_jaccard(a, b).max(trigram_dice(a, b))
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
pub fn find_duplicates(account_id: i64, existing: &[LedgerTxn], incoming: &[RawTxn]) -> Vec<DuplicateMatch> {
    let mine: Vec<&LedgerTxn> = existing.iter().filter(|e| e.account_id == account_id).collect();
    let mut by_amount: HashMap<i64, Vec<usize>> = HashMap::with_capacity(mine.len());
    let mut by_id: HashMap<&str, Vec<usize>> = HashMap::new();
    for (i, e) in mine.iter().enumerate() {
        by_amount.entry(e.amount_minor).or_default().push(i);
        if let Some(id) = e.bank_id.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
            by_id.entry(id).or_default().push(i);
        }
    }
    let mut keys: Vec<Option<String>> = vec![None; mine.len()];
    let mut candidates: Vec<Candidate> = Vec::with_capacity(incoming.len().min(4096));
    for (i, inc) in incoming.iter().enumerate() {
        let row_start = candidates.len();
        let inc_id = inc.bank_id.as_deref().map(str::trim).filter(|s| !s.is_empty());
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
        let mut inc_key: Option<String> = None;
        let len = same_amount.len();
        for (k, &e) in same_amount.iter().enumerate() {
            let ex = mine[e];
            let ex_id = ex.bank_id.as_deref().map(str::trim).filter(|s| !s.is_empty());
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
            let ik = inc_key.get_or_insert_with(|| payee_key(&inc.payee));
            let key = keys[e].get_or_insert_with(|| payee_key(&ex.payee));
            let sim = key_similarity(ik, key);
            // 0 days → 1.0, 1 → 0.67, 2 → 0.33, 3 → 0: only same-day or next-day rows with
            // matching payees reach the 0.9 pre-skip level.
            let date_factor = 1.0 - gap as f32 / DUPLICATE_MAX_DAY_GAP as f32;
            let mut confidence = (0.3 + 0.45 * sim + 0.25 * date_factor).min(0.98);
            if inc_id.is_some() && ex_id.is_some() {
                confidence = confidence.min(0.6);
            }
            if confidence >= MIN_CONFIDENCE {
                let reason = DuplicateReason::SameAmountNearDate { day_gap: gap, payee_similarity: sim };
                candidates.push((confidence, gap, i, e, reason, (k + len - i % len) % len));
            }
        }
        keep_best(&mut candidates, row_start);
    }
    candidates.sort_by(|a, b| {
        b.0.total_cmp(&a.0).then(a.1.cmp(&b.1)).then(a.2.cmp(&b.2)).then(mine[a.3].id.cmp(&mine[b.3].id))
    });
    let mut used_in = vec![false; incoming.len()];
    let mut used_ex = vec![false; mine.len()];
    let mut out = Vec::new();
    for (confidence, _, i, e, reason, _) in candidates {
        if used_in[i] || used_ex[e] {
            continue;
        }
        used_in[i] = true;
        used_ex[e] = true;
        out.push(DuplicateMatch { incoming: i, existing_id: mine[e].id, confidence, reason });
    }
    out.sort_by_key(|m| m.incoming);
    out
}
