//! Budget: monthly limits, or zero-based envelopes.

use cw_core::budget::BudgetRow;
use cw_core::model::*;
use cw_core::{Command, format_minor, parse_amount};
use rune::{Align, El, TextEdit, Tx, col, el, row, text};
use rune_kit::{Button, ButtonVariant, ControlSize, Kit, SegmentedControl, TextInput};

use super::widgets as w;
use crate::state::*;
use crate::theme::{Colors, ty};

fn start_edit(s: &mut App, cat: Id) {
    let cur = s.currency().to_string();
    let v = s.book.budgets.get(&(s.month, cat)).copied().unwrap_or(0);
    let digits = cw_core::money::minor_digits(&cur);
    let shown =
        if v == 0 { String::new() } else { format!("{:.*}", digits as usize, v as f64 / 10f64.powi(digits as i32)) };
    let mut e = TextEdit::new(shown);
    e.focused = true;
    e.anchor = 0;
    s.budget_edit = Some((cat, e));
}

fn commit_edit(s: &mut App) {
    let Some((cat, e)) = s.budget_edit.take() else { return };
    let cur = s.currency().to_string();
    let text_ = e.text.trim().to_string();
    let amount = if text_.is_empty() { Some(0) } else { parse_amount(&text_, &cur).map(i64::abs) };
    match amount {
        Some(a) => {
            s.exec(Command::SetBudget { month: s.month, category_id: cat, amount: Some(a) });
        }
        None => s.toast("Budgets are amounts like 250 or 250.00.", ToastKind::Warning),
    }
}

fn amount_cell(s: &App, r: &BudgetRow, k: &Kit, c: &Colors) -> El {
    let cur = s.currency();
    if let Some((cat, e)) = &s.budget_edit
        && *cat == r.category_id
    {
        return TextInput::new(e)
            .label(format!("Budget for {}", r.name))
            .width(Some(110.0))
            .on_edit(|s: &mut App| match &mut s.budget_edit {
                Some((_, e)) => e,
                None => &mut s.ask.input,
            })
            .on_submit(|s: &mut App, _: &mut Tx| commit_edit(s))
            .on_blur(|s: &mut App, _: &mut Tx| commit_edit(s))
            .build(k)
            .key(format!("bud-input-{}", r.category_id));
    }
    let id = r.category_id;
    row()
        .key(format!("bud-amt-{id}"))
        .w(104.0)
        .justify_end()
        .px(8.0)
        .py(4.0)
        .radius(6.0)
        .hover_fill(c.well)
        .focus_ring(2.0, 1.0, c.copper)
        .role("button")
        .focusable(true)
        .label(format!("Budget for {}: {}. Edit", r.name, format_minor(r.budgeted, cur)))
        .on_press(move |s: &mut App| start_edit(s, id))
        .child(
            text(if r.budgeted == 0 { "—".to_string() } else { format_minor(r.budgeted, cur) })
                .font(ty::MONEY)
                .color(if r.budgeted == 0 { c.ink_faint } else { c.ink }),
        )
}

pub fn view(s: &App, k: &Kit, c: &Colors, _layer: &mut Vec<El>) -> El {
    let cur = s.currency().to_string();
    let Some(bm) = &s.d.budget else { return w::empty("No budget", "", None, c) };
    let envelope = bm.mode == BudgetMode::Envelope;
    let mode = SegmentedControl::new(&["Monthly limits", "Envelopes"], Some(if envelope { 1 } else { 0 }))
        .label("Budget style")
        .on_pick(|s: &mut App, i: usize, _: &mut Tx| {
            let m = if i == 1 { BudgetMode::Envelope } else { BudgetMode::Monthly };
            if s.book.budget_mode() != m {
                s.exec(Command::SetBudgetMode(m));
            }
        })
        .build(k);
    let month = s.month;
    let header = row()
        .w_full()
        .gap(10.0)
        .flex_wrap()
        .justify_between()
        .center_y()
        .child(super::overview::month_nav(s, k, c))
        .child(
            row()
                .gap(8.0)
                .flex_wrap()
                .center_y()
                .child(mode)
                .child(
                    Button::new("Copy last month")
                        .variant(ButtonVariant::Neutral)
                        .control_size(ControlSize::Small)
                        .on_press(move |s: &mut App| {
                            if s.exec(Command::CopyBudgets { from: month.prev(), to: month }) {
                                s.toast(
                                    format!("Copied {} budgets into {}", month.prev().label(), month.label()),
                                    ToastKind::Success,
                                );
                            }
                        })
                        .build(k)
                        .key("bud-copy"),
                )
                .child(
                    Button::new("Fill from history")
                        .variant(ButtonVariant::Neutral)
                        .control_size(ControlSize::Small)
                        .help("Set each category to its average over the last three months")
                        .on_press(move |s: &mut App| {
                            let sugg = cw_core::budget::suggest(&s.book, month);
                            let mut cs = cw_core::ChangeSet::default();
                            for (cat, amt) in sugg {
                                cs.push(cw_core::Change::Budget { month, category_id: cat, amount: Some(amt) });
                            }
                            let n = cs.len();
                            if s.exec(Command::Raw { label: "Fill budget from history".into(), changes: cs }) {
                                s.toast(
                                    format!("Filled {n} categories from your last three months"),
                                    ToastKind::Success,
                                );
                            }
                        })
                        .build(k)
                        .key("bud-fill"),
                ),
        );

    // Summary strip.
    let mut summary = el().key("bud-summary").w_full().auto_fit_columns(185.0).gap(14.0);
    if envelope {
        let lta = bm.left_to_assign;
        summary = summary
            .child(
                col()
                    .key("left-to-assign")
                    .w_full()
                    .min_w(0.0)
                    .padding(16.0)
                    .gap(4.0)
                    .radius(13.0)
                    .border(1.0, if lta < 0 { c.rose.alpha(0.35) } else { c.sage.alpha(0.35) })
                    .fill(if lta < 0 { c.rose_soft } else { c.sage_soft })
                    .child(w::label("Left to assign", c))
                    .child(text(format_minor(lta, &cur)).font(ty::FIGURE_L).color(if lta < 0 {
                        c.rose
                    } else {
                        c.sage
                    }))
                    .child(
                        w::small(
                            if lta > 0 {
                                "Give every dollar a job: assign it to a category below.".to_string()
                            } else if lta < 0 {
                                "You've assigned more than you have. Lower a category or two.".to_string()
                            } else {
                                "Every dollar has a job.".to_string()
                            },
                            c,
                        )
                        .wrap(),
                    ),
            )
            .child(w::tile(
                "bud-income",
                "Income this month",
                format_minor(bm.income, &cur),
                w::small("in income categories", c),
                c,
            ))
            .child(w::tile(
                "bud-overspent",
                "Overspent last month",
                format_minor(bm.overspent_last_month, &cur),
                w::small(if bm.overspent_last_month > 0 { "taken from this month" } else { "nothing to cover" }, c),
                c,
            ));
    } else {
        let left = bm.budgeted - bm.spent;
        summary = summary
            .child(w::tile(
                "bud-budgeted",
                "Budgeted",
                format_minor(bm.budgeted, &cur),
                w::small(format!("for {}", s.month.label()), c),
                c,
            ))
            .child(w::tile(
                "bud-spent",
                "Spent",
                format_minor(bm.spent, &cur),
                w::small(
                    format!(
                        "{:.0}% of budget",
                        if bm.budgeted > 0 { bm.spent as f64 * 100.0 / bm.budgeted as f64 } else { 0.0 }
                    ),
                    c,
                ),
                c,
            ))
            .child(w::tile(
                "bud-left",
                if left >= 0 { "Left" } else { "Over" },
                format_minor(left.abs(), &cur),
                w::small(if left >= 0 { "to spend this month" } else { "past your budget" }, c),
                c,
            ));
    }

    // Groups.
    let head = |t: &str| text(t.to_string()).font(ty::LABEL).color(c.ink_faint);
    let mut table = col()
        .key("bud-table")
        .w_full()
        .fill(c.card)
        .radius(13.0)
        .border(1.0, c.rule)
        .shadow(1.5, 6.0, c.shadow)
        .px(18.0)
        .py(10.0)
        .child(
            row()
                .w_full()
                .py(8.0)
                .gap(12.0)
                .child(head("CATEGORY").grow(1.0))
                .child(row().w(104.0).px(8.0).justify_end().child(head(if envelope { "ASSIGNED" } else { "BUDGETED" })))
                .child(row().w(100.0).justify_end().child(head("SPENT")))
                .child(row().w(108.0).justify_end().child(head(if envelope { "AVAILABLE" } else { "LEFT" }))),
        );
    for g in &bm.groups {
        table = table.child(
            row()
                .key(format!("bud-group-{}", g.group_id))
                .w_full()
                .pt(14.0)
                .pb(6.0)
                .gap(12.0)
                .border_sides([0.0, 0.0, 1.0, 0.0], c.rule_strong)
                .child(text(g.name.clone()).font(ty::HEADING).color(c.ink).grow(1.0))
                .child(
                    row()
                        .w(104.0)
                        .px(8.0)
                        .justify_end()
                        .child(text(format_minor(g.budgeted, &cur)).font(ty::MONEY_SMALL).color(c.ink_soft)),
                )
                .child(
                    row()
                        .w(100.0)
                        .justify_end()
                        .child(text(format_minor(g.spent, &cur)).font(ty::MONEY_SMALL).color(c.ink_soft)),
                )
                .child(
                    row()
                        .w(108.0)
                        .justify_end()
                        .child(text(format_minor(g.remaining, &cur)).font(ty::MONEY_SMALL).color(c.ink_soft)),
                ),
        );
        for r in &g.rows {
            let remaining_color = if r.remaining < 0 {
                c.rose
            } else if r.budgeted == 0 && r.carried == 0 {
                c.ink_faint
            } else {
                c.sage
            };
            table = table.child(
                col()
                    .key(format!("bud-row-{}", r.category_id))
                    .w_full()
                    .py(8.0)
                    .gap(6.0)
                    .border_sides([0.0, 0.0, 1.0, 0.0], c.rule)
                    .child(
                        row()
                            .w_full()
                            .gap(12.0)
                            .center_y()
                            .child(text(r.name.clone()).font(ty::BODY).color(c.ink).grow(1.0).truncate())
                            .child(amount_cell(s, r, k, c))
                            .child(
                                row()
                                    .w(100.0)
                                    .justify_end()
                                    .child(text(format_minor(r.spent, &cur)).font(ty::MONEY).color(c.ink_soft)),
                            )
                            .child(
                                row().w(108.0).justify_end().child(
                                    text(format_minor(r.remaining, &cur))
                                        .font(ty::MONEY_STRONG)
                                        .color(remaining_color)
                                        .align(Align::End),
                                ),
                            ),
                    )
                    .child(if r.budgeted > 0 || r.carried > 0 {
                        w::progress(r.progress(), c, format!("bud-bar-{}", r.category_id))
                    } else {
                        el().h(0.0)
                    }),
            );
        }
    }

    col()
        .key("budget")
        .w_full()
        .gap(16.0)
        .child(header)
        .child(summary)
        .child(table)
        .child(w::small(
            if envelope {
                "Envelopes: assign income to categories. What's left carries into next month; overspending comes out of next month's money to assign."
            } else {
                "Monthly limits: set what you'd like to spend in each category this month. Click an amount to change it."
            },
            c,
        ))
}
