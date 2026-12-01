//! Accounts and net worth.

use chrono::NaiveDate;
use cw_core::model::*;
use cw_core::money::CURRENCIES;
use cw_core::{Command, NewAccount, format_compact, format_minor, parse_amount};
use rune::{El, TextEdit, Tx, col, el, row, text};
use rune_kit::{Button, ButtonVariant, ControlSize, Field, Kit, Select, Switch, TextInput};

use super::dialogs::{buttons, close, error_line};
use super::{charts, widgets as w};
use crate::state::*;
use crate::theme::{Colors, ty};

pub fn new_account(s: &mut App) {
    let mut name = TextEdit::new("");
    name.focused = true;
    s.dialog = Some(Dialog::Account(AccountForm {
        id: None,
        name,
        kind: AccountKind::Checking,
        currency: s.currency().to_string(),
        institution: TextEdit::new(""),
        opening: TextEdit::new(""),
        on_budget: true,
        error: None,
    }));
}

fn edit_account(s: &mut App, id: Id) {
    let Some(a) = s.book.account(id).cloned() else { return };
    let digits = cw_core::money::minor_digits(&a.currency);
    s.dialog = Some(Dialog::Account(AccountForm {
        id: Some(id),
        name: TextEdit::new(a.name.clone()),
        kind: a.kind,
        currency: a.currency.clone(),
        institution: TextEdit::new(a.institution.clone().unwrap_or_default()),
        opening: TextEdit::new(if a.opening_balance == 0 {
            String::new()
        } else {
            format!("{:.*}", digits as usize, a.opening_balance as f64 / 10f64.powi(digits as i32))
        }),
        on_budget: a.on_budget,
        error: None,
    }));
}

fn save_account(s: &mut App) {
    let Some(Dialog::Account(f)) = &s.dialog else { return };
    let f = f.clone();
    let opening = if f.opening.text.trim().is_empty() { Some(0) } else { parse_amount(&f.opening.text, &f.currency) };
    let Some(opening) = opening else {
        if let Some(Dialog::Account(f)) = &mut s.dialog {
            f.error = Some("The opening balance should be an amount, like 1200.00 (negative for money owed).".into());
        }
        return;
    };
    let inst = Some(f.institution.text.trim().to_string()).filter(|x| !x.is_empty());
    let ok = match f.id {
        Some(id) => {
            let Some(a) = s.book.account(id).cloned() else { return };
            s.exec(Command::UpdateAccount(Account {
                name: f.name.text.trim().to_string(),
                kind: f.kind,
                currency: f.currency.clone(),
                institution: inst,
                opening_balance: opening,
                on_budget: f.on_budget,
                ..a
            }))
        }
        None => s.exec(Command::AddAccount(NewAccount {
            name: f.name.text.trim().to_string(),
            kind: f.kind,
            currency: f.currency.clone(),
            institution: inst,
            number_masked: None,
            opening_balance: opening,
            opening_date: None,
            on_budget: f.on_budget,
        })),
    };
    if ok {
        close(s);
    }
}

fn form_edit(s: &mut App, which: u8) -> &mut TextEdit {
    match &mut s.dialog {
        Some(Dialog::Account(f)) => match which {
            0 => &mut f.name,
            1 => &mut f.institution,
            _ => &mut f.opening,
        },
        Some(Dialog::Value(f)) => match which {
            3 => &mut f.date,
            _ => &mut f.value,
        },
        _ => &mut s.ask.input,
    }
}

pub fn account_form(s: &App, f: &AccountForm, k: &Kit, c: &Colors, sub: &mut Vec<El>) -> El {
    let kinds: Vec<&str> = AccountKind::ALL.iter().map(|k| k.label()).collect();
    let currencies: Vec<String> = CURRENCIES.iter().map(|c| c.code.to_string()).collect();
    let toggle = |key: &'static str| {
        move |s: &mut App| s.open_popup = if s.open_popup.as_deref() == Some(key) { None } else { Some(key.into()) }
    };
    let mut form = col()
        .w_full()
        .gap(12.0)
        .child(Field::new().label("Name").control(TextInput::new(&f.name).label("Account name").placeholder("Everyday checking").width(None).on_edit(|s: &mut App| form_edit(s, 0)).build(k).key("acct-name")).build(k))
        .child(
            row()
                .w_full()
                .gap(12.0)
                .child(
                    Field::new()
                        .label("Type")
                        .control(
                            Select::new("acct-kind", &kinds)
                                .current(Some(f.kind.label()))
                                .open(s.open_popup.as_deref() == Some("acct-kind"))
                                .fill()
                                .label("Account type")
                                .on_toggle(toggle("acct-kind"))
                                .on_close(|s: &mut App| s.open_popup = None)
                                .on_choose(|s: &mut App, v: &str, _: &mut Tx| {
                                    if let Some(Dialog::Account(f)) = &mut s.dialog
                                        && let Some(kind) = AccountKind::ALL.iter().find(|k| k.label() == v)
                                    {
                                        f.kind = *kind;
                                        f.on_budget = matches!(kind, AccountKind::Checking | AccountKind::Credit | AccountKind::Cash);
                                    }
                                    s.open_popup = None;
                                })
                                .build(k, sub),
                        )
                        .build(k)
                        .grow(1.0),
                )
                .child(
                    Field::new()
                        .label("Currency")
                        .control(
                            Select::new("acct-currency", &currencies)
                                .current(Some(&f.currency))
                                .open(s.open_popup.as_deref() == Some("acct-currency"))
                                .fill()
                                .label("Currency")
                                .on_toggle(toggle("acct-currency"))
                                .on_close(|s: &mut App| s.open_popup = None)
                                .on_choose(|s: &mut App, v: &str, _: &mut Tx| {
                                    if let Some(Dialog::Account(f)) = &mut s.dialog {
                                        f.currency = v.to_string();
                                    }
                                    s.open_popup = None;
                                })
                                .build(k, sub),
                        )
                        .build(k)
                        .w(130.0),
                ),
        )
        .child(Field::new().label("Bank (optional)").control(TextInput::new(&f.institution).label("Bank").width(None).on_edit(|s: &mut App| form_edit(s, 1)).build(k).key("acct-bank")).build(k))
        .child(
            Field::new()
                .label(if f.kind.is_manual() { "Current value" } else { "Opening balance" })
                .control(TextInput::new(&f.opening).label("Opening balance").placeholder("0.00").width(None).on_edit(|s: &mut App| form_edit(s, 2)).build(k).key("acct-opening"))
                .suffix(if f.kind.is_manual() { "Update it any time from the account's row." } else { "The balance before the first transaction you'll import. Leave 0 if you'll import its whole history." })
                .build(k),
        )
        .child(Switch::new(f.on_budget).label("Count in the budget").on_toggle(|s: &mut App| {
            if let Some(Dialog::Account(f)) = &mut s.dialog {
                f.on_budget = !f.on_budget;
            }
        }).build(k).key("acct-on-budget"));
    if let Some(e) = error_line(&f.error, c) {
        form = form.child(e);
    }
    let mut btns = vec![];
    if let Some(id) = f.id {
        btns.push(
            Button::new("Remove")
                .variant(ButtonVariant::Ghost)
                .on_press(move |s: &mut App| s.dialog = Some(Dialog::Confirm(Confirm::RemoveAccount(id))))
                .build(k)
                .key("acct-remove"),
        );
    }
    btns.push(el().grow(1.0));
    btns.push(Button::new("Cancel").variant(ButtonVariant::Ghost).on_press(close).build(k));
    btns.push(Button::new("Save").variant(ButtonVariant::Contrast).on_press(save_account).build(k).key("acct-save"));
    form.child(buttons(btns))
}

fn save_value(s: &mut App) {
    let Some(Dialog::Value(f)) = &s.dialog else { return };
    let f = f.clone();
    let cur = s.book.account_currency(f.account).to_string();
    let date = NaiveDate::parse_from_str(f.date.text.trim(), "%Y-%m-%d");
    let value = parse_amount(&f.value.text, &cur);
    match (date, value) {
        (Ok(date), Some(value)) => {
            if s.exec(Command::AddValuation { account_id: f.account, date, value: value.abs() }) {
                close(s);
            }
        }
        _ => {
            if let Some(Dialog::Value(f)) = &mut s.dialog {
                f.error = Some("Use a date like 2026-11-28 and an amount like 420000.".into());
            }
        }
    }
}

pub fn value_form(_s: &App, f: &ValueForm, k: &Kit, c: &Colors) -> El {
    let mut form = col()
        .w_full()
        .gap(12.0)
        .child(
            Field::new()
                .label("As of")
                .control(
                    TextInput::new(&f.date)
                        .label("Date")
                        .placeholder("YYYY-MM-DD")
                        .width(None)
                        .on_edit(|s: &mut App| form_edit(s, 3))
                        .build(k)
                        .key("val-date"),
                )
                .build(k),
        )
        .child(
            Field::new()
                .label("Value")
                .control(
                    TextInput::new(&f.value)
                        .label("Value")
                        .placeholder("0.00")
                        .width(None)
                        .on_edit(|s: &mut App| form_edit(s, 4))
                        .on_submit(|s: &mut App, _: &mut Tx| save_value(s))
                        .build(k)
                        .key("val-value"),
                )
                .build(k),
        );
    if let Some(e) = error_line(&f.error, c) {
        form = form.child(e);
    }
    form.child(buttons(vec![
        Button::new("Cancel").variant(ButtonVariant::Ghost).on_press(close).build(k),
        Button::new("Save").variant(ButtonVariant::Contrast).on_press(save_value).build(k).key("val-save"),
    ]))
}

pub fn view(s: &App, k: &Kit, c: &Colors, _layer: &mut Vec<El>) -> El {
    let cur = s.currency().to_string();
    let series = &s.d.networth;
    let last = series.last();
    let first = series.first();
    let change = match (first, last) {
        (Some(a), Some(b)) => b.net - a.net,
        _ => 0,
    };
    let values: Vec<i64> = series.iter().map(|p| p.net).collect();
    let months: Vec<String> = series.iter().map(|p| p.month.short().to_string()).collect();
    let mut axis = row().w_full().justify_between();
    for (i, m) in months.iter().enumerate() {
        if i % 2 == 0 || i == months.len() - 1 {
            axis = axis.child(w::small(m.clone(), c));
        }
    }
    let (nw_lo, nw_hi) = values.iter().fold((i64::MAX, i64::MIN), |(a, b), &v| (a.min(v), b.max(v)));
    let hero = w::card(c)
        .key("networth-card")
        .child(
            row()
                .w_full()
                .gap(16.0)
                .flex_wrap()
                .justify_between()
                .items_end()
                .child(
                    col()
                        .gap(4.0)
                        .child(w::label("Net worth", c))
                        .child(
                            text(format_minor(last.map(|p| p.net).unwrap_or(0), &cur))
                                .key("networth-value")
                                .font(ty::FIGURE_XL)
                                .color(c.ink),
                        )
                        .child(
                            text(format!(
                                "{} {} over 12 months",
                                if change >= 0 { "▲" } else { "▼" },
                                format_minor(change.abs(), &cur)
                            ))
                            .font(ty::MONEY_SMALL)
                            .color(if change >= 0 { c.sage } else { c.rose }),
                        ),
                )
                .child(
                    row()
                        .gap(22.0)
                        .center_y()
                        .child(
                            col().gap(2.0).child(w::label("Assets", c)).child(
                                text(format_compact(last.map(|p| p.assets).unwrap_or(0), &cur))
                                    .font(ty::FIGURE_L)
                                    .color(c.ink),
                            ),
                        )
                        .child(
                            col().gap(2.0).child(w::label("Owed", c)).child(
                                text(format_compact(last.map(|p| p.liabilities).unwrap_or(0), &cur))
                                    .font(ty::FIGURE_L)
                                    .color(c.ink),
                            ),
                        )
                        .child(
                            Button::new("Add account")
                                .variant(ButtonVariant::Neutral)
                                .control_size(ControlSize::Small)
                                .on_press(new_account)
                                .build(k)
                                .key("add-account"),
                        ),
                ),
        )
        .child(row().w_full().justify_between().child(w::small("12-month trajectory", c)).child(if values.len() >= 2 {
            w::small(format!("{} – {}", format_compact(nw_lo, &cur), format_compact(nw_hi, &cur)), c)
        } else {
            el()
        }))
        .child(charts::area("networth-chart", &values, c, 150.0))
        .child(axis);

    let mut groups: Vec<(&str, Vec<&cw_core::networth::AccountBalance>)> =
        vec![("Cash & cards", vec![]), ("Savings & investments", vec![]), ("Property & loans", vec![])];
    for b in &s.d.balances {
        let g = match b.kind {
            AccountKind::Checking | AccountKind::Credit | AccountKind::Cash | AccountKind::Other => 0,
            AccountKind::Savings | AccountKind::Investment => 1,
            _ => 2,
        };
        groups[g].1.push(b);
    }
    let mut list = col().key("account-list").w_full().gap(16.0);
    for (name, items) in groups.into_iter().filter(|(_, v)| !v.is_empty()) {
        let mut card = w::card(c).child(w::label(name, c));
        for b in items {
            let id = b.account_id;
            let acct = s.book.account(id);
            let manual = b.kind.is_manual();
            let mut right = row().gap(12.0).center_y();
            if b.currency != cur
                && let Some(bb) = b.balance_base
            {
                right = right.child(w::small(format!("≈ {}", format_minor(bb, &cur)), c));
            }
            right = right.child(
                text(format_minor(b.balance, &b.currency)).font(ty::MONEY_STRONG).color(if b.balance < 0 {
                    c.rose
                } else {
                    c.ink
                }),
            );
            if manual {
                let today = s.today;
                right = right.child(
                    Button::new("Update value")
                        .variant(ButtonVariant::Ghost)
                        .control_size(ControlSize::Small)
                        .on_press(move |s: &mut App| {
                            s.dialog = Some(Dialog::Value(ValueForm {
                                account: id,
                                date: TextEdit::new(today.format("%Y-%m-%d").to_string()),
                                value: TextEdit::new(""),
                                error: None,
                            }));
                        })
                        .build(k)
                        .key(format!("value-{id}")),
                );
            }
            right = right.child(
                Button::new("Edit")
                    .variant(ButtonVariant::Ghost)
                    .control_size(ControlSize::Small)
                    .on_press(move |s: &mut App| edit_account(s, id))
                    .build(k)
                    .key(format!("edit-acct-{id}")),
            );
            let detail = acct
                .map(|a| {
                    [
                        Some(a.kind.label().to_string()),
                        a.institution.clone(),
                        a.number_masked.clone(),
                        if a.on_budget { None } else { Some("tracking only".into()) },
                    ]
                    .into_iter()
                    .flatten()
                    .collect::<Vec<_>>()
                    .join(" · ")
                })
                .unwrap_or_default();
            card = card.child(w::ledger_line(
                col()
                    .gap(2.0)
                    .min_w(0.0)
                    .radius(6.0)
                    .focus_ring(2.0, 2.0, c.copper)
                    .role("button")
                    .focusable(true)
                    .label(format!("{}: show transactions", b.name))
                    .on_press(move |s: &mut App| {
                        s.txv.account = Some(id);
                        s.txv.category = None;
                        s.refresh_txn_rows();
                        s.go(Screen::Transactions);
                    })
                    .child(text(b.name.clone()).font(ty::BODY_MEDIUM).color(c.ink).truncate())
                    .child(w::small(detail, c).truncate()),
                right,
                c,
            ));
        }
        list = list.child(card);
    }
    if s.d.balances.is_empty() {
        list = list.child(w::empty(
            "No accounts yet",
            "Add your checking, savings and cards, or import a file and Copperwick creates the account for you.",
            None,
            c,
        ));
    }
    col()
        .key("accounts")
        .w_full()
        .gap(16.0)
        .child(hero)
        .child(list)
        .child(w::small("Balances come from your opening balance plus every transaction. Homes, cars and loans you track by value: update them now and then.", c).wrap())
}
