//! Transfer matching: money leaving one account and arriving in another.

use std::collections::HashMap;

use serde::{Deserialize, Serialize};

use crate::LedgerTxn;
use crate::text::{contains_words, fold_key};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct TransferPair {
    /// The negative (outgoing) side.
    pub from_id: i64,
    /// The positive (incoming) side.
    pub to_id: i64,
    pub day_gap: i64,
    /// 0.0–1.0.
    pub confidence: f32,
}

/// Largest date difference (days) between the two sides of a transfer.
pub const TRANSFER_MAX_DAY_GAP: i64 = 5;
const MIN_CONFIDENCE: f32 = 0.5;
const MAX_CANDIDATES_PER_ROW: usize = 32;

/// Folded words that suggest money moved between the user's own accounts.
const TRANSFER_WORDS: &[&str] = &[
    "transfer",
    "xfer",
    "trnsfr",
    "tfr",
    "payment",
    "pymt",
    "pmt",
    "autopay",
    "auto pay",
    "online banking",
    "to savings",
    "from savings",
    "to checking",
    "from checking",
    "credit card payment",
    "card payment",
    "thank you",
    "umbuchung",
    "uberweisung",
    "ueberweisung",
    "virement",
    "transferencia",
    "traspaso",
    "overboeking",
    "overschrijving",
    "giroconto",
    "bonifico",
    "transferencia entre contas",
];

fn transferish(payee: &str) -> bool {
    let key = fold_key(payee);
    TRANSFER_WORDS.iter().any(|w| contains_words(&key, w))
}

#[derive(Clone, PartialEq, Eq, Hash)]
enum CurrencyKey {
    Short([u8; 4]),
    Long(String),
}

fn currency_key(s: &str) -> CurrencyKey {
    let trimmed = s.trim();
    if trimmed.len() <= 4 && trimmed.is_ascii() {
        let mut buf = [0u8; 4];
        for (d, &b) in buf.iter_mut().zip(trimmed.as_bytes()) {
            *d = b.to_ascii_uppercase();
        }
        CurrencyKey::Short(buf)
    } else {
        CurrencyKey::Long(trimmed.to_ascii_uppercase())
    }
}

/// Pair opposite, equal amounts in the same currency across different accounts within a few
/// days, preferring descriptions that say "transfer", "payment", "autopay" and the like. Each
/// transaction is in at most one pair; rows with `is_transfer` are skipped.
///
/// Confidence is 0.3 + 0.3 × day closeness + 0.4 × keywords (1.0 when both sides read like a
/// transfer, 0.6 when one does); pairs under 0.5 are dropped, the rest taken greedily from the best.
/// Results are ordered by confidence, best first.
pub fn match_transfers(txns: &[LedgerTxn]) -> Vec<TransferPair> {
    let mut incoming: HashMap<(i64, CurrencyKey), Vec<usize>> = HashMap::new();
    for (i, t) in txns.iter().enumerate() {
        if t.amount_minor > 0 && !t.is_transfer {
            incoming.entry((t.amount_minor, currency_key(&t.currency))).or_default().push(i);
        }
    }
    if incoming.is_empty() {
        return Vec::new();
    }
    // Evaluate `transferish` lazily — only for rows that actually have a near-date counterpart.
    let mut words: Vec<Option<bool>> = vec![None; txns.len()];
    let mut candidates: Vec<(f32, i64, usize, usize, usize)> = Vec::new();
    for (a, out) in txns.iter().enumerate() {
        let row_start = candidates.len();
        if out.amount_minor >= 0 || out.is_transfer {
            continue;
        }
        let Some(magnitude) = out.amount_minor.checked_neg() else {
            continue;
        };
        let Some(ins) = incoming.get(&(magnitude, currency_key(&out.currency))) else {
            continue;
        };
        let len = ins.len();
        for (k, &b) in ins.iter().enumerate() {
            let inn = &txns[b];
            if inn.account_id == out.account_id {
                continue;
            }
            let gap = (inn.date - out.date).num_days().abs();
            if gap > TRANSFER_MAX_DAY_GAP {
                continue;
            }
            let wa = *words[a].get_or_insert_with(|| transferish(&out.payee));
            let wb = *words[b].get_or_insert_with(|| transferish(&inn.payee));
            let keyword = match (wa, wb) {
                (true, true) => 1.0,
                (true, false) | (false, true) => 0.6,
                (false, false) => 0.0,
            };
            let closeness = 1.0 - gap as f32 / (TRANSFER_MAX_DAY_GAP + 1) as f32;
            let confidence = (0.3 + 0.3 * closeness + 0.4 * keyword).min(1.0);
            if confidence >= MIN_CONFIDENCE {
                // The rank spreads ties: outgoing row a prefers the a-th equal incoming row.
                candidates.push((confidence, gap, a, b, (k + len - a % len) % len));
            }
        }
        // Keep the best few per outgoing row so thousands of equal amounts stay fast.
        if candidates.len() - row_start > MAX_CANDIDATES_PER_ROW {
            candidates[row_start..].sort_by(|x, y| y.0.total_cmp(&x.0).then(x.1.cmp(&y.1)).then(x.4.cmp(&y.4)));
            candidates.truncate(row_start + MAX_CANDIDATES_PER_ROW);
        }
    }
    candidates.sort_by(|x, y| {
        y.0.total_cmp(&x.0)
            .then(x.1.cmp(&y.1))
            .then(txns[x.2].id.cmp(&txns[y.2].id))
            .then(txns[x.3].id.cmp(&txns[y.3].id))
    });
    let mut used = vec![false; txns.len()];
    let mut pairs = Vec::new();
    for (confidence, gap, a, b, _) in candidates {
        if used[a] || used[b] {
            continue;
        }
        used[a] = true;
        used[b] = true;
        pairs.push(TransferPair { from_id: txns[a].id, to_id: txns[b].id, day_gap: gap, confidence });
    }
    pairs
}
