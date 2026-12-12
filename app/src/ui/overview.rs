//! Overview: this month at a glance.

use cw_core::model::Month;
use cw_core::{format_compact, format_minor};
use rune::{El, col, row, text};
use rune_kit::{Button, ButtonVariant, ControlSize, IconButton, IconButtonVariant, Kit};

use super::{charts, icons, widgets as w};
use crate::state::{App, Screen};
use crate::theme::{Colors, ty};

pub fn month_nav(s: &App, k: &Kit, c: &Colors) -> El {
    let at_now = s.month >= Month::of(s.today);
    row()
        .key("month-nav")
        .gap(4.0)
        .center_y()
        .child(
            IconButton::new(&icons::CHEVRON_L)
                .variant(IconButtonVariant::GhostMuted)
                .label("Previous month")
                .on_press(|s: &mut App| {
                    s.month = s.month.prev();
                    s.recompute(false);
                })
                .build(k)
                .key("month-prev"),
        )
        .child(text(s.month.label()).key("month-label").font(ty::DISPLAY).color(c.ink))
        .child(
            IconButton::new(&icons::CHEVRON_R)
                .variant(IconButtonVariant::GhostMuted)
                .label("Next month")
                .disabled(at_now)
                .on_press(|s: &mut App| {
                    if s.month < Month::of(s.today) {
                        s.month = s.month.next();
                        s.recompute(false);
                    }
                })
                .build(k)
                .key("month-next"),
        )
}

fn delta(now: i64, before: i64, cur: &str, good_when_down: bool, c: &Colors) -> El {
    if before == 0 {
        return w::small("—", c);
    }
    let diff = now - before;
    let pct = (diff as f64 * 100.0 / before.abs() as f64).round() as i64;
    let up = diff > 0;
    let good = if good_when_down { !up } else { up };
    let color = if diff == 0 {
        c.ink_faint
    } else if good {
        c.sage
    } else {
        c.rose
    };
    let arrow = if up {
        "▲"
    } else if diff < 0 {
        "▼"
    } else {
        "•"
    };
    row()
        .gap(5.0)
        .flex_wrap()
        .center_y()
        .child(text(format!("{arrow} {} ({pct:+}%)", format_minor(diff.abs(), cur))).font(ty::MONEY_SMALL).color(color))
        .child(w::small("vs last mo", c))
}

pub fn view(s: &App, k: &Kit, c: &Colors, _layer: &mut Vec<El>) -> El {
    let cur = s.currency().to_string();
    let d = &s.d;
    let money = |v: i64| format_minor(v, &cur);

    let header = row().w_full().gap(10.0).flex_wrap().justify_between().center_y().child(month_nav(s, k, c)).child(
        Button::new("Ask a question")
            .variant(ButtonVariant::Ghost)
            .control_size(ControlSize::Small)
            .on_press(|s: &mut App| s.go(Screen::Ask))
            .build(k)
            .key("ov-ask"),
    );

    let nw = d.networth.last().map(|p| p.net).unwrap_or(0);
    let nw_prev = if d.networth.len() >= 2 { d.networth[d.networth.len() - 2].net } else { 0 };
    let tiles = rune::el()
        .key("tiles")
        .w_full()
        .auto_fit_columns(195.0)
        .gap(14.0)
        .child(w::tile(
            "tile-spent",
            "Spent",
            money(d.this_month.spending),
            delta(d.this_month.spending, d.last_month.spending, &cur, true, c),
            c,
        ))
        .child(w::tile(
            "tile-income",
            "Income",
            money(d.this_month.income),
            delta(d.this_month.income, d.last_month.income, &cur, false, c),
            c,
        ))
        .child(w::tile(
            "tile-saved",
            if d.this_month.net >= 0 { "Kept" } else { "Overspent" },
            money(d.this_month.net.abs()),
            w::small(
                if d.this_month.income > 0 {
                    format!("{:.0}% of income", d.this_month.net as f64 * 100.0 / d.this_month.income as f64)
                } else {
                    "No income yet this month".into()
                },
                c,
            ),
            c,
        ))
        .child(w::tile("tile-networth", "Net worth", money(nw), delta(nw, nw_prev, &cur, false, c), c));

    // Spending by category.
    let top: Vec<_> = d.by_category.iter().take(6).collect();
    let rest: i64 = d.by_category.iter().skip(6).map(|x| x.amount).sum();
    let mut parts: Vec<(f32, rune::Color)> =
        top.iter().enumerate().map(|(i, x)| (x.amount.max(0) as f32, c.series[i % 7])).collect();
    let mut legend: Vec<(String, String, rune::Color)> =
        top.iter().enumerate().map(|(i, x)| (x.name.clone(), money(x.amount), c.series[i % 7])).collect();
    if rest > 0 {
        parts.push((rest as f32, c.series[7]));
        legend.push(("Everything else".into(), money(rest), c.series[7]));
    }
    let spending =
        w::card(c).key("card-categories").child(w::label("Where it went", c)).child(if d.by_category.is_empty() {
            w::body("Nothing spent yet this month.", c)
        } else {
            row()
                .w_full()
                .gap(22.0)
                .center_y()
                .child(charts::donut("donut", &parts, format_compact(d.this_month.spending, &cur), "spent", 150.0, c))
                .child(col().grow(1.0).min_w(0.0).child(charts::legend(&legend, c)))
        });

    let flow_items: Vec<(String, i64, i64)> =
        d.flow.iter().map(|f| (f.month.short().to_string(), f.income, f.spending)).collect();
    let cash = w::card(c)
        .key("card-flow")
        .child(
            row().w_full().justify_between().child(w::label("Cash flow · 6 months", c)).child(
                row()
                    .gap(12.0)
                    .child(
                        row()
                            .gap(5.0)
                            .center_y()
                            .child(rune::el().size(8.0, 8.0).radius(2.0).fill(c.sage))
                            .child(w::small("In", c)),
                    )
                    .child(
                        row()
                            .gap(5.0)
                            .center_y()
                            .child(rune::el().size(8.0, 8.0).radius(2.0).fill(c.copper))
                            .child(w::small("Out", c)),
                    ),
            ),
        )
        .child(charts::paired("flow-chart", &flow_items, 120.0, &|v| format_compact(v, &cur), c));

    // Budget: the categories closest to (or past) their limit.
    let mut budget = w::card(c).key("card-budget").child(
        row().w_full().justify_between().center_y().child(w::label("Budget", c)).child(
            Button::new("Open budget")
                .variant(ButtonVariant::Ghost)
                .control_size(ControlSize::Small)
                .on_press(|s: &mut App| s.go(Screen::Budget))
                .build(k)
                .key("ov-open-budget"),
        ),
    );
    if let Some(bm) = &d.budget {
        let mut rows: Vec<_> =
            bm.groups.iter().flat_map(|g| g.rows.iter()).filter(|r| r.budgeted > 0 || r.spent > 0).collect();
        rows.sort_by(|a, b| b.progress().partial_cmp(&a.progress()).unwrap_or(std::cmp::Ordering::Equal));
        if rows.is_empty() {
            budget = budget.child(w::body("No budget set for this month yet.", c));
        }
        for r in rows.into_iter().take(5) {
            let left = if r.remaining >= 0 {
                format!("{} left", money(r.remaining))
            } else {
                format!("{} over", money(-r.remaining))
            };
            budget = budget.child(
                col()
                    .key(format!("ovb-{}", r.category_id))
                    .w_full()
                    .gap(5.0)
                    .child(
                        row()
                            .w_full()
                            .justify_between()
                            .child(text(r.name.clone()).font(ty::BODY_MEDIUM).color(c.ink))
                            .child(text(left).font(ty::MONEY_SMALL).color(if r.remaining < 0 {
                                c.rose
                            } else {
                                c.ink_soft
                            })),
                    )
                    .child(w::progress(r.progress(), c, format!("ovb-bar-{}", r.category_id))),
            );
        }
    }

    // Bills coming up (from cached `Derived::upcoming_31`).
    let cutoff = s.today + chrono::Duration::days(14);
    let mut bills = w::card(c).key("card-bills").child(w::label("Coming up · 14 days", c));
    let mut shown_bills = 0usize;
    for (date, r) in s.d.upcoming_31.iter().take_while(|(d, _)| *d <= cutoff).take(6) {
        shown_bills += 1;
        let days = (*date - s.today).num_days();
        let when = match days {
            0 => "Today".to_string(),
            1 => "Tomorrow".to_string(),
            n => format!("In {n} days · {}", date.format("%b %-d")),
        };
        bills = bills.child(w::ledger_line(
            col()
                .gap(2.0)
                .child(text(r.name.clone()).font(ty::BODY_MEDIUM).color(c.ink).truncate())
                .child(w::small(when, c)),
            text(format_minor(r.amount.abs(), &r.currency)).font(ty::MONEY).color(c.ink),
            c,
        ));
    }
    if shown_bills == 0 {
        bills = bills.child(w::body("No bills due in the next two weeks.", c));
    }

    // Review queue.
    let review = if d.uncategorized > 0 {
        Some(
            w::card(c).key("card-review").child(w::label("To review", c)).child(
                row()
                    .w_full()
                    .justify_between()
                    .center_y()
                    .gap(12.0)
                    .child(
                        w::body(
                            format!(
                                "{} transaction{} need a category. Your choices teach the categorizer.",
                                d.uncategorized,
                                if d.uncategorized == 1 { "" } else { "s" }
                            ),
                            c,
                        )
                        .shrink(),
                    )
                    .child(
                        Button::new("Review")
                            .variant(ButtonVariant::Contrast)
                            .control_size(ControlSize::Small)
                            .on_press(|s: &mut App| {
                                s.txv.category = Some(None);
                                s.refresh_txn_rows();
                                s.go(Screen::Transactions);
                            })
                            .build(k)
                            .key("ov-review"),
                    ),
            ),
        )
    } else {
        None
    };

    let mut page = col().key("overview").w_full().gap(16.0).child(header).child(tiles);
    if let Some(r) = review {
        page = page.child(r);
    }
    page.child(rune::el().w_full().auto_fit_columns(360.0).gap(16.0).items_start().child(spending).child(cash))
        .child(rune::el().w_full().auto_fit_columns(360.0).gap(16.0).items_start().child(budget).child(bills))
}
