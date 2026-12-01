//! Bills (recurring charges Copperwick found) and savings goals.

use chrono::NaiveDate;
use cw_core::model::*;
use cw_core::reports::{Range, lines};
use cw_core::{Command, format_minor, parse_amount};
use rune::{El, TextEdit, Tx, col, el, row, text};
use rune_kit::{Button, ButtonVariant, ControlSize, Field, Kit, SegmentedControl, Select, Switch, TextInput};

use super::dialogs::{buttons, close, error_line};
use super::widgets as w;
use crate::state::*;
use crate::theme::{Colors, ty};

/// Progress toward a goal: (saved so far, target, note).
pub fn goal_progress(s: &App, g: &Goal) -> (i64, String) {
    let cur = s.currency();
    match g.kind {
        GoalKind::Balance => {
            let bal = g.account_id.map(|a| s.book.balance(a)).unwrap_or(0);
            (
                bal,
                format!(
                    "{} of {} in {}",
                    format_minor(bal, cur),
                    format_minor(g.target, cur),
                    g.account_id.and_then(|a| s.book.account(a)).map(|a| a.name.clone()).unwrap_or_default()
                ),
            )
        }
        GoalKind::SaveByDate | GoalKind::Monthly => {
            // Money set aside: what's been budgeted to the category this year minus what was spent.
            let saved = match g.category_id {
                Some(cat) => {
                    let start = NaiveDate::from_ymd_opt(s.today.format("%Y").to_string().parse().unwrap_or(2026), 1, 1)
                        .expect("date");
                    let budgeted: i64 = s
                        .book
                        .budgets
                        .iter()
                        .filter(|((m, c), _)| *c == cat && m.first_day() >= start && *m <= Month::of(s.today))
                        .map(|(_, a)| *a)
                        .sum();
                    let spent: i64 = -lines(&s.book, Range::new(start, s.today))
                        .filter(|l| l.category_id == Some(cat))
                        .filter_map(|l| l.amount_base)
                        .sum::<i64>();
                    (budgeted - spent).max(0)
                }
                None => 0,
            };
            let note = match (g.kind, g.target_date) {
                (GoalKind::SaveByDate, Some(d)) => {
                    let months = ((d - s.today).num_days() as f64 / 30.44).ceil().max(1.0) as i64;
                    let need = (g.target - saved).max(0);
                    if need == 0 {
                        "Reached. Nicely done.".to_string()
                    } else {
                        format!(
                            "Put aside {} a month to reach it by {}",
                            format_minor(need / months, cur),
                            d.format("%b %-d, %Y")
                        )
                    }
                }
                _ => format!("{} a month", format_minor(g.target, cur)),
            };
            (saved, note)
        }
    }
}

pub fn new_goal(s: &mut App) {
    let mut name = TextEdit::new("");
    name.focused = true;
    s.dialog = Some(Dialog::Goal(GoalForm {
        id: None,
        name,
        kind: GoalKind::SaveByDate,
        target: TextEdit::new(""),
        date: TextEdit::new(Month::of(s.today).add(6).first_day().format("%Y-%m-%d").to_string()),
        category: s.book.category_named("Savings").map(|c| c.id),
        account: None,
        error: None,
    }));
}

fn save_goal(s: &mut App) {
    let Some(Dialog::Goal(f)) = &s.dialog else { return };
    let f = f.clone();
    let cur = s.currency().to_string();
    let Some(target) = parse_amount(&f.target.text, &cur).filter(|t| *t > 0) else {
        if let Some(Dialog::Goal(f)) = &mut s.dialog {
            f.error = Some("Set a target amount, like 3000.".into());
        }
        return;
    };
    let date = NaiveDate::parse_from_str(f.date.text.trim(), "%Y-%m-%d").ok();
    if f.kind == GoalKind::SaveByDate && date.is_none() {
        if let Some(Dialog::Goal(f)) = &mut s.dialog {
            f.error = Some("Pick a date, like 2027-06-01.".into());
        }
        return;
    }
    let g = Goal {
        id: f.id.unwrap_or(0),
        name: f.name.text.trim().to_string(),
        kind: f.kind,
        target,
        target_date: date,
        category_id: f.category,
        account_id: f.account,
        archived: false,
    };
    let ok = if f.id.is_some() { s.exec(Command::UpdateGoal(g)) } else { s.exec(Command::AddGoal(g)) };
    if ok {
        close(s);
    }
}

fn goal_edit(s: &mut App, which: u8) -> &mut TextEdit {
    match &mut s.dialog {
        Some(Dialog::Goal(f)) => match which {
            0 => &mut f.name,
            1 => &mut f.target,
            _ => &mut f.date,
        },
        _ => &mut s.ask.input,
    }
}

pub fn goal_form(s: &App, f: &GoalForm, k: &Kit, c: &Colors, sub: &mut Vec<El>) -> El {
    let kinds = ["Save by a date", "Reach a balance", "Every month"];
    let idx = match f.kind {
        GoalKind::SaveByDate => 0,
        GoalKind::Balance => 1,
        GoalKind::Monthly => 2,
    };
    let mut form = col()
        .w_full()
        .gap(12.0)
        .child(
            Field::new()
                .label("Name")
                .control(
                    TextInput::new(&f.name)
                        .label("Goal name")
                        .placeholder("Summer trip")
                        .width(None)
                        .on_edit(|s: &mut App| goal_edit(s, 0))
                        .build(k)
                        .key("goal-name"),
                )
                .build(k),
        )
        .child(
            SegmentedControl::new(&kinds, Some(idx))
                .label("Kind of goal")
                .on_pick(|s: &mut App, i: usize, _: &mut Tx| {
                    if let Some(Dialog::Goal(f)) = &mut s.dialog {
                        f.kind = match i {
                            1 => GoalKind::Balance,
                            2 => GoalKind::Monthly,
                            _ => GoalKind::SaveByDate,
                        };
                    }
                })
                .build(k),
        )
        .child(
            Field::new()
                .label("Target")
                .control(
                    TextInput::new(&f.target)
                        .label("Target amount")
                        .placeholder("0.00")
                        .width(None)
                        .on_edit(|s: &mut App| goal_edit(s, 1))
                        .build(k)
                        .key("goal-target"),
                )
                .build(k),
        );
    match f.kind {
        GoalKind::Balance => {
            let accounts: Vec<String> = s.book.accounts.iter().filter(|a| !a.closed).map(|a| a.name.clone()).collect();
            let current = f.account.and_then(|id| s.book.account(id)).map(|a| a.name.clone());
            form = form.child(
                Field::new()
                    .label("In account")
                    .control(
                        Select::new("goal-account", &accounts)
                            .current(current.as_deref())
                            .placeholder("Choose an account")
                            .open(s.open_popup.as_deref() == Some("goal-account"))
                            .fill()
                            .label("Account")
                            .on_toggle(|s: &mut App| {
                                s.open_popup = if s.open_popup.as_deref() == Some("goal-account") {
                                    None
                                } else {
                                    Some("goal-account".into())
                                }
                            })
                            .on_close(|s: &mut App| s.open_popup = None)
                            .on_choose(|s: &mut App, v: &str, _: &mut Tx| {
                                let id = s.book.accounts.iter().find(|a| a.name == v).map(|a| a.id);
                                if let Some(Dialog::Goal(f)) = &mut s.dialog {
                                    f.account = id;
                                }
                                s.open_popup = None;
                            })
                            .build(k, sub),
                    )
                    .build(k),
            );
        }
        _ => {
            if f.kind == GoalKind::SaveByDate {
                form = form.child(
                    Field::new()
                        .label("By")
                        .control(
                            TextInput::new(&f.date)
                                .label("Target date")
                                .placeholder("YYYY-MM-DD")
                                .width(None)
                                .on_edit(|s: &mut App| goal_edit(s, 2))
                                .build(k)
                                .key("goal-date"),
                        )
                        .build(k),
                );
            }
            let cats: Vec<String> = s.book.expense_categories().iter().map(|c| c.name.clone()).collect();
            let current = f.category.and_then(|id| s.book.category(id)).map(|c| c.name.clone());
            form = form.child(
                Field::new()
                    .label("Saved in category")
                    .control(
                        Select::new("goal-category", &cats)
                            .current(current.as_deref())
                            .placeholder("Choose a category")
                            .open(s.open_popup.as_deref() == Some("goal-category"))
                            .fill()
                            .label("Category")
                            .on_toggle(|s: &mut App| {
                                s.open_popup = if s.open_popup.as_deref() == Some("goal-category") {
                                    None
                                } else {
                                    Some("goal-category".into())
                                }
                            })
                            .on_close(|s: &mut App| s.open_popup = None)
                            .on_choose(|s: &mut App, v: &str, _: &mut Tx| {
                                let id = s.book.category_named(v).map(|c| c.id);
                                if let Some(Dialog::Goal(f)) = &mut s.dialog {
                                    f.category = id;
                                }
                                s.open_popup = None;
                            })
                            .build(k, sub),
                    )
                    .suffix("Progress is what you budget into this category, minus what you spend from it.")
                    .build(k),
            );
        }
    }
    if let Some(e) = error_line(&f.error, c) {
        form = form.child(e);
    }
    let mut btns = vec![];
    if let Some(id) = f.id {
        btns.push(
            Button::new("Delete")
                .variant(ButtonVariant::Ghost)
                .on_press(move |s: &mut App| s.dialog = Some(Dialog::Confirm(Confirm::DeleteGoal(id))))
                .build(k),
        );
    }
    btns.push(el().grow(1.0));
    btns.push(Button::new("Cancel").variant(ButtonVariant::Ghost).on_press(close).build(k));
    btns.push(Button::new("Save").variant(ButtonVariant::Contrast).on_press(save_goal).build(k).key("goal-save"));
    form.child(buttons(btns))
}

fn edit_goal(s: &mut App, id: Id) {
    let Some(g) = s.book.goals.iter().find(|g| g.id == id).cloned() else { return };
    let digits = cw_core::money::minor_digits(s.currency());
    s.dialog = Some(Dialog::Goal(GoalForm {
        id: Some(id),
        name: TextEdit::new(g.name.clone()),
        kind: g.kind,
        target: TextEdit::new(format!("{:.*}", digits as usize, g.target as f64 / 10f64.powi(digits as i32))),
        date: TextEdit::new(g.target_date.map(|d| d.format("%Y-%m-%d").to_string()).unwrap_or_default()),
        category: g.category_id,
        account: g.account_id,
        error: None,
    }));
}

pub fn view(s: &App, k: &Kit, c: &Colors, _layer: &mut Vec<El>) -> El {
    let cur = s.currency().to_string();
    let upcoming = cw_core::recurring::upcoming(&s.book, s.today, 31);
    let monthly = cw_core::recurring::monthly_cost(&s.book, s.today);
    let mut bills = w::card(c).key("bills-card").child(
        row()
            .w_full()
            .gap(8.0)
            .flex_wrap()
            .justify_between()
            .center_y()
            .child(w::label("Bills · next 31 days", c))
            .child(w::small(format!("About {} a month in recurring charges", format_minor(monthly, &cur)), c)),
    );
    if upcoming.is_empty() {
        bills = bills
            .child(w::body("No recurring bills found yet. Copperwick spots them after a few months of history.", c));
    }
    for (d, r) in upcoming.iter().take(14) {
        let days = (*d - s.today).num_days();
        bills = bills.child(w::ledger_line(
            row()
                .gap(12.0)
                .center_y()
                .min_w(0.0)
                .child(
                    col()
                        .w(50.0)
                        .items_center()
                        .padding(4.0)
                        .radius(8.0)
                        .fill(if days <= 3 { c.copper_soft } else { c.well })
                        .child(text(d.format("%b").to_string().to_uppercase()).font(ty::LABEL).color(c.ink_faint))
                        .child(text(d.format("%-d").to_string()).font(ty::TITLE).color(c.ink)),
                )
                .child(
                    col()
                        .grow(1.0)
                        .min_w(0.0)
                        .gap(2.0)
                        .child(text(r.name.clone()).font(ty::BODY_MEDIUM).color(c.ink).truncate())
                        .child(
                            w::small(format!("{} · {}", r.cadence.label(), s.book.category_name(r.category_id)), c)
                                .truncate(),
                        ),
                ),
            text(format_minor(r.amount.abs(), &r.currency)).font(ty::MONEY_STRONG).color(c.ink),
            c,
        ));
    }
    // All series, with controls.
    let mut series = w::card(c).key("series-card").child(w::label("Recurring charges", c));
    let mut rec = s.book.recurring.clone();
    rec.sort_by(|a, b| {
        (a.status != RecurringStatus::Active).cmp(&(b.status != RecurringStatus::Active)).then(a.name.cmp(&b.name))
    });
    for r in rec {
        let id = r.id;
        let active = r.status == RecurringStatus::Active;
        let status = match r.status {
            RecurringStatus::Active => format!("Next {} · {}", r.next_date.format("%b %-d"), r.cadence.label()),
            RecurringStatus::Ignored => "Ignored".into(),
            RecurringStatus::Ended => "Seems to have ended".into(),
        };
        let r2 = r.clone();
        series = series.child(w::ledger_line(
            col()
                .gap(2.0)
                .min_w(0.0)
                .child(
                    text(r.name.clone())
                        .font(ty::BODY_MEDIUM)
                        .color(if active { c.ink } else { c.ink_faint })
                        .truncate(),
                )
                .child(w::small(status, c).truncate()),
            row()
                .gap(10.0)
                .center_y()
                .child(text(format_minor(r.amount.abs(), &r.currency)).font(ty::MONEY).color(if active {
                    c.ink
                } else {
                    c.ink_faint
                }))
                .child(
                    Switch::new(r.remind && active)
                        .label(format!("Remind me about {}", r.name))
                        .hide_label()
                        .on_toggle(move |s: &mut App| {
                            let mut x = r2.clone();
                            x.remind = !x.remind;
                            s.exec(Command::UpsertRecurring(x));
                        })
                        .build(k),
                )
                .child(
                    Button::new(if active { "Ignore" } else { "Track" })
                        .variant(ButtonVariant::Ghost)
                        .control_size(ControlSize::Small)
                        .on_press(move |s: &mut App| {
                            if let Some(x) = s.book.recurring.iter().find(|x| x.id == id).cloned() {
                                let status = if x.status == RecurringStatus::Active {
                                    RecurringStatus::Ignored
                                } else {
                                    RecurringStatus::Active
                                };
                                s.exec(Command::UpsertRecurring(Recurring { status, ..x }));
                            }
                        })
                        .build(k)
                        .key(format!("rec-toggle-{id}")),
                ),
            c,
        ));
    }

    // Goals.
    let mut goals = w::card(c).key("goals-card").child(
        row().w_full().justify_between().center_y().child(w::label("Goals", c)).child(
            Button::new("New goal")
                .variant(ButtonVariant::Neutral)
                .control_size(ControlSize::Small)
                .on_press(new_goal)
                .build(k)
                .key("new-goal"),
        ),
    );
    let live: Vec<&Goal> = s.book.goals.iter().filter(|g| !g.archived).collect();
    if live.is_empty() {
        goals = goals.child(w::body("Saving for something? Add a goal and watch it fill up.", c));
    }
    for g in live {
        let (saved, note) = goal_progress(s, g);
        let id = g.id;
        let frac = if g.target > 0 { saved as f64 / g.target as f64 } else { 0.0 };
        goals = goals.child(
            col()
                .key(format!("goal-{id}"))
                .w_full()
                .gap(6.0)
                .py(8.0)
                .border_sides([0.0, 0.0, 1.0, 0.0], c.rule)
                .child(
                    row()
                        .w_full()
                        .gap(10.0)
                        .justify_between()
                        .center_y()
                        .child(text(g.name.clone()).font(ty::BODY_MEDIUM).color(c.ink).truncate().grow(1.0).min_w(0.0))
                        .child(
                            row()
                                .gap(10.0)
                                .center_y()
                                .child(
                                    text(format!("{} / {}", format_minor(saved, &cur), format_minor(g.target, &cur)))
                                        .font(ty::MONEY)
                                        .color(c.ink_soft),
                                )
                                .child(
                                    Button::new("Edit")
                                        .variant(ButtonVariant::Ghost)
                                        .control_size(ControlSize::Small)
                                        .on_press(move |s: &mut App| edit_goal(s, id))
                                        .build(k),
                                ),
                        ),
                )
                .child(goal_bar(frac, c, id))
                .child(w::small(note, c).wrap()),
        );
    }
    col()
        .key("bills")
        .w_full()
        .gap(16.0)
        .child(el().w_full().auto_fit_columns(360.0).gap(16.0).items_start().child(bills).child(goals))
        .child(series)
}

fn goal_bar(frac: f64, c: &Colors, id: Id) -> El {
    let f = frac.clamp(0.0, 1.0) as f32;
    el().key(format!("goal-bar-{id}"))
        .w_full()
        .h(10.0)
        .radius(5.0)
        .fill(c.rule)
        .role("progressbar")
        .range_value(f64::from(f) * 100.0, 0.0, 100.0)
        .child(el().key("fill").w_frac(f.max(0.01)).h_full().radius(5.0).fill(if frac >= 1.0 {
            c.sage
        } else {
            c.gold
        }))
}
