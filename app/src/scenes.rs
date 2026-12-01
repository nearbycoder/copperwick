//! Named states for headless renders and tests (`--scene <name>`). They load the sample
//! household in memory, synchronously, so captures are deterministic.

use cw_core::Book;
use cw_core::sample::{self, SampleOptions};

use crate::state::*;

/// Sample data, ready, on the fixed sample date.
pub fn load_sample(s: &mut App) {
    s.today = sample::SAMPLE_TODAY;
    s.now = s.today.and_hms_opt(12, 0, 0).expect("time").and_utc();
    let mut book = Book::default();
    let cs = sample::changes(SampleOptions { today: s.today, months: 18 });
    book.apply_changes(&cs);
    let extra = sample::finish(&mut book, s.today);
    // Back the scene with a real (temporary) encrypted ledger so the Q&A and saves work.
    let key = cw_core::DbKey::random();
    let _ = std::fs::create_dir_all(&s.paths.root);
    let _ = std::fs::remove_file(s.paths.db());
    s.worker.send(crate::worker::Job::Open { path: s.paths.db(), key: key.clone(), init: Some(merge(cs, extra)) });
    s.key = Some(key);
    let _ = s.worker.drain();
    s.license = crate::license::LicenseState::from_file(crate::license::LicenseFile::default(), s.now);
    s.refresh_entitlement();
    s.on_opened(book, vec![]);
    let demo = std::env::var("COPPERWICK_DEMO").ok();
    if demo.is_some() {
        // Captures for the website: the same household, without the "sample data" banner.
        s.book.meta.remove(cw_core::book::META_SAMPLE);
    }
    if demo.as_deref() == Some("import") {
        // The demo video's import: a savings deposit whose checking side arrives with the
        // imported statement, so the import shows a transfer match.
        if let Some(savings) = s.book.accounts.iter().find(|a| a.name == "Rainy Day Savings").map(|a| a.id) {
            s.exec_unchecked(cw_core::Command::AddTxn(cw_core::command::NewTxn {
                account_id: savings,
                date: s.today - chrono::Days::new(1),
                amount: 25_000,
                payee: "Transfer from Everyday Checking".into(),
                memo: "ONLINE TRANSFER FROM CHK ••4471".into(),
                category_id: None,
            }));
            let _ = s.worker.drain();
            s.undo.clear();
        }
    }
}

fn merge(mut a: cw_core::ChangeSet, b: cw_core::ChangeSet) -> cw_core::ChangeSet {
    a.extend(b);
    a
}

fn screen(s: &mut App, sc: Screen) {
    load_sample(s);
    s.go(sc);
    let _ = s.worker.drain();
}

pub const SCENES: &[(&str, fn(&mut App))] = &[
    ("welcome", |s| s.phase = Phase::Welcome),
    ("unlock", |s| s.phase = Phase::Locked),
    ("sample", load_sample),
    ("overview", |s| screen(s, Screen::Overview)),
    ("transactions", |s| screen(s, Screen::Transactions)),
    ("review", |s| {
        screen(s, Screen::Transactions);
        s.txv.category = Some(None);
        s.refresh_txn_rows();
    }),
    ("budget", |s| screen(s, Screen::Budget)),
    ("envelope", |s| {
        screen(s, Screen::Budget);
        s.exec_unchecked(cw_core::Command::SetBudgetMode(cw_core::BudgetMode::Envelope));
    }),
    ("reports", |s| screen(s, Screen::Reports)),
    ("reports-trends", |s| {
        screen(s, Screen::Reports);
        s.report_tab = ReportTab::Trends;
    }),
    ("reports-merchants", |s| {
        screen(s, Screen::Reports);
        s.report_tab = ReportTab::Merchants;
    }),
    ("reports-cashflow", |s| {
        screen(s, Screen::Reports);
        s.report_tab = ReportTab::CashFlow;
    }),
    ("ask", |s| {
        screen(s, Screen::Ask);
        crate::ui::ask::submit_question(s, "What did I spend on groceries in October vs September?");
        let _ = crate::replies::drain_now(s);
    }),
    ("accounts", |s| screen(s, Screen::Accounts)),
    ("bills", |s| screen(s, Screen::Bills)),
    ("organize", |s| screen(s, Screen::Organize)),
    ("settings", |s| screen(s, Screen::Settings)),
    ("import", |s| {
        load_sample(s);
        crate::ui::import::open_fixture(s);
    }),
    ("trial-ending", |s| {
        load_sample(s);
        s.now += chrono::Duration::days(12);
        s.refresh_entitlement();
    }),
    ("expired", |s| {
        load_sample(s);
        s.now += chrono::Duration::days(30);
        s.refresh_entitlement();
    }),
    ("paywall", |s| {
        load_sample(s);
        s.now += chrono::Duration::days(30);
        s.refresh_entitlement();
        s.dialog = Some(Dialog::Paywall);
    }),
    ("enter-license", |s| {
        load_sample(s);
        s.dialog = Some(Dialog::License(Default::default()));
    }),
    ("licensed", |s| {
        load_sample(s);
        let raw = include_str!("../../crates/cw-license/testdata/vectors.json");
        let v: serde_json::Value = serde_json::from_str(raw).expect("vectors");
        let key = v["licenses"][0]["key"].as_str().expect("key").to_string();
        let _ = s.license.activate(&key);
        s.refresh_entitlement();
        s.go(Screen::Settings);
    }),
    ("edit-txn", |s| {
        screen(s, Screen::Transactions);
        if let Some(id) = s.txv.rows.first().copied() {
            crate::ui::transactions::open_editor(s, id);
        }
    }),
];
