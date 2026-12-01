//! From a parsed bank file to ledger changes: clean payees, categorise (rules → your past
//! choices → the bank's own category → the model), flag duplicates and find transfers. The import
//! wizard shows the plan, the person adjusts it, and `ImportPlan::to_changes` commits it.

use chrono::NaiveDate;
use cw_import::{ImportWarning, LedgerTxn, ParsedFile, RawTxn};
use serde::Serialize;

use crate::book::{Book, Change, ChangeSet, Table};
use crate::categorize::{AUTO_THRESHOLD, Categorizer, Reason};
use crate::model::*;
use crate::rules;

#[derive(Clone, Debug, Serialize)]
pub struct PlannedRow {
    pub raw: RawTxn,
    /// The cleaned payee name.
    pub payee: String,
    pub category_id: Option<Id>,
    pub category_source: CategorySource,
    pub confidence: Option<f32>,
    /// An existing transaction this row probably repeats, with confidence.
    pub duplicate_of: Option<(Id, f32)>,
    /// Whether to import the row (duplicates ≥ 0.9 start unticked).
    pub include: bool,
}

#[derive(Clone, Debug, Serialize)]
pub struct PlannedTransfer {
    /// Index into `rows`.
    pub row: usize,
    /// The other side, already in another account.
    pub other_id: Id,
    pub confidence: f32,
    pub include: bool,
}

#[derive(Clone, Debug, Serialize)]
pub struct ImportPlan {
    pub account_id: Id,
    pub file_name: String,
    pub format: String,
    pub rows: Vec<PlannedRow>,
    pub transfers: Vec<PlannedTransfer>,
    pub warnings: Vec<ImportWarning>,
    /// The balance the file states vs what the ledger will hold after import, if both are known.
    pub balance_check: Option<(i64, i64)>,
}

pub fn ledger_txn(book: &Book, t: &Transaction) -> LedgerTxn {
    LedgerTxn {
        id: t.id,
        account_id: t.account_id,
        date: t.date,
        amount_minor: t.amount,
        // The bank's own text when we have it: a renamed payee shouldn't hide a duplicate.
        payee: if t.raw_payee.trim().is_empty() { book.payee_name(t).to_string() } else { t.raw_payee.clone() },
        bank_id: t.bank_id.clone(),
        currency: book.account_currency(t.account_id).to_string(),
        is_transfer: t.is_transfer(),
    }
}

/// Map a bank's own category name onto one of ours.
pub fn map_bank_category(book: &Book, hint: &str) -> Option<Id> {
    let h = hint.trim().to_lowercase();
    if h.is_empty() {
        return None;
    }
    if let Some(c) = book.category_named(&h) {
        return Some(c.id);
    }
    const SYNONYMS: &[(&str, &str)] = &[
        ("grocer", "Groceries"),
        ("supermarket", "Groceries"),
        ("food & drink", "Restaurants"),
        ("dining", "Restaurants"),
        ("restaurant", "Restaurants"),
        ("coffee", "Coffee"),
        ("gas", "Fuel"),
        ("fuel", "Fuel"),
        ("automotive", "Car maintenance"),
        ("transport", "Public transit"),
        ("travel", "Travel"),
        ("airline", "Travel"),
        ("lodging", "Travel"),
        ("shopping", "Shopping"),
        ("merchandise", "Shopping"),
        ("clothing", "Clothing"),
        ("electronics", "Electronics"),
        ("entertainment", "Entertainment"),
        ("health", "Health & pharmacy"),
        ("medical", "Health & pharmacy"),
        ("pharmacy", "Health & pharmacy"),
        ("fitness", "Fitness"),
        ("utilities", "Utilities"),
        ("bills", "Utilities"),
        ("phone", "Internet & phone"),
        ("internet", "Internet & phone"),
        ("insurance", "Insurance"),
        ("fee", "Fees & charges"),
        ("interest", "Fees & charges"),
        ("education", "Education"),
        ("gift", "Gifts & donations"),
        ("donation", "Gifts & donations"),
        ("charity", "Gifts & donations"),
        ("personal", "Personal care"),
        ("home", "Home & garden"),
        ("pets", "Pets"),
        ("kids", "Kids"),
        ("subscription", "Subscriptions"),
        ("streaming", "Subscriptions"),
        ("rent", "Rent & mortgage"),
        ("mortgage", "Rent & mortgage"),
        ("tax", "Taxes"),
        ("paycheck", "Paycheck"),
        ("payroll", "Paycheck"),
        ("salary", "Paycheck"),
        ("income", "Other income"),
    ];
    SYNONYMS.iter().find(|(k, _)| h.contains(k)).and_then(|(_, name)| book.category_named(name)).map(|c| c.id)
}

/// Build the plan for importing `parsed` into `account_id`.
pub fn plan(
    book: &Book,
    categorizer: &Categorizer,
    parsed: &ParsedFile,
    account_id: Id,
    file_name: &str,
) -> ImportPlan {
    let existing: Vec<LedgerTxn> =
        book.txns.iter().filter(|t| t.account_id == account_id).map(|t| ledger_txn(book, t)).collect();
    let dups = cw_import::find_duplicates(account_id, &existing, &parsed.txns);
    let currency = book.account_currency(account_id).to_string();

    let mut rows: Vec<PlannedRow> = parsed
        .txns
        .iter()
        .map(|raw| {
            let payee = cw_import::normalize_merchant(&raw.payee);
            PlannedRow {
                raw: raw.clone(),
                payee,
                category_id: None,
                category_source: CategorySource::None,
                confidence: None,
                duplicate_of: None,
                include: true,
            }
        })
        .collect();

    for d in dups {
        if let Some(r) = rows.get_mut(d.incoming) {
            r.duplicate_of = Some((d.existing_id, d.confidence));
            r.include = d.confidence < 0.9;
        }
    }

    // Categories: rules, then memory, then the bank's category, then the model.
    for r in rows.iter_mut() {
        let probe = Transaction {
            id: 0,
            account_id,
            date: r.raw.date,
            amount: r.raw.amount_minor,
            amount_base: None,
            payee_id: book.payee_named(&r.payee),
            raw_payee: r.raw.payee.clone(),
            memo: r.raw.memo.clone().unwrap_or_default(),
            category_id: None,
            category_source: CategorySource::None,
            category_confidence: None,
            transfer_id: None,
            splits: vec![],
            bank_id: None,
            check_number: None,
            import_id: None,
        };
        // Rules see the cleaned payee even before it exists as a payee row.
        let rule = book.rules.iter().find(|rule| {
            let text = match rule.field {
                MatchField::Payee => r.payee.as_str(),
                MatchField::Raw => probe.raw_payee.as_str(),
                MatchField::Memo => probe.memo.as_str(),
            };
            rules::matches_text(rule, text, probe.amount, account_id)
        });
        if let Some(rule) = rule {
            if let Some(c) = rule.set_category_id.filter(|c| book.category(*c).is_some()) {
                r.category_id = Some(c);
                r.category_source = CategorySource::Rule;
            }
            if let Some(p) = rule.set_payee.as_deref().filter(|p| !p.trim().is_empty()) {
                r.payee = p.trim().to_string();
            }
            if r.category_id.is_some() {
                continue;
            }
        }
        let prediction = categorizer.predict(&r.payee, &r.raw.payee, &probe.memo, probe.amount);
        if let Some(p) = prediction.filter(|p| p.reason == Reason::Memory) {
            r.category_id = Some(p.category_id);
            r.category_source = CategorySource::Ai;
            r.confidence = Some(p.confidence);
            continue;
        }
        if let Some(c) = r.raw.category_hint.as_deref().and_then(|h| map_bank_category(book, h)) {
            r.category_id = Some(c);
            r.category_source = CategorySource::Import;
            continue;
        }
        if let Some(p) = prediction.filter(|p| p.confidence >= AUTO_THRESHOLD) {
            r.category_id = Some(p.category_id);
            r.category_source = CategorySource::Ai;
            r.confidence = Some(p.confidence);
        }
    }

    // Transfers between this file's rows and other accounts' existing transactions.
    let (lo, hi) = parsed.date_range().unwrap_or((NaiveDate::MIN, NaiveDate::MAX));
    let window_lo = lo - chrono::Duration::days(7);
    let window_hi = hi + chrono::Duration::days(7);
    let mut pool: Vec<LedgerTxn> = book
        .txns
        .iter()
        .filter(|t| t.account_id != account_id && t.date >= window_lo && t.date <= window_hi && !t.is_transfer())
        .map(|t| ledger_txn(book, t))
        .collect();
    for (i, r) in rows.iter().enumerate() {
        if !r.include {
            continue;
        }
        pool.push(LedgerTxn {
            id: -(i as Id) - 1,
            account_id,
            date: r.raw.date,
            amount_minor: r.raw.amount_minor,
            payee: r.payee.clone(),
            bank_id: None,
            currency: currency.clone(),
            is_transfer: false,
        });
    }
    let mut transfers = vec![];
    for p in cw_import::match_transfers(&pool) {
        let (new_side, other) = match (p.from_id < 0, p.to_id < 0) {
            (true, false) => (p.from_id, p.to_id),
            (false, true) => (p.to_id, p.from_id),
            _ => continue,
        };
        let row = (-new_side - 1) as usize;
        transfers.push(PlannedTransfer {
            row,
            other_id: other,
            confidence: p.confidence,
            include: p.confidence >= 0.6,
        });
    }

    let balance_check = parsed.account.balance.map(|(stated, on)| {
        let after = book.balance_on(account_id, on)
            + rows.iter().filter(|r| r.include && r.raw.date <= on).map(|r| r.raw.amount_minor).sum::<i64>();
        (stated, after)
    });

    ImportPlan {
        account_id,
        file_name: file_name.to_string(),
        format: parsed.format.label().to_string(),
        rows,
        transfers,
        warnings: parsed.warnings.clone(),
        balance_check,
    }
}

impl ImportPlan {
    pub fn included(&self) -> usize {
        self.rows.iter().filter(|r| r.include).count()
    }
    /// Rows skipped because they're already in the ledger.
    pub fn duplicates(&self) -> usize {
        self.rows.iter().filter(|r| r.duplicate_of.is_some() && !r.include).count()
    }
    /// Rows that look like ones already imported but are still ticked, for the user to check.
    pub fn possible_duplicates(&self) -> usize {
        self.rows.iter().filter(|r| r.duplicate_of.is_some() && r.include).count()
    }
    pub fn categorized(&self) -> usize {
        self.rows.iter().filter(|r| r.include && r.category_id.is_some()).count()
    }

    /// The ledger changes that commit this plan.
    pub fn to_changes(&self, book: &Book, imported_at: &str) -> ChangeSet {
        let mut cs = ChangeSet::default();
        let import_id = book.next_id(Table::Import);
        let mut next_txn = book.next_id(Table::Txn);
        let mut next_payee = book.next_id(Table::Payee);
        let mut next_transfer = book.next_id(Table::Transfer);
        let mut new_payees: Vec<Payee> = vec![];
        let mut row_txn: Vec<Option<Id>> = vec![None; self.rows.len()];
        let mut added = 0;

        for (i, r) in self.rows.iter().enumerate() {
            if !r.include {
                continue;
            }
            let payee_id = if r.payee.trim().is_empty() {
                None
            } else {
                book.payee_named(&r.payee)
                    .or_else(|| new_payees.iter().find(|p| p.name.eq_ignore_ascii_case(r.payee.trim())).map(|p| p.id))
                    .or_else(|| {
                        let p = Payee { id: next_payee, name: r.payee.trim().to_string() };
                        next_payee += 1;
                        new_payees.push(p.clone());
                        cs.push(Change::Payee(p.clone()));
                        Some(p.id)
                    })
            };
            let splits = r
                .raw
                .splits
                .iter()
                .map(|s| Split {
                    category_id: s.category_hint.as_deref().and_then(|h| map_bank_category(book, h)),
                    amount: s.amount_minor,
                    memo: s.memo.clone().unwrap_or_default(),
                })
                .collect::<Vec<_>>();
            let split_ok = !splits.is_empty() && splits.iter().map(|s| s.amount).sum::<i64>() == r.raw.amount_minor;
            let t = Transaction {
                id: next_txn,
                account_id: self.account_id,
                date: r.raw.date,
                amount: r.raw.amount_minor,
                amount_base: book.base_amount(self.account_id, r.raw.date, r.raw.amount_minor),
                payee_id,
                raw_payee: r.raw.payee.clone(),
                memo: r.raw.memo.clone().unwrap_or_default(),
                category_id: if split_ok { None } else { r.category_id },
                category_source: if split_ok { CategorySource::Import } else { r.category_source },
                category_confidence: r.confidence,
                transfer_id: None,
                splits: if split_ok { splits } else { vec![] },
                bank_id: r.raw.bank_id.clone(),
                check_number: r.raw.check_number.clone(),
                import_id: Some(import_id),
            };
            row_txn[i] = Some(t.id);
            next_txn += 1;
            added += 1;
            cs.push(Change::Txn(Box::new(t)));
        }

        // Link transfers: update the new row in place and the existing side.
        for tr in self.transfers.iter().filter(|t| t.include) {
            let Some(Some(new_id)) = row_txn.get(tr.row) else { continue };
            let Some(other) = book.txn(tr.other_id) else { continue };
            if other.is_transfer() {
                continue;
            }
            let tid = next_transfer;
            next_transfer += 1;
            for c in cs.0.iter_mut() {
                if let Change::Txn(t) = c
                    && t.id == *new_id
                {
                    t.transfer_id = Some(tid);
                    t.category_id = None;
                    t.category_source = CategorySource::None;
                }
            }
            let mut o = other.clone();
            o.transfer_id = Some(tid);
            o.category_id = None;
            cs.push(Change::Txn(Box::new(o)));
        }

        cs.push(Change::Import(ImportRecord {
            id: import_id,
            account_id: self.account_id,
            file_name: self.file_name.clone(),
            format: self.format.clone(),
            imported_at: imported_at.to_string(),
            rows: self.rows.len() as i64,
            added,
            skipped: (self.rows.len() as i64) - added,
        }));
        cs
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sample::{self, SampleOptions};

    /// The sample household, and a checking statement that overlaps its last two weeks.
    fn sample_book() -> Book {
        let mut book = Book::default();
        book.apply_changes(&sample::changes(SampleOptions { today: sample::SAMPLE_TODAY, months: 18 }));
        let _ = sample::finish(&mut book, sample::SAMPLE_TODAY);
        book
    }

    const STATEMENT: &str = "Account: Everyday Checking ••4471\nPosting Date,Description,Amount\n\
        11/28/2026,WILLOWBROOK HARDWARE 0031,-42.10\n\
        11/25/2026,SQ *SATURDAY FARMERS MARKET,-146.09\n\
        11/22/2026,CHECK 1042,-125.00\n\
        11/22/2026,JUNIPER CARD SVCS PAYMENT,-1301.55\n\
        11/16/2026,ONLINE TRANSFER TO SAV ••9902,-400.00\n";

    #[test]
    fn rows_already_imported_are_skipped_even_when_payees_were_renamed() {
        let book = sample_book();
        let checking = book.accounts.iter().find(|a| a.name == "Everyday Checking").unwrap().id;
        let det = cw_import::detect(STATEMENT.as_bytes(), Some("checking.csv")).unwrap();
        assert_eq!(det.account.number_masked.as_deref(), Some("••••4471"), "the bank's own mask is kept");
        let parsed = cw_import::parse(STATEMENT.as_bytes(), &det).unwrap();
        let p = plan(&book, &Categorizer::train(&book), &parsed, checking, "checking.csv");
        // The card payment and the savings transfer are stored under friendlier payee names
        // ("Rewards Visa", "Transfer to Rainy Day Savings"); the bank text still matches.
        assert_eq!(p.duplicates(), 4, "{:#?}", p.rows.iter().map(|r| (&r.payee, r.duplicate_of)).collect::<Vec<_>>());
        assert_eq!(p.possible_duplicates(), 0);
        assert_eq!(p.included(), 1);
        assert_eq!(p.duplicates() + p.possible_duplicates() + p.included(), p.rows.len() + p.possible_duplicates());
    }
}
