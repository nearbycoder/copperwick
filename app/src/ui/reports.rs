//! Reports: where the money goes, who gets it, how it changes, and what comes in.

use cw_core::model::Month;
use cw_core::reports::{self, Range};
use cw_core::{format_compact, format_minor};
use rune::{El, Tx, col, el, row, text};
use rune_kit::{Kit, SegmentedControl, Select};

use super::charts::{self, Bar};
use super::widgets as w;
use crate::state::*;
use crate::theme::{Colors, ty};

pub fn view(s: &App, k: &Kit, c: &Colors, layer: &mut Vec<El>) -> El {
    let cur = s.currency().to_string();
    let range = s.report_range.range(s.today);
    let tabs = SegmentedControl::new(&["Spending", "Merchants", "Trends", "Cash flow"], Some(s.report_tab as usize))
        .as_tabs()
        .fit()
        .label("Report")
        .on_pick(|s: &mut App, i: usize, _: &mut Tx| {
            s.report_tab = match i {
                1 => ReportTab::Merchants,
                2 => ReportTab::Trends,
                3 => ReportTab::CashFlow,
                _ => ReportTab::Spending,
            }
        })
        .build(k);
    let labels: Vec<&str> = ReportRange::ALL.iter().map(|r| r.label()).collect();
    let range_select = Select::new("report-range", &labels)
        .current(Some(s.report_range.label()))
        .open(s.open_popup.as_deref() == Some("report-range"))
        .label("Period")
        .width(170.0)
        .on_toggle(|s: &mut App| {
            s.open_popup =
                if s.open_popup.as_deref() == Some("report-range") { None } else { Some("report-range".into()) }
        })
        .on_close(|s: &mut App| s.open_popup = None)
        .on_choose(|s: &mut App, v: &str, _: &mut Tx| {
            if let Some(r) = ReportRange::ALL.iter().find(|r| r.label() == v) {
                s.report_range = *r;
            }
            s.open_popup = None;
        })
        .build(k, layer);
    let header = row().w_full().gap(10.0).flex_wrap().justify_between().center_y().child(tabs).child(range_select);
    let period = w::small(format!("{} – {}", range.start.format("%b %-d, %Y"), range.end.format("%b %-d, %Y")), c);
    let money = |v: i64| format_minor(v, &cur);
    let compact = |v: i64| format_compact(v, &cur);

    let body = match s.report_tab {
        ReportTab::Spending => {
            let cats = reports::spending_by_category(&s.book, range);
            let total: i64 = cats.iter().map(|x| x.amount).sum();
            if cats.is_empty() {
                w::empty("Nothing spent in this period", "Pick a longer period, or import more history.", None, c)
            } else {
                let mut parts: Vec<(f32, rune::Color)> =
                    cats.iter().take(7).enumerate().map(|(i, x)| (x.amount.max(0) as f32, c.series[i])).collect();
                let rest: i64 = cats.iter().skip(7).map(|x| x.amount.max(0)).sum();
                if rest > 0 {
                    parts.push((rest as f32, c.series[7]));
                }
                let mut list = col().key("cat-list").w_full().gap(0.0);
                for (i, x) in cats.iter().enumerate() {
                    let pct = if total > 0 { x.amount as f64 * 100.0 / total as f64 } else { 0.0 };
                    let cat = x.category_id;
                    list = list.child(
                        row()
                            .key(format!("cat-row-{i}"))
                            .w_full()
                            .py(9.0)
                            .gap(12.0)
                            .center_y()
                            .border_sides([0.0, 0.0, 1.0, 0.0], c.rule)
                            .role("button")
                            .focusable(true)
                            .label(format!("{}: {} ({pct:.0}%). Show transactions", x.name, money(x.amount)))
                            .hover_fill(c.well)
                            .focus_ring(2.0, 1.0, c.copper)
                            .on_press(move |s: &mut App| {
                                s.txv.category = Some(cat);
                                s.txv.month = None;
                                s.refresh_txn_rows();
                                s.go(Screen::Transactions);
                            })
                            .child(el().size(10.0, 10.0).radius(3.0).fill(c.series[i.min(7)]))
                            .child(
                                col()
                                    .grow(1.0)
                                    .min_w(0.0)
                                    .child(text(x.name.clone()).font(ty::BODY_MEDIUM).color(c.ink).truncate())
                                    .child(
                                        w::small(
                                            format!(
                                                "{} · {} transaction{}",
                                                x.group,
                                                x.count,
                                                if x.count == 1 { "" } else { "s" }
                                            ),
                                            c,
                                        )
                                        .truncate(),
                                    ),
                            )
                            .child(
                                row()
                                    .w(40.0)
                                    .justify_end()
                                    .child(text(format!("{pct:.0}%")).font(ty::MONEY_SMALL).color(c.ink_faint)),
                            )
                            .child(
                                row().w(96.0).justify_end().child(text(money(x.amount)).font(ty::MONEY).color(c.ink)),
                            ),
                    );
                }
                // Spending per month beside the breakdown, so the period's shape is visible too.
                let last = Month::of(range.end);
                let months = range.month_list().len().clamp(2, 12) as i32;
                let bars: Vec<Bar> = reports::spending_series(&s.book, last, months, None)
                    .iter()
                    .map(|(m, v)| Bar {
                        label: if months > 6 { m.short()[..1].to_string() } else { m.short().to_string() },
                        value: *v,
                        color: c.copper,
                        ghost: None,
                    })
                    .collect();
                el().w_full()
                    .auto_fit_columns(340.0)
                    .gap(16.0)
                    .items_start()
                    .child(
                        col()
                            .w_full()
                            .min_w(0.0)
                            .gap(16.0)
                            .child(
                                w::card(c)
                                    .key("spend-donut")
                                    .w_full()
                                    .items_center()
                                    .child(w::label("Spending", c))
                                    .child(charts::donut("report-donut", &parts, compact(total), "total", 210.0, c))
                                    .child(period),
                            )
                            .child(
                                w::card(c)
                                    .key("spend-months")
                                    .w_full()
                                    .child(w::label("By month", c))
                                    .child(charts::columns("spend-month-bars", &bars, 120.0, &compact, c)),
                            ),
                    )
                    .child(
                        w::card(c).key("spend-list").w_full().min_w(0.0).child(w::label("By category", c)).child(list),
                    )
            }
        }
        ReportTab::Merchants => {
            let merchants = reports::spending_by_merchant(&s.book, range, 15);
            if merchants.is_empty() {
                w::empty("No merchants in this period", "Pick a longer period.", None, c)
            } else {
                let rows: Vec<(String, i64, rune::Color)> =
                    merchants.iter().map(|m| (format!("{}  ·  {}×", m.name, m.count), m.amount, c.copper)).collect();
                w::card(c)
                    .key("merchants")
                    .child(row().w_full().justify_between().child(w::label("Top merchants", c)).child(period))
                    .child(charts::ranked("merchant-bars", &rows, &money, c))
            }
        }
        ReportTab::Trends => {
            let last = Month::of(range.end);
            let months = range.month_list().len().max(3) as i32;
            let series = reports::spending_series(&s.book, last, months, None);
            let avg = if series.is_empty() { 0 } else { series.iter().map(|x| x.1).sum::<i64>() / series.len() as i64 };
            let bars: Vec<Bar> = series
                .iter()
                .map(|(m, v)| Bar {
                    label: if months > 8 {
                        m.short()[..1].to_string() + &m.short()[1..]
                    } else {
                        m.short().to_string()
                    },
                    value: *v,
                    color: if *v > avg { c.copper } else { c.sage },
                    ghost: Some(avg),
                })
                .collect();
            let trends = reports::trends(&s.book, last, 3);
            let mut changes = col().key("trend-list").w_full();
            for (i, t) in trends.iter().take(8).enumerate() {
                let up = t.change > 0;
                changes = changes.child(w::ledger_line(
                    col()
                        .gap(2.0)
                        .child(text(t.name.clone()).font(ty::BODY_MEDIUM).color(c.ink))
                        .child(w::small(format!("{} this month · {} usual", money(t.this_month), money(t.average)), c)),
                    text(format!("{} {}", if up { "▲" } else { "▼" }, money(t.change.abs())))
                        .key(format!("trend-{i}"))
                        .font(ty::MONEY)
                        .color(if up { c.rose } else { c.sage }),
                    c,
                ));
            }
            col()
                .w_full()
                .gap(16.0)
                .child(
                    w::card(c)
                        .key("trend-chart")
                        .child(
                            row()
                                .w_full()
                                .gap(10.0)
                                .flex_wrap()
                                .justify_between()
                                .center_y()
                                .child(w::label("Spending by month", c))
                                .child(
                                    row()
                                        .gap(10.0)
                                        .center_y()
                                        .child(
                                            row()
                                                .gap(5.0)
                                                .center_y()
                                                .child(el().w(12.0).h(2.0).radius(1.0).fill(c.copper.alpha(0.7)))
                                                .child(w::small(format!("Avg {}", money(avg)), c)),
                                        )
                                        .child(
                                            row()
                                                .gap(5.0)
                                                .center_y()
                                                .child(el().size(8.0, 8.0).radius(2.0).fill(c.sage))
                                                .child(w::small("Below avg", c)),
                                        )
                                        .child(
                                            row()
                                                .gap(5.0)
                                                .center_y()
                                                .child(el().size(8.0, 8.0).radius(2.0).fill(c.copper))
                                                .child(w::small("Above avg", c)),
                                        ),
                                ),
                        )
                        .child(charts::columns("spend-columns", &bars, 160.0, &money, c)),
                )
                .child(
                    w::card(c)
                        .key("trend-changes")
                        .child(w::label(format!("Biggest changes in {} vs the 3 months before", last.label()), c))
                        .child(changes),
                )
        }
        ReportTab::CashFlow => {
            let last = Month::of(range.end);
            let months = range.month_list().len().max(3) as i32;
            let flow = reports::cash_flow(&s.book, last, months);
            let items: Vec<(String, i64, i64)> =
                flow.iter().map(|f| (f.month.short().to_string(), f.income, f.spending)).collect();
            let mut table = col().key("flow-table").w_full().child(
                row()
                    .w_full()
                    .pb(6.0)
                    .gap(12.0)
                    .border_sides([0.0, 0.0, 1.0, 0.0], c.rule_strong)
                    .child(w::label("Month", c).grow(1.0))
                    .child(row().w(96.0).justify_end().child(w::label("In", c)))
                    .child(row().w(96.0).justify_end().child(w::label("Out", c)))
                    .child(row().w(134.0).justify_end().child(w::label("Kept", c))),
            );
            let (ti, ts) = flow.iter().fold((0, 0), |(a, b), f| (a + f.income, b + f.spending));
            for f in flow.iter().rev() {
                let rate = if f.income > 0 { f.net as f64 * 100.0 / f.income as f64 } else { 0.0 };
                table = table.child(w::ledger_line(
                    text(f.month.label()).font(ty::BODY).color(c.ink).truncate(),
                    row()
                        .gap(12.0)
                        .child(row().w(96.0).justify_end().child(text(money(f.income)).font(ty::MONEY).color(c.sage)))
                        .child(
                            row()
                                .w(96.0)
                                .justify_end()
                                .child(text(money(f.spending)).font(ty::MONEY).color(c.ink_soft)),
                        )
                        .child(
                            row().w(134.0).justify_end().child(
                                text(format!("{} ({rate:.0}%)", money(f.net)))
                                    .font(ty::MONEY_STRONG)
                                    .color(if f.net >= 0 { c.ink } else { c.rose }),
                            ),
                        ),
                    c,
                ));
            }
            col()
                .w_full()
                .gap(16.0)
                .child(
                    el().w_full()
                        .auto_fit_columns(180.0)
                        .gap(14.0)
                        .child(w::tile("cf-in", "Money in", money(ti), w::small(format!("over {months} months"), c), c))
                        .child(w::tile("cf-out", "Money out", money(ts), w::small("excluding transfers", c), c))
                        .child(w::tile(
                            "cf-net",
                            "Kept",
                            money(ti - ts),
                            w::small(
                                if ti > 0 {
                                    format!("{:.0}% of income", (ti - ts) as f64 * 100.0 / ti as f64)
                                } else {
                                    String::new()
                                },
                                c,
                            ),
                            c,
                        )),
                )
                .child(
                    w::card(c)
                        .key("cf-chart")
                        .child(
                            row().w_full().justify_between().child(w::label("In and out", c)).child(
                                row()
                                    .gap(12.0)
                                    .child(
                                        row()
                                            .gap(5.0)
                                            .center_y()
                                            .child(el().size(8.0, 8.0).radius(2.0).fill(c.sage))
                                            .child(w::small("In", c)),
                                    )
                                    .child(
                                        row()
                                            .gap(5.0)
                                            .center_y()
                                            .child(el().size(8.0, 8.0).radius(2.0).fill(c.copper))
                                            .child(w::small("Out", c)),
                                    ),
                            ),
                        )
                        .child(charts::paired("cf-bars", &items, 160.0, &compact, c)),
                )
                .child(w::card(c).key("cf-table").child(w::label("Month by month", c)).child(table))
        }
    };
    let _ = Range::new;
    col().key("reports").w_full().gap(16.0).child(header).child(body)
}
