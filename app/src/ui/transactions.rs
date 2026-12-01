//! Transactions: search, filter, categorise, edit.

use std::borrow::Cow;

use chrono::NaiveDate;
use cw_core::model::*;
use cw_core::{Command, NewTxn, TxnEdit, format_minor, parse_amount};
use rune::{Align, El, PopupItem, PopupMenu, TextEdit, Tx, col, el, row, text};
use rune_kit::{
    Button, ButtonVariant, Cell, ControlSize, Field, Kit, SegmentedControl, Select, SortDir, Table, TableColumn,
    TextInput,
};

use super::dialogs::{buttons, error_line};
use super::widgets as w;
use crate::state::*;
use crate::theme::{Colors, ty};

fn selected_ids(s: &App) -> Vec<Id> {
    s.txv.table.selected().filter_map(|x| x.parse().ok()).collect()
}

/// The category pop-up: the categoriser's suggestions first, then every category by group.
pub fn category_menu(s: &mut App, ids: Vec<Id>, anchor: String, tx: &mut Tx) {
    if !s.can_edit() {
        return;
    }
    let mut m = PopupMenu::new();
    if let Some(t) = ids.first().and_then(|id| s.book.txn(*id)) {
        let sugg = s.cats.suggestions(s.book.payee_name(t), &t.raw_payee, &t.memo, t.amount, 3);
        let current = t.category_id;
        if !sugg.is_empty() {
            for c in sugg {
                if let Some(cat) = s.book.category(c) {
                    m = m.item(
                        // Suggestions repeat categories listed below: their ids must differ.
                        PopupItem::new(format!("sug-{c}"), format!("✦ {}", cat.name)).checked(current == Some(c)),
                    );
                }
            }
            m = m.separator();
        }
    }
    for g in s.book.groups.iter().filter(|g| !g.hidden) {
        let mut sub = PopupMenu::new();
        for c in s.book.categories.iter().filter(|c| c.group_id == g.id && !c.hidden) {
            sub = sub.item(PopupItem::new(format!("cat-{}", c.id), c.name.clone()));
        }
        m = m.submenu(g.name.clone(), sub);
    }
    m = m.separator().item(PopupItem::new("cat-none", "Uncategorized"));
    tx.popup_menu(m, anchor, move |s: &mut App, picked, _tx: &mut Tx| {
        let Some(p) = picked else { return };
        let cat = if p == "cat-none" {
            None
        } else {
            match p.strip_prefix("cat-").or_else(|| p.strip_prefix("sug-")).and_then(|x| x.parse().ok()) {
                Some(id) => Some(id),
                None => return, // not one of ours: change nothing
            }
        };
        s.set_category(ids.clone(), cat);
    });
}

fn source_mark(t: &Transaction, c: &Colors) -> Option<El> {
    match t.category_source {
        CategorySource::Ai => Some(text("✦").font(ty::SMALL).color(c.copper).help(format!(
            "Categorized on this computer by Copperwick ({:.0}% sure). Change it to teach it.",
            t.category_confidence.unwrap_or(0.0) * 100.0
        ))),
        CategorySource::Rule => Some(text("⚙").font(ty::SMALL).color(c.ink_faint).help("Set by one of your rules")),
        CategorySource::Import => Some(text("⇣").font(ty::SMALL).color(c.ink_faint).help("Your bank's category")),
        _ => None,
    }
}

pub fn view(s: &App, k: &Kit, c: &Colors, layer: &mut Vec<El>) -> El {
    let b = &s.book;
    // Filters.
    let accounts: Vec<String> = std::iter::once("All accounts".to_string())
        .chain(b.accounts.iter().filter(|a| !a.closed && !a.kind.is_manual()).map(|a| a.name.clone()))
        .collect();
    let acct_current =
        s.txv.account.and_then(|id| b.account(id)).map(|a| a.name.clone()).unwrap_or_else(|| "All accounts".into());
    let acct_select = Select::new("txn-account", &accounts)
        .current(Some(&acct_current))
        .open(s.open_popup.as_deref() == Some("txn-account"))
        .label("Account")
        .width(180.0)
        .on_toggle(|s: &mut App| toggle(s, "txn-account"))
        .on_close(|s: &mut App| s.open_popup = None)
        .on_choose(|s: &mut App, v: &str, _: &mut Tx| {
            s.txv.account = s.book.accounts.iter().find(|a| a.name == v).map(|a| a.id);
            s.open_popup = None;
            s.refresh_txn_rows();
        })
        .build(k, layer);
    let show = ["All", "To review", "This month"];
    let show_idx = match (s.txv.category, s.txv.month) {
        (Some(None), _) => 1,
        (_, Some(_)) => 2,
        _ => 0,
    };
    let seg = SegmentedControl::new(&show, Some(show_idx))
        .label("Show")
        .on_pick(|s: &mut App, i: usize, _: &mut Tx| {
            s.txv.category = if i == 1 { Some(None) } else { None };
            s.txv.month = if i == 2 { Some(Month::of(s.today)) } else { None };
            s.refresh_txn_rows();
        })
        .build(k);
    let search = TextInput::new(&s.txv.search)
        .label("Search transactions")
        .placeholder("Search payee, category, amount…")
        .width(Some(260.0))
        .on_edit(|s: &mut App| &mut s.txv.search)
        .on_change(|s: &mut App, _: &mut Tx| s.refresh_txn_rows())
        .build(k)
        .key("txn-search");
    let add = Button::new("Add")
        .variant(ButtonVariant::Neutral)
        .control_size(ControlSize::Small)
        .on_press(new_transaction)
        .build(k)
        .key("txn-add");
    let filters = row()
        .key("txn-filters")
        .w_full()
        .gap(10.0)
        .center_y()
        .child(search)
        .child(acct_select)
        .child(seg)
        .child(el().grow(1.0))
        .child(add);

    // Bulk actions.
    let sel = selected_ids(s);
    let bulk = if sel.len() > 1 {
        let ids = sel.clone();
        let ids2 = sel.clone();
        let mut r = row()
            .key("bulk-bar")
            .w_full()
            .px(14.0)
            .py(8.0)
            .gap(10.0)
            .center_y()
            .radius(10.0)
            .fill(c.copper_soft)
            .child(text(format!("{} selected", sel.len())).font(ty::BODY_MEDIUM).color(c.ink))
            .child(el().grow(1.0))
            .child(
                Button::new("Categorize…")
                    .variant(ButtonVariant::Neutral)
                    .control_size(ControlSize::Small)
                    .on_press_tx(move |s: &mut App, tx: &mut Tx| {
                        category_menu(s, ids.clone(), "bulk-categorize".into(), tx)
                    })
                    .build(k)
                    .key("bulk-categorize"),
            );
        if sel.len() == 2 {
            let (a, bb) = (sel[0], sel[1]);
            r = r.child(
                Button::new("Mark as transfer")
                    .variant(ButtonVariant::Neutral)
                    .control_size(ControlSize::Small)
                    .on_press(move |s: &mut App| {
                        if s.exec(Command::LinkTransfer { a, b: bb }) {
                            s.toast("Marked as a transfer between accounts.", ToastKind::Success);
                        }
                    })
                    .build(k)
                    .key("bulk-transfer"),
            );
        }
        Some(
            r.child(
                Button::new("Delete")
                    .variant(ButtonVariant::Danger)
                    .control_size(ControlSize::Small)
                    .on_press(move |s: &mut App| {
                        if s.can_edit() {
                            s.dialog = Some(Dialog::Confirm(Confirm::DeleteTxns(ids2.clone())));
                        }
                    })
                    .build(k)
                    .key("bulk-delete"),
            ),
        )
    } else {
        None
    };

    let n = s.txv.rows.len();
    let total: i64 =
        s.txv.rows.iter().filter_map(|id| b.txn(*id)).filter(|t| !t.is_transfer()).filter_map(|t| t.amount_base).sum();
    let cur = s.currency().to_string();
    let kc = k.clone();
    let cc = *c;
    let table = Table::new(
        |s: &App| &s.txv.table,
        |s: &mut App| &mut s.txv.table,
        |s: &App| s.txv.rows.len(),
        |s: &App, i| Cow::Owned(s.txv.rows[i].to_string()),
    )
    .name("Transactions")
    .column(TableColumn::new("date", "Date").width(104.0).min(88.0).sortable())
    .column(TableColumn::new("payee", "Payee").flex(2.0).min(160.0).sortable())
    .column(TableColumn::new("category", "Category").flex(1.3).min(150.0).sortable())
    .column(TableColumn::new("account", "Account").flex(1.0).min(110.0).sortable())
    .column(TableColumn::new("amount", "Amount").width(120.0).min(96.0).align(Align::End).sortable())
    .cell(move |s: &App, i, column| {
        let Some(t) = s.txv.rows.get(i).and_then(|id| s.book.txn(*id)) else { return Cell::text("") };
        let b = &s.book;
        match column {
            "date" => {
                use chrono::Datelike;
                let f = if t.date.year() == s.today.year() { "%b %-d" } else { "%b %-d, %Y" };
                Cell::text(t.date.format(f).to_string()).muted()
            }
            "payee" => {
                let name = b.payee_name(t);
                let mut e = text(name.to_string()).font(ty::BODY).color(cc.ink).truncate();
                if !t.raw_payee.is_empty() && !t.raw_payee.eq_ignore_ascii_case(name) {
                    e = e.help(format!("Bank description: {}", t.raw_payee));
                }
                Cell::el(e)
            }
            "category" => {
                let id = t.id;
                let (label, ink) = if t.is_transfer() {
                    ("Transfer".to_string(), cc.blue)
                } else if t.is_split() {
                    (format!("Split · {}", t.splits.len()), cc.ink_soft)
                } else if t.category_id.is_none() {
                    ("Uncategorized".to_string(), cc.copper)
                } else {
                    (b.category_name(t.category_id).to_string(), cc.ink)
                };
                let mut chip = row()
                    .key(format!("cat-chip-{id}"))
                    .gap(5.0)
                    .center_y()
                    .px(8.0)
                    .py(3.0)
                    .radius(7.0)
                    .hover_fill(cc.well)
                    .role("button")
                    .label(format!("Category: {label}. Change"))
                    .focusable(true)
                    .child(text(label).font(ty::BODY).color(ink).truncate());
                if let Some(m) = source_mark(t, &cc) {
                    chip = chip.child(m);
                }
                if !t.is_transfer() && !t.is_split() {
                    chip = chip.on_press_tx(move |s: &mut App, tx: &mut Tx| {
                        category_menu(s, vec![id], format!("cat-chip-{id}"), tx)
                    });
                }
                Cell::el(chip)
            }
            "account" => Cell::text(b.account(t.account_id).map(|a| a.name.clone()).unwrap_or_default()).muted(),
            _ => {
                let cur = b.account_currency(t.account_id);
                Cell::el(text(format_minor(t.amount, cur)).font(ty::MONEY).color(if t.amount > 0 {
                    cc.sage
                } else {
                    cc.ink
                }))
            }
        }
    })
    .on_sort(|s: &mut App, col: &str, dir: SortDir, _: &mut Tx| {
        s.txv.sort = (col.to_string(), dir);
        s.refresh_txn_rows();
    })
    .on_open(|s: &mut App, id: &str, _: &mut Tx| {
        if let Ok(id) = id.parse() {
            open_editor(s, id);
        }
    })
    .build(s, &kc)
    .grow(1.0)
    .min_h(0.0);

    let frame = col()
        .key("txn-frame")
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .radius(12.0)
        .fill(c.card)
        .border(1.0, c.rule)
        .clip_rounded(12.0)
        .child(if n == 0 {
            col().w_full().grow(1.0).center().child(w::empty(
                if s.book.txns.is_empty() { "No transactions yet" } else { "Nothing matches" },
                if s.book.txns.is_empty() {
                    "Import a file from your bank to fill your ledger, or add a transaction by hand."
                } else {
                    "Try a different search or filter."
                },
                if s.book.txns.is_empty() {
                    Some(
                        Button::new("Import a file")
                            .variant(ButtonVariant::Contrast)
                            .on_press_tx(|s: &mut App, tx: &mut Tx| crate::actions::pick_import_file(s, tx))
                            .build(k)
                            .key("empty-import"),
                    )
                } else {
                    None
                },
                c,
            ))
        } else {
            table
        });
    let status = row()
        .key("txn-status")
        .w_full()
        .justify_between()
        .child(w::small(format!("{n} transaction{}", if n == 1 { "" } else { "s" }), c))
        .child(text(format!("Net {}", format_minor(total, &cur))).font(ty::MONEY_SMALL).color(c.ink_faint));
    let mut page = col().key("transactions").w_full().h_full().min_h(0.0).gap(12.0).child(filters);
    if let Some(bb) = bulk {
        page = page.child(bb);
    }
    page.child(frame).child(status)
}

fn toggle(s: &mut App, key: &str) {
    s.open_popup = if s.open_popup.as_deref() == Some(key) { None } else { Some(key.to_string()) };
}

pub fn new_transaction(s: &mut App) {
    if !s.can_edit() {
        return;
    }
    let account_id =
        s.txv.account.or_else(|| s.book.accounts.iter().find(|a| !a.closed && !a.kind.is_manual()).map(|a| a.id));
    let Some(account_id) = account_id else {
        s.toast("Add an account first (Accounts & net worth).", ToastKind::Warning);
        return;
    };
    let mut payee = TextEdit::new("");
    payee.focused = true;
    s.dialog = Some(Dialog::EditTxn(EditTxn {
        id: None,
        account_id,
        date: TextEdit::new(s.today.format("%Y-%m-%d").to_string()),
        payee,
        amount: TextEdit::new(""),
        memo: TextEdit::new(""),
        category: None,
        outflow: true,
        error: None,
    }));
}

pub fn open_editor(s: &mut App, id: Id) {
    let Some(t) = s.book.txn(id) else { return };
    let cur = s.book.account_currency(t.account_id).to_string();
    let amt = format_minor(t.amount.abs(), &cur);
    let digits_only: String = amt.chars().filter(|ch| ch.is_ascii_digit() || *ch == '.' || *ch == ',').collect();
    s.dialog = Some(Dialog::EditTxn(EditTxn {
        id: Some(id),
        account_id: t.account_id,
        date: TextEdit::new(t.date.format("%Y-%m-%d").to_string()),
        payee: TextEdit::new(s.book.payee_name(t).to_string()),
        amount: TextEdit::new(digits_only),
        memo: TextEdit::new(t.memo.clone()),
        category: t.category_id,
        outflow: t.amount < 0,
        error: None,
    }));
}

fn save_editor(s: &mut App) {
    let Some(Dialog::EditTxn(f)) = &s.dialog else { return };
    let f = f.clone();
    let cur = s.book.account_currency(f.account_id).to_string();
    let date = NaiveDate::parse_from_str(f.date.text.trim(), "%Y-%m-%d");
    let amount = parse_amount(&f.amount.text, &cur);
    let err = |s: &mut App, m: &str| {
        if let Some(Dialog::EditTxn(f)) = &mut s.dialog {
            f.error = Some(m.to_string());
        }
    };
    let Ok(date) = date else { return err(s, "Dates look like 2026-11-28.") };
    let Some(amount) = amount.filter(|a| *a != 0) else { return err(s, "Enter an amount, like 12.50.") };
    let amount = if f.outflow { -amount.abs() } else { amount.abs() };
    let ok = match f.id {
        Some(id) => s.exec(Command::UpdateTxn(TxnEdit {
            id,
            account_id: f.account_id,
            date,
            amount,
            payee: f.payee.text.clone(),
            memo: f.memo.text.clone(),
            category_id: f.category,
        })),
        None => s.exec(Command::AddTxn(NewTxn {
            account_id: f.account_id,
            date,
            amount,
            payee: f.payee.text.clone(),
            memo: f.memo.text.clone(),
            category_id: f.category,
        })),
    };
    if ok {
        s.dialog = None;
        s.open_popup = None;
    }
}

fn edit<'a>(s: &'a mut App, which: u8) -> &'a mut TextEdit {
    match &mut s.dialog {
        Some(Dialog::EditTxn(f)) => match which {
            0 => &mut f.date,
            1 => &mut f.payee,
            2 => &mut f.amount,
            _ => &mut f.memo,
        },
        _ => &mut s.ask.input,
    }
}

pub fn editor(s: &App, f: &EditTxn, k: &Kit, c: &Colors, layer: &mut Vec<El>) -> El {
    let b = &s.book;
    let accounts: Vec<String> =
        b.accounts.iter().filter(|a| !a.closed && !a.kind.is_manual()).map(|a| a.name.clone()).collect();
    let current_acct = b.account(f.account_id).map(|a| a.name.clone()).unwrap_or_default();
    let cats: Vec<String> = std::iter::once("Uncategorized".to_string())
        .chain(b.categories_ordered().iter().filter(|c| !c.hidden).map(|c| c.name.clone()))
        .collect();
    let current_cat =
        f.category.and_then(|id| b.category(id)).map(|c| c.name.clone()).unwrap_or_else(|| "Uncategorized".into());
    let field = |label: &str, input: El| Field::new().label(label).control(input).build(k);
    let mut form = col()
        .key("txn-editor")
        .w_full()
        .gap(12.0)
        .child(
            row()
                .w_full()
                .gap(12.0)
                .child(
                    field(
                        "Date",
                        TextInput::new(&f.date)
                            .label("Date")
                            .placeholder("YYYY-MM-DD")
                            .width(None)
                            .on_edit(|s: &mut App| edit(s, 0))
                            .build(k)
                            .key("ed-date"),
                    )
                    .grow(1.0),
                )
                .child(
                    field(
                        "Account",
                        Select::new("ed-account", &accounts)
                            .current(Some(&current_acct))
                            .open(s.open_popup.as_deref() == Some("ed-account"))
                            .fill()
                            .label("Account")
                            .on_toggle(|s: &mut App| toggle(s, "ed-account"))
                            .on_close(|s: &mut App| s.open_popup = None)
                            .on_choose(|s: &mut App, v: &str, _: &mut Tx| {
                                let id = s.book.accounts.iter().find(|a| a.name == v).map(|a| a.id);
                                if let (Some(id), Some(Dialog::EditTxn(f))) = (id, &mut s.dialog) {
                                    f.account_id = id;
                                }
                                s.open_popup = None;
                            })
                            .build(k, layer),
                    )
                    .grow(1.0),
                ),
        )
        .child(field(
            "Payee",
            TextInput::new(&f.payee)
                .label("Payee")
                .placeholder("Who was paid")
                .width(None)
                .on_edit(|s: &mut App| edit(s, 1))
                .build(k)
                .key("ed-payee"),
        ))
        .child(
            row()
                .w_full()
                .gap(12.0)
                .items_end()
                .child(
                    field(
                        "Amount",
                        TextInput::new(&f.amount)
                            .label("Amount")
                            .placeholder("0.00")
                            .width(None)
                            .on_edit(|s: &mut App| edit(s, 2))
                            .on_submit(|s: &mut App, _: &mut Tx| save_editor(s))
                            .build(k)
                            .key("ed-amount"),
                    )
                    .grow(1.0),
                )
                .child(
                    SegmentedControl::new(&["Money out", "Money in"], Some(if f.outflow { 0 } else { 1 }))
                        .label("Direction")
                        .on_pick(|s: &mut App, i: usize, _: &mut Tx| {
                            if let Some(Dialog::EditTxn(f)) = &mut s.dialog {
                                f.outflow = i == 0;
                            }
                        })
                        .build(k),
                ),
        )
        .child(field(
            "Category",
            Select::new("ed-category", &cats)
                .current(Some(&current_cat))
                .open(s.open_popup.as_deref() == Some("ed-category"))
                .fill()
                .label("Category")
                .on_toggle(|s: &mut App| toggle(s, "ed-category"))
                .on_close(|s: &mut App| s.open_popup = None)
                .on_choose(|s: &mut App, v: &str, _: &mut Tx| {
                    let id = s.book.category_named(v).map(|c| c.id);
                    if let Some(Dialog::EditTxn(f)) = &mut s.dialog {
                        f.category = id;
                    }
                    s.open_popup = None;
                })
                .build(k, layer),
        ))
        .child(field(
            "Memo",
            TextInput::new(&f.memo)
                .label("Memo")
                .placeholder("Optional")
                .width(None)
                .on_edit(|s: &mut App| edit(s, 3))
                .build(k)
                .key("ed-memo"),
        ));
    if let Some(id) = f.id
        && let Some(t) = b.txn(id)
        && !t.raw_payee.is_empty()
    {
        form = form.child(w::small(format!("Bank description: {}", t.raw_payee), c));
    }
    if let Some(e) = error_line(&f.error, c) {
        form = form.child(e);
    }
    let mut btns = vec![];
    if let Some(id) = f.id {
        btns.push(
            Button::new("Delete")
                .variant(ButtonVariant::Ghost)
                .on_press(move |s: &mut App| s.dialog = Some(Dialog::Confirm(Confirm::DeleteTxns(vec![id]))))
                .build(k)
                .key("ed-delete"),
        );
        if s.book.txn(id).is_some_and(|t| t.is_transfer()) {
            btns.push(
                Button::new("Unlink transfer")
                    .variant(ButtonVariant::Ghost)
                    .on_press(move |s: &mut App| {
                        if s.exec(Command::UnlinkTransfer { id }) {
                            s.dialog = None;
                        }
                    })
                    .build(k)
                    .key("ed-unlink"),
            );
        }
    }
    btns.push(el().grow(1.0));
    btns.push(
        Button::new("Cancel").variant(ButtonVariant::Ghost).on_press(super::dialogs::close).build(k).key("ed-cancel"),
    );
    btns.push(Button::new("Save").variant(ButtonVariant::Contrast).on_press(save_editor).build(k).key("ed-save"));
    form.child(buttons(btns))
}
