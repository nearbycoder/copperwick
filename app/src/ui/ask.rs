//! Ask: plain-English questions, answered on this computer, with the work shown.

use cw_ask::{Answer, Context, Measure};
use cw_core::format_minor;
use rune::{El, Tx, col, el, row, text};
use rune_kit::{Button, ButtonVariant, ControlSize, Kit, Progress, TextInput};

use super::widgets as w;
use crate::state::*;
use crate::theme::{Colors, ty};
use crate::worker::Job;

pub const EXAMPLES: [&str; 6] = [
    "What did I spend on groceries in October vs September?",
    "Top 5 merchants this year",
    "How much did I save last month?",
    "Biggest purchases in the last 60 days",
    "Spending by category this month",
    "How much came in from my job this year?",
];

pub fn submit_question(s: &mut App, q: &str) {
    let q = q.trim().to_string();
    if q.is_empty() || s.ask.pending.is_some() {
        return;
    }
    let ctx = Context::from_book(&s.book, s.today);
    let parsed = cw_ask::parse(&q, &ctx);
    let currency = s.currency().to_string();
    s.ask.error = None;
    s.ask.input = rune::TextEdit::new("");
    if parsed.confidence >= cw_ask::RULES_CONFIDENT || !matches!(s.ai, AiStatus::Ready(_)) {
        let mut notes = parsed.notes.clone();
        if parsed.confidence < cw_ask::RULES_CONFIDENT && matches!(s.ai, AiStatus::Missing) {
            notes.push("Tip: download the on-device model in Settings to understand freer questions.".into());
        }
        s.ask.pending = Some(q.clone());
        s.worker.send(Job::Ask {
            question: q,
            plan: parsed.plan,
            notes,
            interpreted_by: "Built-in question parser".into(),
            currency,
        });
    } else {
        s.ask.pending = Some(q.clone());
        s.ask.fallback = Some(parsed);
        let prompt = cw_ask::prompt::chat_prompt(&ctx, &q);
        let grammar = cw_ask::prompt::grammar(&ctx, &q);
        s.worker.send(Job::PlanWithModel { question: q, prompt, grammar });
    }
}

/// The model answered with a plan (or failed): ground it and run it, or fall back to the parser.
pub fn on_model_plan(s: &mut App, question: String, result: Result<String, String>, ms: u128) {
    let ctx = Context::from_book(&s.book, s.today);
    let currency = s.currency().to_string();
    let model = match &s.ai {
        AiStatus::Ready(d) => d.clone(),
        _ => "on-device model".into(),
    };
    match result.and_then(|json| cw_ask::prompt::plan_from_model_json(&json)) {
        Ok(plan) => {
            let (plan, notes) = cw_ask::ground(plan, &question, &ctx);
            s.ask.fallback = None;
            s.worker.send(Job::Ask {
                question,
                plan,
                notes,
                interpreted_by: format!("On-device model ({model}, {:.1} s)", ms as f64 / 1000.0),
                currency,
            });
        }
        Err(e) => {
            let fb = s.ask.fallback.take().unwrap_or_else(|| cw_ask::parse(&question, &ctx));
            let mut notes = fb.notes.clone();
            notes.push(format!("The on-device model couldn't help ({e}); this is the built-in parser's reading."));
            s.worker.send(Job::Ask {
                question,
                plan: fb.plan,
                notes,
                interpreted_by: "Built-in question parser".into(),
                currency,
            });
        }
    }
}

fn model_status(s: &App, k: &Kit, c: &Colors) -> El {
    let spec = crate::boot::chosen_model(&s.paths, &s.settings);
    let line = |dot: rune::Color, msg: String| {
        row()
            .grow(1.0)
            .min_w(0.0)
            .gap(8.0)
            .center_y()
            .child(el().size(7.0, 7.0).radius(4.0).fill(dot))
            .child(text(msg).font(ty::SMALL).color(c.ink_soft).wrap().grow(1.0).min_w(0.0))
    };
    match &s.ai {
        AiStatus::Ready(d) => line(c.sage, format!("On-device model ready: {} ({d}). Your questions never leave this computer.", spec.name)),
        AiStatus::Loading => line(c.gold, format!("Loading {}…", spec.name)),
        AiStatus::Downloading { done, total, rate, verifying } => col()
            .gap(6.0)
            .w_full()
            .child(line(
                c.gold,
                if *verifying {
                    "Checking the download's checksum…".to_string()
                } else {
                    format!("Downloading {}: {:.0} of {:.0} MB ({:.1} MB/s)", spec.name, *done as f64 / 1e6, *total as f64 / 1e6, rate / 1e6)
                },
            ))
            .child(Progress::new(Some(if *total > 0 { *done as f32 / *total as f32 } else { 0.0 })).label("Model download").build(k).key("ask-dl-progress")),
        AiStatus::Missing | AiStatus::Failed(_) => row()
            .w_full()
            .gap(10.0)
            .flex_wrap()
            .center_y()
            .justify_between()
            .child(line(
                c.ink_faint,
                match &s.ai {
                    AiStatus::Failed(e) => format!("The on-device model isn't available ({e}). The built-in parser answers common questions."),
                    _ => format!("The built-in parser answers common questions. For freer questions, download {} ({}, runs on this computer).", spec.name, spec.size_label()),
                },
            ))
            .child(
                Button::new("Download model")
                    .variant(ButtonVariant::Neutral)
                    .control_size(ControlSize::Small)
                    .on_press(start_download)
                    .build(k)
                    .key("ask-download"),
            ),
    }
}

pub fn start_download(s: &mut App) {
    let spec = crate::boot::chosen_model(&s.paths, &s.settings);
    s.ai = AiStatus::Downloading { done: 0, total: spec.size, rate: 0.0, verifying: false };
    s.worker.send(Job::Download { spec, dir: s.paths.models() });
}

fn answer_card(s: &App, i: usize, a: &Answer, k: &Kit, c: &Colors) -> El {
    let cur = a.currency.clone();
    let money = |v: i64| format_minor(v, &cur);
    let mut card = w::card(c)
        .key(format!("answer-{i}"))
        .child(
            row()
                .gap(8.0)
                .center_y()
                .child(rune::icon(&super::icons::ASK, 13.0).color(c.ink_faint))
                .child(text(a.question.clone()).font(ty::SMALL_MEDIUM).color(c.ink_soft).wrap().shrink()),
        )
        .child(
            text(a.headline.clone())
                .key("headline")
                .font(ty::TITLE)
                .color(c.ink)
                .wrap()
                .live_region(rune::LiveRegion::Polite),
        );
    for d in &a.details {
        card = card.child(text(d.clone()).font(ty::BODY).color(c.ink_soft).wrap());
    }
    // Comparisons: one bar per period.
    if a.values.len() > 1 && a.plan.group_by.is_none() {
        let max = a.values.iter().map(|v| v.value.abs()).max().unwrap_or(1).max(1) as f32;
        let mut bars = col().w_full().gap(8.0);
        for (j, v) in a.values.iter().enumerate() {
            let shown = if a.plan.measure == Measure::Count { v.value.to_string() } else { money(v.value) };
            bars = bars.child(
                row()
                    .w_full()
                    .gap(10.0)
                    .center_y()
                    .child(row().w(116.0).child(text(v.label.clone()).font(ty::SMALL).color(c.ink_soft).truncate()))
                    .child(
                        el().grow(1.0).h(10.0).radius(5.0).fill(c.rule).child(
                            el().key(format!("cmp-{j}"))
                                .w_frac((v.value.abs() as f32 / max).clamp(0.02, 1.0))
                                .h_full()
                                .radius(5.0)
                                .fill(if j == 0 { c.copper } else { c.rule_strong }),
                        ),
                    )
                    .child(row().w(96.0).justify_end().child(text(shown).font(ty::MONEY).color(c.ink))),
            );
        }
        card = card.child(bars);
    }
    if !a.rows.is_empty() {
        let mut list = col().w_full();
        for (j, r) in a.rows.iter().take(15).enumerate() {
            let label = if a.plan.group_by == Some(cw_ask::GroupBy::Month) {
                cw_core::Month::parse(&r.key).map(|m| m.label()).unwrap_or(r.key.clone())
            } else {
                r.key.clone()
            };
            let v = if a.plan.measure == Measure::Count { r.value.to_string() } else { money(r.value) };
            list = list.child(w::ledger_line(
                row()
                    .gap(10.0)
                    .child(text(format!("{}.", j + 1)).font(ty::MONEY_SMALL).color(c.ink_faint))
                    .child(text(label).font(ty::BODY).color(c.ink)),
                row().gap(14.0).child(w::small(format!("{}×", r.count), c)).child(text(v).font(ty::MONEY).color(c.ink)),
                c,
            ));
        }
        card = card.child(list);
    }
    for n in &a.notes {
        card = card.child(w::small(n.clone(), c));
    }
    // Show the work.
    if s.ask.show_work {
        let all_sql = a.sql.join(";\n\n");
        let mut work = col()
            .key("work")
            .w_full()
            .gap(10.0)
            .padding(14.0)
            .radius(11.0)
            .border(1.0, c.rule)
            .fill(c.well)
            .child(
                row()
                    .w_full()
                    .gap(8.0)
                    .flex_wrap()
                    .justify_between()
                    .center_y()
                    .child(row().gap(8.0).center_y().child(w::label("How this was answered", c)).child(w::pill(
                        "Read-only SQL",
                        c.sage,
                        c.sage_soft,
                    )))
                    .child(
                        Button::new("Copy SQL")
                            .variant(ButtonVariant::Ghost)
                            .control_size(ControlSize::Small)
                            .on_press_tx(move |s: &mut App, tx: &mut Tx| {
                                tx.copy(all_sql.clone());
                                s.toast("Copied read-only SQL to clipboard.", ToastKind::Info);
                            })
                            .build(k)
                            .key(format!("copy-sql-{i}")),
                    ),
            )
            .child(
                col()
                    .w_full()
                    .gap(3.0)
                    .child(text(format!("Understood by: {}", a.interpreted_by)).font(ty::SMALL).color(c.ink_soft))
                    .child(text(format!("Plan: {}", a.plan.describe())).font(ty::SMALL).color(c.ink_soft).wrap()),
            );
        for sql in &a.sql {
            work = work.child(
                col().w_full().px(12.0).py(10.0).radius(8.0).border(1.0, c.rule).fill(c.paper).child(
                    text(sql.clone())
                        .font(rune::tok::TextStyle { family: rune::tok::Family::SystemMono, ..ty::SMALL })
                        .color(c.ink)
                        .selectable(true)
                        .wrap(),
                ),
            );
        }
        let n = a.transactions.len();
        work = work
            .child(w::label(format!("Matching transactions ({n}{})", if n >= 200 { "+, first 200" } else { "" }), c));
        let mut tl = col().w_full();
        for t in a.transactions.iter().take(40) {
            tl = tl.child(
                row()
                    .w_full()
                    .py(5.0)
                    .gap(10.0)
                    .border_sides([0.0, 0.0, 1.0, 0.0], c.rule)
                    .child(
                        row()
                            .w(66.0)
                            .child(text(t.date.format("%b %-d").to_string()).font(ty::SMALL).color(c.ink_faint)),
                    )
                    .child(text(t.merchant.clone()).font(ty::SMALL).color(c.ink).truncate().grow(1.0).min_w(0.0))
                    .child(row().w(120.0).child(text(t.category.clone()).font(ty::SMALL).color(c.ink_soft).truncate()))
                    .child(row().w(88.0).justify_end().child(
                        text(format_minor(t.amount, &t.currency)).font(ty::MONEY_SMALL).color(if t.amount > 0 {
                            c.sage
                        } else {
                            c.ink
                        }),
                    )),
            );
        }
        if n > 40 {
            tl = tl.child(w::small(format!("…and {} more", n - 40), c));
        }
        card = card.child(work.child(tl));
    }
    card
}

pub fn view(s: &App, k: &Kit, c: &Colors, _layer: &mut Vec<El>) -> El {
    let busy = s.ask.pending.is_some();
    let input = TextInput::new(&s.ask.input)
        .label("Ask a question about your money")
        .placeholder("What did I spend on groceries in October vs September?")
        .width(None)
        .on_edit(|s: &mut App| &mut s.ask.input)
        .on_submit(|s: &mut App, _: &mut Tx| {
            let q = s.ask.input.text.clone();
            submit_question(s, &q);
        })
        .build(k)
        .key("ask-input")
        .grow(1.0);
    let ask_btn = Button::new(if busy { "Thinking…" } else { "Ask" })
        .variant(ButtonVariant::Contrast)
        .disabled(busy)
        .on_press(|s: &mut App| {
            let q = s.ask.input.text.clone();
            submit_question(s, &q);
        })
        .build(k)
        .key("ask-go");
    let mut chips = row().key("ask-examples").w_full().gap(8.0).flex_wrap();
    for (i, ex) in EXAMPLES.iter().enumerate() {
        chips = chips.child(
            row()
                .key(format!("ask-ex-{i}"))
                .px(10.0)
                .py(5.0)
                .radius(14.0)
                .border(1.0, c.rule_strong)
                .hover_fill(c.well)
                .focus_ring(2.0, 1.0, c.copper)
                .role("button")
                .focusable(true)
                .label(format!("Ask: {ex}"))
                .on_press(move |s: &mut App| submit_question(s, ex))
                .child(text(ex.to_string()).font(ty::SMALL).color(c.ink_soft)),
        );
    }
    let hero = col()
        .key("ask-hero")
        .w_full()
        .gap(12.0)
        .padding(20.0)
        .radius(14.0)
        .fill(c.card)
        .border(1.0, c.rule)
        .child(text("Ask about your money").font(ty::DISPLAY).color(c.ink))
        .child(w::body("Questions become read-only queries on the ledger on this computer. Every answer shows the query it ran and the transactions it counted.", c))
        .child(row().w_full().gap(10.0).center_y().child(input).child(ask_btn))
        .child(chips)
        .child(model_status(s, k, c));
    let mut page = col().key("ask").w_full().gap(16.0).child(hero);
    if let Some(q) = &s.ask.pending {
        page = page.child(
            w::card(c).key("ask-pending").child(
                row()
                    .gap(10.0)
                    .center_y()
                    .child(rune_kit::Spinner::new().build(k))
                    .child(text(format!("Working on “{q}”…")).font(ty::BODY).color(c.ink_soft)),
            ),
        );
    }
    if let Some(e) = &s.ask.error {
        page = page.child(text(e.clone()).font(ty::BODY).color(c.rose).wrap());
    }
    if !s.ask.history.is_empty() {
        page = page.child(
            row().w_full().justify_between().center_y().child(w::label("Answers", c)).child(
                rune_kit::Switch::new(s.ask.show_work)
                    .label("Show work")
                    .on_toggle(|s: &mut App| s.ask.show_work = !s.ask.show_work)
                    .build(k)
                    .key("ask-show-work"),
            ),
        );
    }
    for (i, a) in s.ask.history.iter().enumerate() {
        page = page.child(answer_card(s, i, a, k, c));
    }
    page
}
