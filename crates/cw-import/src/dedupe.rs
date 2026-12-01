//! Duplicate detection: which incoming rows are already in the account.

use serde::{Deserialize, Serialize};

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

/// Compare `incoming` rows for `account_id` with `existing` ledger rows (any account; only the
/// same account's rows can match). Each existing row matches at most one incoming row, so two
/// genuine identical purchases on the same day both survive when only one is already imported.
pub fn find_duplicates(account_id: i64, existing: &[LedgerTxn], incoming: &[RawTxn]) -> Vec<DuplicateMatch> {
    let _ = (account_id, existing, incoming);
    todo!()
}
