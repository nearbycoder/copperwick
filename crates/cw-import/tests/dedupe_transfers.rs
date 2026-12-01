//! Duplicate detection and transfer matching.

use chrono::NaiveDate;
use cw_import::{
    DuplicateReason, LedgerTxn, RawTxn, find_duplicates, match_transfers, payee_similarity,
};

fn day(d: u32) -> NaiveDate {
    NaiveDate::from_ymd_opt(2026, 10, d).unwrap()
}

fn ledger(id: i64, account_id: i64, d: u32, amount_minor: i64, payee: &str) -> LedgerTxn {
    LedgerTxn {
        id,
        account_id,
        date: day(d),
        amount_minor,
        payee: payee.into(),
        bank_id: None,
        currency: "USD".into(),
        is_transfer: false,
    }
}

fn raw(d: u32, amount_minor: i64, payee: &str) -> RawTxn {
    RawTxn {
        date: day(d),
        amount_minor,
        payee: payee.into(),
        memo: None,
        category_hint: None,
        check_number: None,
        bank_id: None,
        balance_minor: None,
        currency: Some("USD".into()),
        line: 1,
        splits: Vec::new(),
        statement: 0,
    }
}

#[test]
fn same_bank_id_is_certain() {
    let mut existing = ledger(7, 1, 3, -999, "Something else");
    existing.bank_id = Some("FIT-1".into());
    let mut incoming = raw(5, -999, "STREAMFLIX");
    incoming.bank_id = Some(" FIT-1 ".into());
    let m = find_duplicates(1, &[existing], &[incoming]);
    assert_eq!(m.len(), 1);
    assert_eq!(
        (m[0].incoming, m[0].existing_id, m[0].confidence),
        (0, 7, 1.0)
    );
    assert_eq!(m[0].reason, DuplicateReason::SameBankId);
}

#[test]
fn same_amount_same_day_same_merchant_is_pre_skipped() {
    let existing = [ledger(1, 1, 5, -450, "Blue Bottle Coffee")];
    let incoming = [raw(5, -450, "SQ *BLUE BOTTLE COFFEE 0123 OAKLAND CA")];
    let m = find_duplicates(1, &existing, &incoming);
    assert_eq!(m.len(), 1);
    assert!(m[0].confidence >= 0.9, "{}", m[0].confidence);
    assert_eq!(
        m[0].reason,
        DuplicateReason::SameAmountNearDate {
            day_gap: 0,
            payee_similarity: 1.0
        }
    );
}

#[test]
fn nearby_dates_score_lower_and_far_dates_do_not_match() {
    let existing = [ledger(1, 1, 5, -2000, "Farmers Market")];
    let two_days = find_duplicates(1, &existing, &[raw(7, -2000, "FARMERS MARKET")]);
    assert_eq!(two_days.len(), 1);
    assert!(two_days[0].confidence < 0.9 && two_days[0].confidence > 0.7);
    assert!(find_duplicates(1, &existing, &[raw(9, -2000, "FARMERS MARKET")]).is_empty());
    // Same amount, unrelated payee, three days apart: too weak to report.
    assert!(find_duplicates(1, &existing, &[raw(8, -2000, "Bike shop")]).is_empty());
    // Same day but unrelated payee: reported, but the wizard asks.
    let asked = find_duplicates(1, &existing, &[raw(5, -2000, "Bike shop")]);
    assert_eq!(asked.len(), 1);
    assert!(asked[0].confidence < 0.9);
}

#[test]
fn repeated_identical_purchases_survive() {
    // One coffee already imported; the file has two identical coffees that day.
    let existing = [ledger(1, 1, 5, -450, "Corner Cafe")];
    let incoming = [raw(5, -450, "CORNER CAFE"), raw(5, -450, "CORNER CAFE")];
    let m = find_duplicates(1, &existing, &incoming);
    assert_eq!(
        m.len(),
        1,
        "only one incoming row may match the one existing row"
    );
    assert_eq!(m[0].incoming, 0);
}

#[test]
fn best_match_wins_greedily() {
    let existing = [ledger(10, 1, 5, -6512, "Safeway")];
    let incoming = [
        raw(6, -6512, "SAFEWAY #1234"),
        raw(5, -6512, "SAFEWAY #1234 SAN JOSE CA"),
    ];
    let m = find_duplicates(1, &existing, &incoming);
    assert_eq!(m.len(), 1);
    assert_eq!(m[0].incoming, 1, "the same-day row is the better match");
}

#[test]
fn other_accounts_currencies_and_bank_ids_are_respected() {
    let existing = [ledger(1, 2, 5, -450, "Corner Cafe")];
    assert!(
        find_duplicates(1, &existing, &[raw(5, -450, "CORNER CAFE")]).is_empty(),
        "other account"
    );
    let existing = [ledger(1, 1, 5, -450, "Corner Cafe")];
    let mut eur = raw(5, -450, "CORNER CAFE");
    eur.currency = Some("EUR".into());
    assert!(
        find_duplicates(1, &existing, &[eur]).is_empty(),
        "other currency"
    );
    let mut with_id = ledger(1, 1, 5, -450, "Corner Cafe");
    with_id.bank_id = Some("A".into());
    let mut other_id = raw(5, -450, "CORNER CAFE");
    other_id.bank_id = Some("B".into());
    let m = find_duplicates(1, &[with_id], &[other_id]);
    assert_eq!(m.len(), 1);
    assert!(
        m[0].confidence <= 0.6,
        "different bank ids make a match doubtful"
    );
}

#[test]
fn many_rows_match_one_to_one() {
    let existing: Vec<LedgerTxn> = (0..200)
        .map(|i| ledger(i, 1, 1 + (i % 28) as u32, -100 - i, "Shop"))
        .collect();
    let incoming: Vec<RawTxn> = (0..400)
        .map(|i| raw(1 + (i % 28) as u32, -100 - (i % 200), "SHOP"))
        .collect();
    let m = find_duplicates(1, &existing, &incoming);
    let mut ids: Vec<i64> = m.iter().map(|x| x.existing_id).collect();
    ids.sort_unstable();
    ids.dedup();
    assert_eq!(ids.len(), m.len(), "an existing row matched twice");
    let mut rows: Vec<usize> = m.iter().map(|x| x.incoming).collect();
    rows.dedup();
    assert_eq!(rows.len(), m.len(), "an incoming row matched twice");
    assert_eq!(m.len(), 200);
}

#[test]
fn payee_similarity_uses_cleaned_names() {
    assert_eq!(
        payee_similarity(
            "SQ *BLUE BOTTLE COFFEE 0123 OAKLAND CA",
            "Blue Bottle Coffee"
        ),
        1.0
    );
    assert!(payee_similarity("Blue Bottle", "Blue Bottle Coffee") >= 0.9);
    assert!(payee_similarity("WHOLEFDS MKT 10234", "Whole Foods") >= 0.9);
    assert!(payee_similarity("Safeway", "Chevron") < 0.3);
    assert_eq!(payee_similarity("", "Chevron"), 0.0);
}

fn tx(id: i64, account_id: i64, d: u32, amount_minor: i64, payee: &str) -> LedgerTxn {
    ledger(id, account_id, d, amount_minor, payee)
}

#[test]
fn pairs_a_transfer_between_own_accounts() {
    let txns = [
        tx(1, 10, 2, -50_000, "ONLINE TRANSFER TO SAVINGS"),
        tx(2, 20, 2, 50_000, "TRANSFER FROM CHECKING"),
        tx(3, 10, 3, -450, "Coffee"),
    ];
    let pairs = match_transfers(&txns);
    assert_eq!(pairs.len(), 1);
    assert_eq!(
        (pairs[0].from_id, pairs[0].to_id, pairs[0].day_gap),
        (1, 2, 0)
    );
    assert!((pairs[0].confidence - 1.0).abs() < 1e-6);
}

#[test]
fn card_payment_a_few_days_later() {
    let txns = [
        tx(1, 10, 5, -120_000, "CITI CARD ONLINE PAYMENT"),
        tx(2, 30, 7, 120_000, "PAYMENT THANK YOU"),
    ];
    let pairs = match_transfers(&txns);
    assert_eq!(pairs.len(), 1);
    assert_eq!(pairs[0].day_gap, 2);
    assert!(pairs[0].confidence > 0.8);
}

#[test]
fn rejects_same_account_other_currency_far_dates_and_flagged_rows() {
    assert!(
        match_transfers(&[
            tx(1, 10, 2, -500, "Transfer"),
            tx(2, 10, 2, 500, "Transfer")
        ])
        .is_empty()
    );
    let mut eur = tx(2, 20, 2, 500, "Transfer");
    eur.currency = "EUR".into();
    assert!(match_transfers(&[tx(1, 10, 2, -500, "Transfer"), eur]).is_empty());
    assert!(
        match_transfers(&[
            tx(1, 10, 2, -500, "Transfer"),
            tx(2, 20, 8, 500, "Transfer")
        ])
        .is_empty()
    );
    let mut done = tx(2, 20, 2, 500, "Transfer");
    done.is_transfer = true;
    assert!(match_transfers(&[tx(1, 10, 2, -500, "Transfer"), done]).is_empty());
}

#[test]
fn each_transaction_pairs_once_and_closest_wins() {
    let txns = [
        tx(1, 10, 10, -500, "XFER TO SAVINGS"),
        tx(2, 20, 13, 500, "XFER FROM CHECKING"),
        tx(3, 20, 10, 500, "XFER FROM CHECKING"),
    ];
    let pairs = match_transfers(&txns);
    assert_eq!(pairs.len(), 1);
    assert_eq!(pairs[0].to_id, 3);
}

#[test]
fn keywords_matter_without_them_only_close_dates_count() {
    let same_day = match_transfers(&[
        tx(1, 10, 4, -2_000, "Lindenau Hardware"),
        tx(2, 20, 4, 2_000, "Refund"),
    ]);
    assert_eq!(same_day.len(), 1);
    assert!(same_day[0].confidence < 0.7);
    let later = match_transfers(&[
        tx(1, 10, 4, -2_000, "Lindenau Hardware"),
        tx(2, 20, 7, 2_000, "Refund"),
    ]);
    assert!(later.is_empty());
    // Results come best first.
    let pairs = match_transfers(&[
        tx(1, 10, 4, -2_000, "Hardware"),
        tx(2, 20, 4, 2_000, "Refund"),
        tx(3, 10, 4, -9_000, "Transfer to savings"),
        tx(4, 20, 5, 9_000, "Transfer from checking"),
    ]);
    assert_eq!(pairs.len(), 2);
    assert!(pairs[0].confidence >= pairs[1].confidence);
    assert_eq!(pairs[0].from_id, 3);
}

#[test]
fn thousands_of_equal_amounts_stay_fast() {
    let existing: Vec<LedgerTxn> = (0..5_000)
        .map(|i| ledger(i, 1, 5, -275, "Metro ride"))
        .collect();
    let incoming: Vec<RawTxn> = (0..5_000).map(|_| raw(5, -275, "METRO RIDE")).collect();
    let start = std::time::Instant::now();
    let m = find_duplicates(1, &existing, &incoming);
    assert_eq!(m.len(), 5_000);
    let mut ledger_rows: Vec<LedgerTxn> =
        (0..3_000).map(|i| tx(i, 10, 5, -275, "Transfer")).collect();
    ledger_rows.extend((3_000..6_000).map(|i| tx(i, 20, 5, 275, "Transfer")));
    assert_eq!(match_transfers(&ledger_rows).len(), 3_000);
    assert!(
        start.elapsed() < std::time::Duration::from_secs(20),
        "{:?}",
        start.elapsed()
    );
}
