//! Transfer matching: money leaving one account and arriving in another.

use serde::{Deserialize, Serialize};

use crate::LedgerTxn;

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

/// Pair opposite, equal amounts in the same currency across different accounts within a few
/// days, preferring descriptions that say "transfer", "payment", "autopay" and the like. Each
/// transaction is in at most one pair; rows with `is_transfer` are skipped.
pub fn match_transfers(txns: &[LedgerTxn]) -> Vec<TransferPair> {
    let _ = txns;
    todo!()
}
