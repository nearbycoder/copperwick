//! Modal dialogs and the in-window pop-up menu (for Linux, which has no native pop-up menus).

use rune::{El, PopupMenuRequest, Tx, col, row, text};
use rune_kit::{Button, ButtonVariant, Dialog as KitDialog, Kit, Menu, TextArea};

use super::widgets as w;
use crate::state::*;
use crate::theme::{Colors, ty};
use crate::worker::Job;

pub fn popup_fallback(s: &mut App, req: PopupMenuRequest, _tx: &mut Tx) {
    s.popup = Some(req);
}

pub fn close(s: &mut App) {
    s.dialog = None;
    s.open_popup = None;
}

/// Footer buttons, right-aligned.
pub fn buttons(items: Vec<El>) -> El {
    let mut r = row().w_full().pt(6.0).gap(8.0).justify_end();
    for i in items {
        r = r.child(i);
    }
    r
}

pub fn error_line(e: &Option<String>, c: &Colors) -> Option<El> {
    e.as_ref().map(|e| {
        text(e.clone()).key("form-error").font(ty::BODY).color(c.rose).wrap().live_region(rune::LiveRegion::Assertive)
    })
}

pub fn build(s: &App, k: &Kit, c: &Colors, layer: &mut Vec<El>) {
    if let Some(req) = &s.popup {
        let _ = Menu::from_popup_menu("popup-fallback", req, |s: &mut App, picked, tx: &mut Tx| {
            s.popup = None;
            tx.resolve_popup_menu(picked);
        })
        .build(k, layer);
    }
    let Some(d) = &s.dialog else { return };
    let mut sub: Vec<El> = vec![];
    let (key, title, desc, body, width): (&str, String, Option<String>, El, f32) = match d {
        Dialog::EditTxn(f) => (
            "dlg-txn",
            if f.id.is_some() { "Edit transaction".into() } else { "New transaction".into() },
            None,
            super::transactions::editor(s, f, k, c, &mut sub),
            500.0,
        ),
        Dialog::Account(f) => (
            "dlg-account",
            if f.id.is_some() { "Edit account".into() } else { "New account".into() },
            None,
            super::accounts::account_form(s, f, k, c, &mut sub),
            460.0,
        ),
        Dialog::Value(f) => (
            "dlg-value",
            "Update value".into(),
            Some("For homes, cars and other things you value by hand.".into()),
            super::accounts::value_form(s, f, k, c),
            400.0,
        ),
        Dialog::Goal(f) => (
            "dlg-goal",
            if f.id.is_some() { "Edit goal".into() } else { "New goal".into() },
            None,
            super::bills::goal_form(s, f, k, c, &mut sub),
            460.0,
        ),
        Dialog::Rule(f) => (
            "dlg-rule",
            if f.id.is_some() { "Edit rule".into() } else { "New rule".into() },
            Some("Rules run before the categorizer, on every import.".into()),
            super::organize::rule_form(s, f, k, c, &mut sub),
            540.0,
        ),
        Dialog::Category(f) => (
            "dlg-category",
            if f.id.is_some() { "Rename category".into() } else { "New category".into() },
            None,
            super::organize::category_form(s, f, k, c, &mut sub),
            420.0,
        ),
        Dialog::Rate(f) => (
            "dlg-rate",
            format!("Exchange rate for {}", f.currency),
            Some(format!("How many {} one {} buys, from this date on.", s.currency(), f.currency)),
            super::settings::rate_form(s, f, k, c),
            420.0,
        ),
        Dialog::Passphrase(f) => {
            ("dlg-passphrase", "Passphrase".into(), None, super::settings::passphrase_form(s, f, k, c), 440.0)
        }
        Dialog::License(f) => (
            "dlg-license",
            "Enter your license key".into(),
            Some(
                "It's in your purchase email. Copperwick checks it on this computer; nothing is sent anywhere.".into(),
            ),
            license_form(f, k, c),
            480.0,
        ),
        Dialog::Paywall => ("dlg-paywall", "Your trial has ended".into(), None, paywall(k, c), 460.0),
        Dialog::Confirm(cf) => {
            let (t, b, action) = confirm_text(s, cf);
            ("dlg-confirm", t, Some(b), confirm_buttons(cf.clone(), action, k), 420.0)
        }
        Dialog::About => ("dlg-about", "About Copperwick".into(), None, about(s, k, c), 440.0),
    };
    let body = col().key("dlg-body").w_full().px(18.0).pb(18.0).child(body);
    let mut dlg = KitDialog::new(key, title).open(true).fit().width(width).child(body).on_close(close);
    if let Some(dd) = desc {
        dlg = dlg.description(dd);
    }
    dlg.build(k, layer);
    layer.extend(sub);
}

fn license_form(f: &LicenseForm, k: &Kit, c: &Colors) -> El {
    let mut b = col().w_full().gap(12.0).child(
        TextArea::new(&f.key)
            .label("License key")
            .placeholder("CW1-…")
            .width(None)
            .invalid(f.error.is_some())
            .on_edit(|s: &mut App| match &mut s.dialog {
                Some(Dialog::License(f)) => &mut f.key,
                _ => &mut s.ask.input,
            })
            .build(k)
            .key("license-input"),
    );
    if let Some(e) = error_line(&f.error, c) {
        b = b.child(e);
    }
    b.child(buttons(vec![
        Button::new("Buy a license")
            .variant(ButtonVariant::Ghost)
            .on_press_tx(|s: &mut App, tx: &mut Tx| crate::actions::open_buy(s, tx))
            .build(k)
            .key("license-buy"),
        Button::new("Activate")
            .variant(ButtonVariant::Contrast)
            .on_press(|s: &mut App| {
                let Some(Dialog::License(f)) = &s.dialog else { return };
                let key = f.key.text.clone();
                match s.license.activate(&key) {
                    Ok(l) => {
                        s.save_license();
                        s.dialog = None;
                        s.toast(format!("Activated for {}. Thank you!", l.holder()), ToastKind::Success);
                    }
                    Err(e) => {
                        if let Some(Dialog::License(f)) = &mut s.dialog {
                            f.error = Some(e.to_string());
                        }
                    }
                }
            })
            .build(k)
            .key("license-activate"),
    ]))
}

fn paywall(k: &Kit, c: &Colors) -> El {
    let line = |ok: bool, s_: &str| {
        row()
            .gap(10.0)
            .center_y()
            .child(text(if ok { "✓" } else { "—" }).font(ty::BODY_MEDIUM).color(if ok { c.sage } else { c.ink_faint }))
            .child(text(s_.to_string()).font(ty::BODY).color(if ok { c.ink } else { c.ink_faint }))
    };
    col()
        .w_full()
        .gap(14.0)
        .child(super::onboarding::vault_dial(c, 64.0))
        .child(w::body("Your ledger is safe and still yours. Copperwick is read-only until you buy a license: one payment, no subscription, every 1.x update included.", c))
        .child(
            col()
                .gap(6.0)
                .child(line(true, "View everything, run reports and ask questions"))
                .child(line(true, "Export to CSV and JSON at any time"))
                .child(line(false, "Import new files, edit, budget and categorize")),
        )
        .child(
            row()
                .gap(10.0)
                .center_y()
                .child(text("$39").font(ty::FIGURE_L).color(c.ink))
                .child(text("$59").font(ty::BODY).color(c.ink_faint).strike(0, 3, None))
                .child(w::small("launch price · 14-day refunds", c)),
        )
        .child(buttons(vec![
            Button::new("I have a key")
                .variant(ButtonVariant::Ghost)
                .on_press(|s: &mut App| s.dialog = Some(Dialog::License(Default::default())))
                .build(k)
                .key("paywall-key"),
            Button::new("Buy Copperwick")
                .variant(ButtonVariant::Contrast)
                .on_press_tx(|s: &mut App, tx: &mut Tx| crate::actions::open_buy(s, tx))
                .build(k)
                .key("paywall-buy"),
        ]))
}

fn confirm_text(s: &App, cf: &Confirm) -> (String, String, &'static str) {
    match cf {
        Confirm::DeleteTxns(ids) => (
            if ids.len() == 1 { "Delete this transaction?".into() } else { format!("Delete {} transactions?", ids.len()) },
            "You can undo this right after.".into(),
            "Delete",
        ),
        Confirm::UndoImport(id) => {
            let n = s.book.txns.iter().filter(|t| t.import_id == Some(*id)).count();
            ("Undo this import?".into(), format!("This removes the {n} transactions it added."), "Remove")
        }
        Confirm::DeleteCategory(id) => (
            format!("Delete “{}”?", s.book.category_name(Some(*id))),
            "Its transactions become uncategorized and its budgets are removed.".into(),
            "Delete",
        ),
        Confirm::DeleteRule(_) => ("Delete this rule?".into(), "Transactions it already categorized keep their category.".into(), "Delete"),
        Confirm::DeleteGoal(_) => ("Delete this goal?".into(), "Your money isn't touched.".into(), "Delete"),
        Confirm::RemoveAccount(id) => {
            let has = s.book.txns.iter().any(|t| t.account_id == *id);
            (
                "Remove this account?".into(),
                if has { "It has transactions, so it will be closed and hidden; its history stays in reports.".into() } else { "It has no transactions and will be deleted.".into() },
                "Remove",
            )
        }
        Confirm::Restore(p) => (
            "Restore this backup?".into(),
            format!("Your current ledger is saved as a backup first, then replaced with {}.", crate::paths::file_name(p)),
            "Restore",
        ),
        Confirm::Deactivate => (
            "Remove the license from this computer?".into(),
            "Copperwick becomes read-only here. Enter the same key on your other computer; you can re-enter it here any time.".into(),
            "Remove license",
        ),
        Confirm::LeaveSample => (
            "Start your own ledger?".into(),
            "The sample data is deleted and you'll set up a fresh, empty ledger.".into(),
            "Start fresh",
        ),
    }
}

fn confirm_buttons(cf: Confirm, action: &'static str, k: &Kit) -> El {
    buttons(vec![
        Button::new("Cancel").variant(ButtonVariant::Ghost).on_press(close).build(k).key("confirm-cancel"),
        Button::new(action)
            .variant(ButtonVariant::Danger)
            .on_press(move |s: &mut App| {
                s.dialog = None;
                run_confirm(s, cf.clone());
            })
            .build(k)
            .key("confirm-ok"),
    ])
}

fn run_confirm(s: &mut App, cf: Confirm) {
    use cw_core::Command;
    match cf {
        Confirm::DeleteTxns(ids) => {
            let n = ids.len();
            if s.exec(Command::DeleteTxns(ids)) {
                s.txv.table.clear_selection();
                s.toast(format!("Deleted {n} transaction{}", if n == 1 { "" } else { "s" }), ToastKind::Info);
            }
        }
        Confirm::UndoImport(id) => {
            s.exec(Command::UndoImport(id));
        }
        Confirm::DeleteCategory(id) => {
            s.exec(Command::DeleteCategory { id, reassign_to: None });
        }
        Confirm::DeleteRule(id) => {
            s.exec(Command::DeleteRule(id));
        }
        Confirm::DeleteGoal(id) => {
            s.exec(Command::DeleteGoal(id));
        }
        Confirm::RemoveAccount(id) => {
            s.exec(Command::RemoveAccount(id));
        }
        Confirm::Restore(p) => s.worker.send(Job::Restore { backup: p }),
        Confirm::Deactivate => {
            s.license.deactivate();
            s.save_license();
            s.toast("License removed from this computer.", ToastKind::Info);
        }
        Confirm::LeaveSample => leave_sample(s),
    }
}

/// Replace the sample ledger with a fresh one.
fn leave_sample(s: &mut App) {
    let currency = s.book.base_currency().to_string();
    let init = cw_core::defaults::new_book_changes(&currency, &s.today.format("%Y-%m-%d").to_string());
    // A fresh book: delete everything in the sample ledger, then set up defaults.
    let mut cs = cw_core::ChangeSet::default();
    for t in &s.book.txns {
        cs.push(cw_core::Change::TxnDeleted(t.id));
    }
    for v in &s.book.valuations {
        cs.push(cw_core::Change::ValuationDeleted(v.id));
    }
    for r in &s.book.recurring {
        cs.push(cw_core::Change::RecurringDeleted(r.id));
    }
    for g in &s.book.goals {
        cs.push(cw_core::Change::GoalDeleted(g.id));
    }
    for r in &s.book.rules {
        cs.push(cw_core::Change::RuleDeleted(r.id));
    }
    for ((m, c), _) in &s.book.budgets {
        cs.push(cw_core::Change::Budget { month: *m, category_id: *c, amount: None });
    }
    for i in &s.book.imports {
        cs.push(cw_core::Change::ImportDeleted(i.id));
    }
    for p in &s.book.payees {
        cs.push(cw_core::Change::PayeeDeleted(p.id));
    }
    for a in &s.book.accounts {
        cs.push(cw_core::Change::AccountDeleted(a.id));
    }
    for r in &s.book.rates {
        cs.push(cw_core::Change::RateDeleted { currency: r.currency.clone(), date: r.date });
    }
    for c in &s.book.categories {
        cs.push(cw_core::Change::CategoryDeleted(c.id));
    }
    for g in &s.book.groups {
        cs.push(cw_core::Change::GroupDeleted(g.id));
    }
    cs.push(cw_core::Change::Meta { key: cw_core::book::META_SAMPLE.into(), value: None });
    cs.extend(init);
    s.book.apply_changes(&cs);
    s.worker.send(Job::Persist(cs));
    s.undo.clear();
    s.redo.clear();
    s.cats = cw_core::categorize::Categorizer::train(&s.book);
    s.sync_trial();
    s.after_change();
    s.go(crate::state::Screen::Import);
    s.toast("Your new ledger is ready. Start by importing a file from your bank.", ToastKind::Success);
}

fn about(s: &App, k: &Kit, c: &Colors) -> El {
    let lic = match s.ent.license() {
        Some(l) => format!("Licensed to {}", l.holder()),
        None => s.ent.badge(),
    };
    col()
        .w_full()
        .gap(10.0)
        .child(row().gap(10.0).center_y().child(super::coin(c, 30.0)).child(text(format!("Copperwick {}", env!("CARGO_PKG_VERSION"))).font(ty::TITLE).color(c.ink)))
        .child(w::body("A private, local-first budget. Your data stays on this computer.", c))
        .child(w::small(lic, c))
        .child(w::small("Built with Rune. On-device model: Qwen3 (Apache-2.0) via llama.cpp (MIT). Full notices: THIRD_PARTY_NOTICES.md in the app folder.", c))
        .child(buttons(vec![Button::new("Close").variant(ButtonVariant::Neutral).on_press(close).build(k).key("about-close")]))
}
