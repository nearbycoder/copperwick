//! The import wizard: file → layout (CSV) → account → review → done.

use std::path::PathBuf;

use cw_core::model::*;
use cw_core::{Command, format_minor};
use cw_import::{ColumnMapping, DateFormat, Detection, FileFormat, SignConvention};
use rune::{El, TextEdit, Tx, col, el, row, text};
use rune_kit::{Button, ButtonVariant, Checkbox, ControlSize, Field, Kit, Select, TextInput};

use super::widgets as w;
use crate::state::*;
use crate::theme::{Colors, ty};

const ROLES: [&str; 11] = [
    "Ignore",
    "Date",
    "Payee / description",
    "Amount",
    "Money out",
    "Money in",
    "Memo",
    "Bank category",
    "Balance",
    "Check number",
    "Reference",
];

fn role_of(m: &ColumnMapping, col_i: usize) -> &'static str {
    let is = |o: Option<usize>| o == Some(col_i);
    if is(m.date) {
        "Date"
    } else if is(m.payee) {
        "Payee / description"
    } else if is(m.amount) {
        "Amount"
    } else if is(m.debit) {
        "Money out"
    } else if is(m.credit) {
        "Money in"
    } else if is(m.memo) {
        "Memo"
    } else if is(m.category) {
        "Bank category"
    } else if is(m.balance) {
        "Balance"
    } else if is(m.check_number) {
        "Check number"
    } else if is(m.reference) {
        "Reference"
    } else {
        "Ignore"
    }
}

fn set_role(m: &mut ColumnMapping, col_i: usize, role: &str) {
    for slot in [
        &mut m.date,
        &mut m.alt_date,
        &mut m.payee,
        &mut m.memo,
        &mut m.amount,
        &mut m.debit,
        &mut m.credit,
        &mut m.kind,
        &mut m.category,
        &mut m.check_number,
        &mut m.balance,
        &mut m.currency,
        &mut m.reference,
    ] {
        if *slot == Some(col_i) {
            *slot = None;
        }
    }
    let slot = match role {
        "Date" => &mut m.date,
        "Payee / description" => &mut m.payee,
        "Amount" => &mut m.amount,
        "Money out" => &mut m.debit,
        "Money in" => &mut m.credit,
        "Memo" => &mut m.memo,
        "Bank category" => &mut m.category,
        "Balance" => &mut m.balance,
        "Check number" => &mut m.check_number,
        "Reference" => &mut m.reference,
        _ => return,
    };
    *slot = Some(col_i);
}

/// The file was read and sniffed.
pub fn on_file_read(s: &mut App, path: PathBuf, result: Result<(Vec<u8>, Detection), String>) {
    let (bytes, mut detection) = match result {
        Ok(x) => x,
        Err(e) => {
            s.toast(format!("Couldn't import {}: {e}", crate::paths::file_name(&path)), ToastKind::Error);
            return;
        }
    };
    let fp = cw_import::fingerprint(&detection);
    let mut used_profile = false;
    let mut account = None;
    if let Some((p, acct)) = s.profiles.iter().find(|(p, _)| p.fingerprint == fp).cloned() {
        used_profile = cw_import::apply_profile(&mut detection, &p);
        account = acct.filter(|a| s.book.account(*a).is_some_and(|a| !a.closed));
    }
    let needs_mapping = detection.format == FileFormat::Delimited && !used_profile;
    let name = crate::paths::file_name(&path);
    let hint = &detection.account;
    // Match an existing account by its masked number when the file states one.
    if account.is_none()
        && let Some(num) = &hint.number_masked
    {
        account = s
            .book
            .accounts
            .iter()
            .find(|a| !a.closed && a.number_masked.as_deref() == Some(num.as_str()))
            .map(|a| a.id);
    }
    let kind = match hint.kind.as_deref() {
        Some("savings") => AccountKind::Savings,
        Some("credit") => AccountKind::Credit,
        Some("cash") => AccountKind::Cash,
        Some("investment") => AccountKind::Investment,
        Some("other") => AccountKind::Other,
        _ => AccountKind::Checking,
    };
    // A name from the file (its account name, or bank + type + last digits), else from the file name.
    let guess_name = hint
        .name
        .clone()
        .filter(|n| !n.trim().is_empty())
        .or_else(|| {
            // The masked number is shown under the name already.
            hint.institution.as_ref().map(|inst| format!("{inst} {}", kind.label()))
        })
        .unwrap_or_else(|| guess_account_name(&name));
    let mapping_preview =
        if needs_mapping { ImportWizard::compute_mapping_preview(&bytes, &detection) } else { Ok((0, Vec::new())) };
    s.import = Some(ImportWizard {
        step: if needs_mapping { ImportStep::Mapping } else { ImportStep::Account },
        path,
        bytes,
        detection,
        mapping_preview,
        profile_name: TextEdit::new(guess_name.clone()),
        account,
        new_account_name: TextEdit::new(guess_name),
        new_account_kind: kind,
        plan: None,
        error: None,
        done: None,
        used_profile,
    });
    s.go(Screen::Import);
}

fn guess_account_name(file: &str) -> String {
    let stem = file.rsplit_once('.').map(|(a, _)| a).unwrap_or(file);
    let cleaned: String = stem.chars().map(|c| if c.is_alphanumeric() { c } else { ' ' }).collect();
    let words: Vec<&str> =
        cleaned.split_whitespace().filter(|w| !w.chars().all(|c| c.is_ascii_digit()) && w.len() > 1).take(3).collect();
    if words.is_empty() {
        "Checking".into()
    } else {
        words
            .iter()
            .map(|w| {
                let mut c = w.chars();
                c.next().map(|f| f.to_uppercase().collect::<String>() + c.as_str()).unwrap_or_default()
            })
            .collect::<Vec<_>>()
            .join(" ")
    }
}

/// Headless scenes: open a bundled sample bank file.
pub fn open_fixture(s: &mut App) {
    let bytes = SAMPLE_CSV.as_bytes().to_vec();
    match cw_import::detect(&bytes, Some("harbor-checking-november.csv")) {
        Ok(d) => on_file_read(s, PathBuf::from("harbor-checking-november.csv"), Ok((bytes, d))),
        Err(e) => s.toast(e.to_string(), ToastKind::Error),
    }
}

/// Headless scene: advance the bundled sample CSV straight to Step 3 (Review) with duplicates and a matched transfer.
pub fn open_fixture_review(s: &mut App) {
    if let Some(savings) = s.book.accounts.iter().find(|a| a.name == "Rainy Day Savings").map(|a| a.id) {
        s.exec(Command::AddTxn(cw_core::command::NewTxn {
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
    open_fixture(s);
    build_plan(s);
}

const SAMPLE_CSV: &str = "Account: Everyday Checking ••4471\nStatement period: 11/16/2026 - 11/28/2026\n\nPosting Date,Description,Amount,Type\n11/28/2026,\"WILLOWBROOK HARDWARE 0031\",-42.10,DEBIT\n11/27/2026,\"SQ *CORNER GRIND COFFEE\",-5.75,DEBIT\n11/27/2026,\"ONLINE TRANSFER TO SAV ••9902\",-250.00,DEBIT\n11/26/2026,\"POS DEBIT FERNWOOD MARKET #212 PORTLAND OR\",-64.18,DEBIT\n11/25/2026,\"SQ *SATURDAY FARMERS MARKET\",-146.09,DEBIT\n11/25/2026,\"PEERPAY *J MORALES\",-60.00,DEBIT\n11/22/2026,\"CHECK 1042\",-125.00,DEBIT\n11/22/2026,\"JUNIPER CARD SVCS PAYMENT\",-1301.55,DEBIT\n11/20/2026,\"HARBOR CU AUTO LOAN PMT\",-385.00,DEBIT\n11/20/2026,\"DIRECT DEP HALCYON LABS PAYROLL PPD\",2846.12,CREDIT\n11/18/2026,\"CASCADE WATER & SEWER AUTOPAY\",-39.39,DEBIT\n11/16/2026,\"ONLINE TRANSFER TO SAV ••9902\",-400.00,DEBIT\n";

fn wizard_steps(step: ImportStep, c: &Colors) -> El {
    let steps = [
        ("Layout", ImportStep::Mapping),
        ("Account", ImportStep::Account),
        ("Review", ImportStep::Review),
        ("Done", ImportStep::Done),
    ];
    let idx = steps.iter().position(|(_, s)| *s == step).unwrap_or(0);
    let mut r = row().key("import-steps").gap(8.0).center_y();
    for (i, (name, _)) in steps.iter().enumerate() {
        let active = i == idx;
        let done = i < idx;
        r = r.child(
            row()
                .gap(6.0)
                .center_y()
                .child(
                    row()
                        .size(20.0, 20.0)
                        .radius(10.0)
                        .center()
                        .fill(if active {
                            c.copper
                        } else if done {
                            c.sage
                        } else {
                            c.rule
                        })
                        .child(
                            text(if done { "✓".to_string() } else { (i + 1).to_string() })
                                .font(ty::SMALL_MEDIUM)
                                .color(if active || done { c.paper } else { c.ink_faint }),
                        ),
                )
                .child(text(*name).font(if active { ty::BODY_MEDIUM } else { ty::BODY }).color(if active {
                    c.ink
                } else {
                    c.ink_faint
                })),
        );
        if i < steps.len() - 1 {
            r = r.child(el().w(24.0).h(1.0).fill(c.rule_strong));
        }
    }
    r
}

fn drop_zone(s: &App, k: &Kit, c: &Colors) -> El {
    let body = col()
        .key("drop-zone")
        .w_full()
        .py(56.0)
        .px(24.0)
        .gap(12.0)
        .items_center()
        .radius(16.0)
        .border(2.0, c.rule_strong)
        .fill(c.card)
        .child(w::receipt_mark(c))
        .child(text("Drop a bank or card file here").font(ty::TITLE).color(c.ink))
        .child(w::body("CSV, OFX, QFX or QIF, as downloaded from your bank's website. Nothing is uploaded: the file is read on this computer.", c).max_w(460.0))
        .child(
            Button::new("Choose a file…")
                .variant(ButtonVariant::Contrast)
                .on_press(|s: &mut App, tx: &mut Tx| crate::actions::pick_import_file(s, tx))
                .build(k)
                .key("import-choose"),
        )
        .accepts_drag(|_: &App, paths: &[PathBuf]| paths.len() == 1)
        .on_drop_files(|s: &mut App, paths: &[PathBuf], _: &mut Tx| {
            if let Some(p) = paths.first() {
                crate::actions::start_import(s, p.clone());
            }
        });
    let mut history = col().key("import-history").w_full().gap(0.0);
    let mut imports: Vec<&ImportRecord> = s.book.imports.iter().collect();
    imports.sort_by(|a, b| b.imported_at.cmp(&a.imported_at));
    for i in imports.into_iter().take(12) {
        let id = i.id;
        let acct = s.book.account(i.account_id).map(|a| a.name.clone()).unwrap_or_default();
        history = history.child(w::ledger_line(
            col().gap(2.0).child(text(i.file_name.clone()).font(ty::BODY_MEDIUM).color(c.ink).truncate()).child(
                w::small(
                    format!(
                        "{} · {} · {} added, {} skipped",
                        acct,
                        i.imported_at.get(..10).unwrap_or(""),
                        i.added,
                        i.skipped
                    ),
                    c,
                ),
            ),
            Button::new("Undo")
                .variant(ButtonVariant::Ghost)
                .control_size(ControlSize::Small)
                .on_press(move |s: &mut App| {
                    s.dialog = Some(Dialog::Confirm(Confirm::UndoImport(id)));
                })
                .build(k)
                .key(format!("undo-import-{id}")),
            c,
        ));
    }
    let mut page = col().key("import").w_full().gap(16.0).child(body);
    if !s.book.imports.is_empty() {
        page = page.child(w::card(c).child(w::label("Recent imports", c)).child(history));
    }
    page.child(
        w::card(c)
            .key("import-help")
            .child(w::label("Getting your bank's file", c))
            .child(w::body("In your bank's website, open the account and look for Download, Export or Statements. Choose CSV, OFX, QFX (Quicken) or QIF. Copperwick recognises the layout, remembers it for next time, skips anything you've already imported and spots transfers between your accounts.", c)),
    )
}

pub fn view(s: &App, k: &Kit, c: &Colors, layer: &mut Vec<El>) -> El {
    let Some(wz) = &s.import else { return drop_zone(s, k, c) };
    let file = crate::paths::file_name(&wz.path);
    let det = &wz.detection;
    let header = col()
        .w_full()
        .gap(10.0)
        .child(
            row()
                .w_full()
                .justify_between()
                .center_y()
                .child(col().gap(2.0).child(text(file.clone()).font(ty::TITLE).color(c.ink)).child(w::small(
                    format!(
                        "{} · {}{}",
                        det.format.label(),
                        match det.encoding {
                            cw_import::TextEncoding::Utf8 | cw_import::TextEncoding::Utf8Bom => "UTF-8",
                            cw_import::TextEncoding::Utf16Le | cw_import::TextEncoding::Utf16Be => "UTF-16",
                            cw_import::TextEncoding::Windows1252 => "Windows-1252",
                        },
                        if wz.used_profile { " · using your saved layout" } else { "" }
                    ),
                    c,
                )))
                .child(
                    Button::new("Cancel")
                        .variant(ButtonVariant::Ghost)
                        .control_size(ControlSize::Small)
                        .on_press(|s: &mut App| s.import = None)
                        .build(k)
                        .key("import-cancel"),
                ),
        )
        .child(wizard_steps(wz.step, c));
    let body = match wz.step {
        ImportStep::Mapping => mapping(s, wz, k, c, layer),
        ImportStep::Account => account_step(s, wz, k, c, layer),
        ImportStep::Review => review(s, wz, k, c),
        ImportStep::Done => done(wz, k, c),
    };
    let mut page = col().key("import").w_full().gap(16.0).child(header);
    if let Some(e) = &wz.error {
        page = page.child(
            text(e.clone())
                .key("import-error")
                .font(ty::BODY)
                .color(c.rose)
                .wrap()
                .live_region(rune::LiveRegion::Assertive),
        );
    }
    page.child(body)
}

fn wiz(s: &mut App) -> Option<&mut ImportWizard> {
    s.import.as_mut()
}

fn mapping(s: &App, wz: &ImportWizard, k: &Kit, c: &Colors, layer: &mut Vec<El>) -> El {
    let Some(layout) = &wz.detection.csv else { return w::body("Nothing to map.", c) };
    let mut notes = col().gap(4.0);
    for n in &wz.detection.notes {
        notes = notes.child(text(format!("• {n}")).font(ty::SMALL).color(c.ink_soft).wrap());
    }
    if wz.detection.confidence < 0.8 {
        notes = notes.child(
            text("Please check the columns below: Copperwick wasn't sure about this layout.")
                .font(ty::SMALL_MEDIUM)
                .color(c.copper)
                .wrap(),
        );
    }
    // Column role pickers with a preview of each column.
    let mut cols = el().key("map-columns").w_full().auto_fit_columns(175.0).gap(10.0);
    for (i, h) in layout.headers.iter().enumerate() {
        let key = format!("map-col-{i}");
        let current = role_of(&layout.mapping, i);
        let sel = Select::new(key.clone(), &ROLES)
            .current(Some(current))
            .open(s.open_popup.as_deref() == Some(key.as_str()))
            .label(format!("Column {}: {h}", i + 1))
            .fill()
            .on_toggle({
                let key = key.clone();
                move |s: &mut App| {
                    s.open_popup = if s.open_popup.as_deref() == Some(key.as_str()) { None } else { Some(key.clone()) }
                }
            })
            .on_close(|s: &mut App| s.open_popup = None)
            .on_choose(move |s: &mut App, v: &str, _: &mut Tx| {
                if let Some(wz) = wiz(s) {
                    if let Some(l) = &mut wz.detection.csv {
                        set_role(&mut l.mapping, i, v);
                        // Separate in/out columns imply the matching sign convention.
                        if l.mapping.debit.is_some() || l.mapping.credit.is_some() {
                            l.sign = SignConvention::DebitCreditColumns;
                        } else if l.sign == SignConvention::DebitCreditColumns {
                            l.sign = SignConvention::Standard;
                        }
                    }
                    wz.refresh_mapping_preview();
                }
                s.open_popup = None;
            })
            .build(k, layer);
        let mut sample = col().gap(3.0).w_full().min_w(0.0);
        for r in wz.detection.preview.iter().take(4) {
            sample =
                sample.child(text(r.get(i).cloned().unwrap_or_default()).font(ty::SMALL).color(c.ink_faint).truncate());
        }
        cols = cols.child(
            col()
                .key(format!("map-{i}"))
                .w_full()
                .min_w(0.0)
                .gap(6.0)
                .padding(10.0)
                .radius(10.0)
                .border(1.0, c.rule)
                .fill(c.well)
                .child(text(h.clone()).font(ty::SMALL_MEDIUM).color(c.ink).truncate())
                .child(sel)
                .child(sample),
        );
    }
    let date_opts = ["Year-month-day", "Month/day/year", "Day/month/year", "Month names"];
    let date_cur = match layout.date_format {
        DateFormat::YearMonthDay => "Year-month-day",
        DateFormat::MonthDayYear => "Month/day/year",
        DateFormat::DayMonthYear => "Day/month/year",
        DateFormat::Named => "Month names",
    };
    let sign_opts = ["Negative is money out", "Positive is money out (card statements)", "Separate in and out columns"];
    let sign_cur = match layout.sign {
        SignConvention::Standard => sign_opts[0],
        SignConvention::Inverted => sign_opts[1],
        _ => sign_opts[2],
    };
    let date_sel = Select::new("map-date", &date_opts)
        .current(Some(date_cur))
        .open(s.open_popup.as_deref() == Some("map-date"))
        .label("Date format")
        .width(200.0)
        .on_toggle(|s: &mut App| {
            s.open_popup = if s.open_popup.as_deref() == Some("map-date") { None } else { Some("map-date".into()) }
        })
        .on_close(|s: &mut App| s.open_popup = None)
        .on_choose(|s: &mut App, v: &str, _: &mut Tx| {
            if let Some(wz) = wiz(s) {
                if let Some(l) = &mut wz.detection.csv {
                    l.date_format = match v {
                        "Year-month-day" => DateFormat::YearMonthDay,
                        "Month/day/year" => DateFormat::MonthDayYear,
                        "Day/month/year" => DateFormat::DayMonthYear,
                        _ => DateFormat::Named,
                    };
                }
                wz.refresh_mapping_preview();
            }
            s.open_popup = None;
        })
        .build(k, layer);
    let sign_sel = Select::new("map-sign", &sign_opts)
        .current(Some(sign_cur))
        .open(s.open_popup.as_deref() == Some("map-sign"))
        .label("Amounts")
        .width(300.0)
        .on_toggle(|s: &mut App| {
            s.open_popup = if s.open_popup.as_deref() == Some("map-sign") { None } else { Some("map-sign".into()) }
        })
        .on_close(|s: &mut App| s.open_popup = None)
        .on_choose(|s: &mut App, v: &str, _: &mut Tx| {
            if let Some(wz) = wiz(s) {
                if let Some(l) = &mut wz.detection.csv {
                    l.sign = if v.starts_with("Positive") {
                        SignConvention::Inverted
                    } else if v.starts_with("Separate") {
                        SignConvention::DebitCreditColumns
                    } else {
                        SignConvention::Standard
                    };
                }
                wz.refresh_mapping_preview();
            }
            s.open_popup = None;
        })
        .build(k, layer);
    // Cached preview of how rows will import (recomputed only when mapping changes).
    let preview = match &wz.mapping_preview {
        Ok((total_rows, rows)) => {
            let mut list = col().key("map-preview").w_full();
            for (date, payee, amount_minor) in rows {
                list = list.child(
                    row()
                        .w_full()
                        .py(5.0)
                        .gap(12.0)
                        .border_sides([0.0, 0.0, 1.0, 0.0], c.rule)
                        .child(
                            row()
                                .w(96.0)
                                .child(text(date.format("%Y-%m-%d").to_string()).font(ty::SMALL).color(c.ink_soft)),
                        )
                        .child(text(payee.clone()).font(ty::BODY).color(c.ink).truncate().grow(1.0))
                        .child(
                            text(format_minor(*amount_minor, s.currency()))
                                .font(ty::MONEY)
                                .color(if *amount_minor > 0 { c.sage } else { c.ink }),
                        ),
                );
            }
            col().w_full().gap(6.0).child(w::label(format!("Preview · {total_rows} transactions"), c)).child(list)
        }
        Err(e) => text(e.clone()).font(ty::BODY).color(c.rose).wrap(),
    };
    w::card(c)
        .key("mapping")
        .child(w::label("Check the layout", c))
        .child(notes)
        .child(cols)
        .child(
            row()
                .w_full()
                .gap(16.0)
                .flex_wrap()
                .child(col().w(210.0).child(Field::new().label("Dates").control(date_sel).build(k)))
                .child(col().w(300.0).child(Field::new().label("Amounts").control(sign_sel).build(k))),
        )
        .child(preview)
        .child(
            Field::new()
                .label("Remember this layout as")
                .control(
                    TextInput::new(&wz.profile_name)
                        .label("Layout name")
                        .width(Some(320.0))
                        .on_edit(|s: &mut App| match &mut s.import {
                            Some(w) => &mut w.profile_name,
                            None => &mut s.ask.input,
                        })
                        .build(k)
                        .key("profile-name"),
                )
                .suffix("Next time a file from this bank looks the same, Copperwick uses this layout automatically.")
                .build(k),
        )
        .child(
            row().w_full().justify_end().child(
                Button::new("Continue")
                    .variant(ButtonVariant::Contrast)
                    .on_press(|s: &mut App| {
                        if let Some(w) = &mut s.import {
                            w.error = None;
                            w.step = ImportStep::Account;
                        }
                    })
                    .build(k)
                    .key("map-continue"),
            ),
        )
}

fn account_step(s: &App, wz: &ImportWizard, k: &Kit, c: &Colors, layer: &mut Vec<El>) -> El {
    let accounts: Vec<String> = std::iter::once("A new account".to_string())
        .chain(
            s.book
                .accounts
                .iter()
                .filter(|a| !a.closed && !a.kind.is_manual())
                .map(|a| format!("{} ({})", a.name, a.currency)),
        )
        .collect();
    let current = wz
        .account
        .and_then(|id| s.book.account(id))
        .map(|a| format!("{} ({})", a.name, a.currency))
        .unwrap_or_else(|| "A new account".into());
    let sel = Select::new("imp-account", &accounts)
        .current(Some(&current))
        .open(s.open_popup.as_deref() == Some("imp-account"))
        .label("Import into")
        .width(320.0)
        .on_toggle(|s: &mut App| {
            s.open_popup =
                if s.open_popup.as_deref() == Some("imp-account") { None } else { Some("imp-account".into()) }
        })
        .on_close(|s: &mut App| s.open_popup = None)
        .on_choose(|s: &mut App, v: &str, _: &mut Tx| {
            let id = s.book.accounts.iter().find(|a| format!("{} ({})", a.name, a.currency) == v).map(|a| a.id);
            if let Some(w) = &mut s.import {
                w.account = id;
            }
            s.open_popup = None;
        })
        .build(k, layer);
    let mut card = w::card(c)
        .key("imp-account-card")
        .child(w::label("Which account is this?", c))
        .child(Field::new().label("Import into").control(sel).build(k));
    if wz.account.is_none() {
        let kinds = ["Checking", "Savings", "Credit card", "Cash", "Other"];
        let kind_cur = wz.new_account_kind.label();
        card = card.child(
            row()
                .gap(12.0)
                .child(
                    Field::new()
                        .label("New account name")
                        .control(
                            TextInput::new(&wz.new_account_name)
                                .label("New account name")
                                .width(Some(260.0))
                                .on_edit(|s: &mut App| match &mut s.import {
                                    Some(w) => &mut w.new_account_name,
                                    None => &mut s.ask.input,
                                })
                                .build(k)
                                .key("imp-new-name"),
                        )
                        .build(k),
                )
                .child(
                    Field::new()
                        .label("Type")
                        .control(
                            Select::new("imp-kind", &kinds)
                                .current(Some(kind_cur))
                                .open(s.open_popup.as_deref() == Some("imp-kind"))
                                .label("Account type")
                                .width(160.0)
                                .on_toggle(|s: &mut App| {
                                    s.open_popup = if s.open_popup.as_deref() == Some("imp-kind") {
                                        None
                                    } else {
                                        Some("imp-kind".into())
                                    }
                                })
                                .on_close(|s: &mut App| s.open_popup = None)
                                .on_choose(|s: &mut App, v: &str, _: &mut Tx| {
                                    if let Some(w) = &mut s.import {
                                        w.new_account_kind = match v {
                                            "Savings" => AccountKind::Savings,
                                            "Credit card" => AccountKind::Credit,
                                            "Cash" => AccountKind::Cash,
                                            "Other" => AccountKind::Other,
                                            _ => AccountKind::Checking,
                                        };
                                    }
                                    s.open_popup = None;
                                })
                                .build(k, layer),
                        )
                        .build(k),
                ),
        );
    }
    card.child(
        row()
            .w_full()
            .justify_between()
            .child(
                Button::new("Back")
                    .variant(ButtonVariant::Ghost)
                    .on_press(|s: &mut App| {
                        if let Some(w) = &mut s.import {
                            if w.detection.format == FileFormat::Delimited {
                                w.step = ImportStep::Mapping;
                                w.refresh_mapping_preview();
                            } else {
                                w.step = ImportStep::Account;
                            }
                        }
                    })
                    .build(k)
                    .key("acct-back"),
            )
            .child(
                Button::new("Review")
                    .variant(ButtonVariant::Contrast)
                    .on_press(build_plan)
                    .build(k)
                    .key("acct-continue"),
            ),
    )
}

/// Parse the file, make the account if needed, and plan the import.
fn build_plan(s: &mut App) {
    let Some(wz) = &s.import else { return };
    let name = crate::paths::file_name(&wz.path);
    let (wz_account, new_name, new_kind) =
        (wz.account, wz.new_account_name.text.trim().to_string(), wz.new_account_kind);
    let parsed = match cw_import::parse(&wz.bytes, &wz.detection) {
        Ok(p) => p,
        Err(e) => {
            if let Some(w) = &mut s.import {
                w.error = Some(e.to_string());
            }
            return;
        }
    };
    let account = match wz_account {
        Some(a) => a,
        None => {
            let currency = parsed.account.currency.clone().unwrap_or_else(|| s.currency().to_string());
            let cmd = Command::AddAccount(cw_core::NewAccount {
                name: if new_name.is_empty() { "Imported account".into() } else { new_name },
                kind: new_kind,
                currency,
                institution: parsed.account.institution.clone(),
                number_masked: parsed.account.number_masked.clone(),
                opening_balance: 0,
                opening_date: None,
                on_budget: !matches!(new_kind, AccountKind::Savings),
            });
            if !s.exec(cmd) {
                return;
            }
            let id = s.book.accounts.iter().map(|a| a.id).max().unwrap_or(0);
            // Opening balance from the file's stated balance, if any.
            if let Some((bal, on)) = parsed.account.balance {
                let after: i64 = parsed.txns.iter().filter(|t| t.date <= on).map(|t| t.amount_minor).sum();
                if let Some(a) = s.book.account(id).cloned() {
                    let earliest = parsed.date_range().map(|r| r.0.pred_opt().unwrap_or(r.0));
                    s.exec(Command::UpdateAccount(Account {
                        opening_balance: bal - after,
                        opening_date: earliest,
                        ..a
                    }));
                }
            }
            id
        }
    };
    let plan = cw_core::importer::plan(&s.book, &s.cats, &parsed, account, &name);
    if let Some(w) = &mut s.import {
        w.account = Some(account);
        w.plan = Some(plan);
        w.step = ImportStep::Review;
        w.error = None;
    }
}

fn review(s: &App, wz: &ImportWizard, k: &Kit, c: &Colors) -> El {
    let Some(plan) = &wz.plan else { return w::body("Nothing to review.", c) };
    let cur = s.book.account_currency(plan.account_id).to_string();
    let n_in = plan.included();
    let dups = plan.duplicates();
    let transfer_rows: std::collections::HashSet<usize> =
        plan.transfers.iter().filter(|t| t.include).map(|t| t.row).collect();
    let transfers = transfer_rows.len();
    // Transfers need no category; count the rest.
    let (categorized, left) =
        plan.rows.iter().enumerate().filter(|(i, r)| r.include && !transfer_rows.contains(i)).fold(
            (0usize, 0usize),
            |(done, left), (_, r)| {
                if r.category_id.is_some() { (done + 1, left) } else { (done, left + 1) }
            },
        );
    let summary = el()
        .key("review-summary")
        .w_full()
        .auto_fit_columns(195.0)
        .gap(14.0)
        .child(w::tile("rv-new", "To import", n_in.to_string(), w::small(format!("of {} rows", plan.rows.len()), c), c))
        .child(w::tile(
            "rv-dups",
            "Already imported",
            dups.to_string(),
            w::small(
                match plan.possible_duplicates() {
                    0 => "skipped as duplicates".to_string(),
                    n => format!("skipped · {n} more to check"),
                },
                c,
            ),
            c,
        ))
        .child(w::tile(
            "rv-transfers",
            "Transfers",
            transfers.to_string(),
            w::small("matched with other accounts", c),
            c,
        ))
        .child(w::tile(
            "rv-cats",
            "Categorized",
            categorized.to_string(),
            w::small(format!("{left} left to review"), c),
            c,
        ));
    let mut extra = col().w_full().gap(6.0);
    if let Some((stated, computed)) = plan.balance_check {
        let ok = stated == computed;
        extra = extra.child(text(if ok {
            format!("✓ The balance matches the file's: {}", format_minor(stated, &cur))
        } else {
            format!("The file says the balance is {}; after import the account will show {}. Older transactions may be missing, or the opening balance needs a tweak.", format_minor(stated, &cur), format_minor(computed, &cur))
        }).font(ty::SMALL).color(if ok { c.sage } else { c.copper }).wrap());
    }
    for wn in plan.warnings.iter().take(5) {
        extra =
            extra.child(text(format!("Line {}: {}", wn.line, wn.message)).font(ty::SMALL).color(c.ink_faint).wrap());
    }
    let mut list = col().key("review-rows").w_full();
    for (i, r) in plan.rows.iter().enumerate().take(250) {
        let is_tr = transfer_rows.contains(&i);
        let cat = if is_tr {
            ("Transfer".to_string(), c.blue)
        } else {
            match r.category_id {
                Some(cid) => (s.book.category_name(Some(cid)).to_string(), c.ink_soft),
                None => ("Uncategorized".to_string(), c.copper),
            }
        };
        let mut payee =
            row().gap(8.0).center_y().min_w(0.0).child(
                text(r.payee.clone()).font(ty::BODY).color(if r.include { c.ink } else { c.ink_faint }).truncate(),
            );
        if let Some((_, conf)) = r.duplicate_of {
            let sure = conf >= 0.9;
            payee = payee.child(w::pill(
                if sure { "duplicate" } else { "possible duplicate" },
                if sure { c.ink_soft } else { c.copper },
                c.well,
            ));
        }
        list = list.child(
            row()
                .key(format!("rv-row-{i}"))
                .w_full()
                .py(5.0)
                .gap(12.0)
                .center_y()
                .border_sides([0.0, 0.0, 1.0, 0.0], c.rule)
                .child(
                    Checkbox::new(r.include)
                        .label(format!("Import {} {}", r.payee, format_minor(r.raw.amount_minor, &cur)))
                        .hide_label()
                        .on_toggle(move |s: &mut App| {
                            if let Some(w) = &mut s.import
                                && let Some(p) = &mut w.plan
                                && let Some(row_) = p.rows.get_mut(i)
                            {
                                row_.include = !row_.include;
                            }
                        })
                        .build(k),
                )
                .child(
                    row()
                        .w(88.0)
                        .child(text(r.raw.date.format("%b %-d, %Y").to_string()).font(ty::SMALL).color(c.ink_faint)),
                )
                .child(payee.grow(1.0))
                .child(row().w(125.0).child(text(cat.0).font(ty::SMALL).color(cat.1).truncate()))
                .child(row().w(96.0).justify_end().child(
                    text(format_minor(r.raw.amount_minor, &cur)).font(ty::MONEY).color(if r.raw.amount_minor > 0 {
                        c.sage
                    } else {
                        c.ink
                    }),
                )),
        );
    }
    w::card(c).key("review").child(summary).child(extra).child(list).child(
        row()
            .w_full()
            .justify_between()
            .center_y()
            .child(
                Button::new("Back")
                    .variant(ButtonVariant::Ghost)
                    .on_press(|s: &mut App| {
                        if let Some(w) = &mut s.import {
                            w.step = ImportStep::Account;
                        }
                    })
                    .build(k)
                    .key("review-back"),
            )
            .child(
                Button::new(format!("Import {n_in} transaction{}", if n_in == 1 { "" } else { "s" }))
                    .variant(ButtonVariant::Contrast)
                    .disabled(n_in == 0)
                    .on_press(commit)
                    .build(k)
                    .key("review-import"),
            ),
    )
}

fn commit(s: &mut App) {
    let Some(wz) = &s.import else { return };
    let Some(plan) = &wz.plan else { return };
    let changes = plan.to_changes(&s.book, &chrono::Local::now().format("%Y-%m-%d %H:%M").to_string());
    let (n, dups, transfers) =
        (plan.included(), plan.duplicates(), plan.transfers.iter().filter(|t| t.include).count());
    let label = format!("Import {}", crate::paths::file_name(&wz.path));
    // Remember a delimited layout for this bank.
    let profile = wz.detection.csv.clone().map(|layout| cw_import::Profile {
        fingerprint: cw_import::fingerprint(&wz.detection),
        name: wz.profile_name.text.trim().to_string(),
        layout,
    });
    let account = plan.account_id;
    if s.exec(Command::Raw { label, changes }) {
        if let Some(p) = profile {
            s.profiles.retain(|(x, _)| x.fingerprint != p.fingerprint);
            s.profiles.push((p.clone(), Some(account)));
            s.worker.send(crate::worker::Job::SaveProfile { profile: p, account: Some(account) });
        }
        // Rules and learned categories; bills may change after an import.
        let bills = cw_core::recurring::refresh(&s.book, s.today);
        if !bills.is_empty() {
            s.exec(Command::Raw { label: "Refresh bills".into(), changes: bills });
        }
        if let Some(w) = &mut s.import {
            w.step = ImportStep::Done;
            w.done = Some((n, dups, transfers));
        }
        if s.settings.notifications && !s.headless {
            crate::boot::notify(
                "import",
                "Import finished",
                &format!("{n} transactions added, {dups} duplicates skipped."),
            );
        }
    }
}

fn done(wz: &ImportWizard, k: &Kit, c: &Colors) -> El {
    let (n, dups, transfers) = wz.done.unwrap_or((0, 0, 0));
    w::card(c)
        .key("import-done")
        .items_center()
        .child(text("✓").font(ty::FIGURE_XL).color(c.sage))
        .child(text(format!("Imported {n} transaction{}", if n == 1 { "" } else { "s" })).font(ty::TITLE).color(c.ink))
        .child(w::body(
            format!(
                "{dups} duplicate{} skipped · {transfers} transfer{} matched",
                if dups == 1 { "" } else { "s" },
                if transfers == 1 { "" } else { "s" }
            ),
            c,
        ))
        .child(
            row()
                .gap(10.0)
                .child(
                    Button::new("Import another file")
                        .variant(ButtonVariant::Neutral)
                        .on_press(|s: &mut App, tx: &mut Tx| {
                            s.import = None;
                            crate::actions::pick_import_file(s, tx);
                        })
                        .build(k)
                        .key("done-another"),
                )
                .child(
                    Button::new("Review transactions")
                        .variant(ButtonVariant::Contrast)
                        .on_press(|s: &mut App| {
                            s.import = None;
                            s.txv.category = Some(None);
                            s.refresh_txn_rows();
                            s.go(Screen::Transactions);
                        })
                        .build(k)
                        .key("done-review"),
                ),
        )
}
