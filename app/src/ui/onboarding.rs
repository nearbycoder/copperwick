//! First run and unlocking.

use std::sync::OnceLock;

use cw_core::money::CURRENCIES;
use rune::{Align, El, Tx, col, el, row, text};
use rune_kit::{Button, ButtonVariant, ControlSize, Field, Kit, Select, Switch, TextInput};

use super::widgets as w;
use crate::state::*;
use crate::theme::{Colors, ty};
use crate::worker::Job;

fn use_keychain() -> bool {
    std::env::var("COPPERWICK_KEYSTORE").map(|v| v != "file").unwrap_or(true)
}

pub fn start_sample(s: &mut App) {
    s.welcome.busy = true;
    s.welcome.error = None;
    let opts = cw_core::sample::SampleOptions { today: s.today, months: 18 };
    let mut cs = cw_core::sample::changes(opts);
    let mut book = cw_core::Book::default();
    book.apply_changes(&cs);
    cs.extend(cw_core::sample::finish(&mut book, s.today));
    s.worker.send(Job::Create { paths: s.paths.clone(), passphrase: None, init: cs, use_keychain: use_keychain() });
}

pub fn start_fresh(s: &mut App) {
    let w = &s.welcome;
    let pass = w.passphrase.text.clone();
    if w.use_passphrase {
        if pass.chars().count() < 8 {
            s.welcome.error = Some("Use at least 8 characters for the passphrase.".into());
            return;
        }
        if pass != w.confirm.text {
            s.welcome.error = Some("The two passphrases don't match.".into());
            return;
        }
    }
    s.welcome.busy = true;
    s.welcome.error = None;
    let init = cw_core::defaults::new_book_changes(&s.welcome.currency, &s.today.format("%Y-%m-%d").to_string());
    let passphrase = if s.welcome.use_passphrase { Some(pass) } else { None };
    s.worker.send(Job::Create { paths: s.paths.clone(), passphrase, init, use_keychain: use_keychain() });
}

fn promise(title_s: &str, body_s: &str, c: &Colors) -> El {
    row().gap(12.0).items_start().child(el().mt(6.0).size(7.0, 7.0).radius(4.0).fill(c.copper)).child(
        col()
            .gap(2.0)
            .shrink()
            .child(text(title_s.to_string()).font(ty::BODY_MEDIUM).color(c.ink))
            .child(w::body(body_s, c)),
    )
}

pub fn welcome(s: &App, k: &Kit, c: &Colors, layer: &mut Vec<El>) -> El {
    let wv = &s.welcome;
    let left = col()
        .key("welcome-story")
        .w(370.0)
        .gap(20.0)
        .child(
            row()
                .gap(10.0)
                .center_y()
                .child(super::coin(c, 34.0))
                .child(text("Copperwick").font(ty::DISPLAY).color(c.ink))
                .child(w::pill("MIT · Free", c.sage, c.sage_soft)),
        )
        .child(text("A private ledger that lives on this computer.").font(ty::FIGURE_L).color(c.ink).wrap())
        .child(
            col()
                .gap(14.0)
                .child(promise(
                    "Nothing leaves your machine",
                    "No account, no bank login, no telemetry. Import the files your bank already gives you.",
                    c,
                ))
                .child(promise(
                    "Locked like a vault",
                    "Your ledger is encrypted on disk with SQLCipher AES-256. Add a passphrase if you like.",
                    c,
                ))
                .child(promise(
                    "Answers that show their work",
                    "Ask in plain English; see the read-only query and every matching transaction.",
                    c,
                )),
        );

    let currency_names: Vec<String> = CURRENCIES.iter().map(|c| format!("{} — {}", c.code, c.name)).collect();
    let current = CURRENCIES.iter().find(|c| c.code == wv.currency).map(|c| format!("{} — {}", c.code, c.name));
    let currency = Field::new()
        .label("Main currency")
        .control(
            Select::new("currency", &currency_names)
                .current(current.as_deref())
                .open(s.open_popup.as_deref() == Some("currency"))
                .fill()
                .label("Main currency")
                .on_toggle(|s: &mut App| {
                    s.open_popup =
                        if s.open_popup.as_deref() == Some("currency") { None } else { Some("currency".into()) }
                })
                .on_close(|s: &mut App| s.open_popup = None)
                .on_choose(|s: &mut App, v: &str, _: &mut Tx| {
                    s.welcome.currency = v.split(' ').next().unwrap_or("USD").to_string();
                    s.open_popup = None;
                })
                .build(k, layer),
        )
        .suffix("Reports and budgets use it. Accounts can be in other currencies.")
        .build(k);

    let mut fresh = col()
        .key("start-fresh")
        .w_full()
        .gap(14.0)
        .child(text("Start my own ledger").font(ty::TITLE).color(c.ink))
        .child(currency)
        .child(
            Switch::new(wv.use_passphrase)
                .label("Ask for a passphrase when Copperwick opens")
                .on_toggle(|s: &mut App| s.welcome.use_passphrase = !s.welcome.use_passphrase)
                .build(k)
                .key("passphrase-switch"),
        );
    if wv.use_passphrase {
        fresh = fresh
            .child(
                Field::new()
                    .label("Passphrase")
                    .control(
                        TextInput::new(&wv.passphrase)
                            .label("Passphrase")
                            .placeholder("At least 8 characters")
                            .secure()
                            .width(None)
                            .on_edit(|s: &mut App| &mut s.welcome.passphrase)
                            .build(k)
                            .key("pass-1"),
                    )
                    .build(k),
            )
            .child(
                Field::new()
                    .label("Confirm passphrase")
                    .control(
                        TextInput::new(&wv.confirm)
                            .label("Confirm passphrase")
                            .secure()
                            .width(None)
                            .on_edit(|s: &mut App| &mut s.welcome.confirm)
                            .on_submit(|s: &mut App, _: &mut Tx| start_fresh(s))
                            .build(k)
                            .key("pass-2"),
                    )
                    .suffix("There's no way to recover a forgotten passphrase. Write it down somewhere safe.")
                    .build(k),
            );
    }
    if let Some(e) = &wv.error {
        fresh = fresh.child(
            text(e.clone())
                .key("welcome-error")
                .font(ty::BODY)
                .color(c.rose)
                .wrap()
                .live_region(rune::LiveRegion::Assertive),
        );
    }
    fresh = fresh.child(
        Button::new(if wv.busy { "Setting up…" } else { "Create my ledger" })
            .variant(ButtonVariant::Contrast)
            .disabled(wv.busy)
            .on_press(start_fresh)
            .build(k)
            .key("create-ledger"),
    );

    let sample = col()
        .key("explore-sample")
        .w_full()
        .gap(10.0)
        .padding(18.0)
        .radius(12.0)
        .fill(c.well)
        .child(text("Just looking?").font(ty::TITLE).color(c.ink))
        .child(w::body("Explore eighteen months of a sample household: budgets, reports, bills and questions. You can start your own ledger any time.", c))
        .child(
            Button::new("Explore with sample data")
                .variant(ButtonVariant::Neutral)
                .disabled(wv.busy)
                .on_press(start_sample)
                .build(k)
                .key("start-sample"),
        );

    let right = col()
        .key("welcome-actions")
        .w(396.0)
        .gap(18.0)
        .padding(24.0)
        .radius(16.0)
        .fill(c.card)
        .border(1.0, c.rule)
        .shadow(4.0, 20.0, c.shadow)
        .child(sample)
        .child(fresh);

    col()
        .key("welcome")
        .w_full()
        .h_full()
        .center()
        .fill(c.paper)
        .scroll(rune::ScrollSpec::default())
        .child(row().key("welcome-row").gap(48.0).padding(32.0).items_center().child(left).child(right))
}

fn try_unlock(s: &mut App) {
    if s.unlock.passphrase.text.is_empty() {
        return;
    }
    s.unlock.busy = true;
    s.unlock.error = None;
    s.worker.send(Job::Unlock { paths: s.paths.clone(), passphrase: s.unlock.passphrase.text.clone() });
}

pub fn unlock(s: &App, k: &Kit, c: &Colors) -> El {
    let u = &s.unlock;
    let mut card = col()
        .key("unlock")
        .w(388.0)
        .gap(16.0)
        .padding(28.0)
        .radius(18.0)
        .fill(c.card)
        .border(1.0, c.rule)
        .shadow(6.0, 24.0, c.shadow)
        .items_center()
        .child(vault_dial(c, 92.0))
        .child(text("Your ledger is locked").font(ty::TITLE).color(c.ink))
        .child(w::body("Enter your passphrase to open it. It never leaves this computer.", c).align(Align::Center))
        .child(
            TextInput::new(&u.passphrase)
                .label("Passphrase")
                .placeholder("Passphrase")
                .secure()
                .width(None)
                .invalid(u.error.is_some())
                .on_edit(|s: &mut App| &mut s.unlock.passphrase)
                .on_submit(|s: &mut App, _: &mut Tx| try_unlock(s))
                .build(k)
                .key("unlock-input"),
        );
    if let Some(e) = &u.error {
        card = card.child(
            text(e.clone())
                .key("unlock-error")
                .font(ty::BODY)
                .color(c.rose)
                .wrap()
                .live_region(rune::LiveRegion::Assertive),
        );
    }
    card = card
        .child(
            Button::new(if u.busy { "Unlocking…" } else { "Unlock" })
                .variant(ButtonVariant::Contrast)
                .disabled(u.busy)
                .on_press(try_unlock)
                .build(k)
                .key("unlock-button")
                .w_full(),
        )
        .child(w::small("SQLCipher AES-256 · Argon2id · stored only on this computer", c).align(Align::Center));
    col().key("unlock-screen").w_full().h_full().center().fill(c.paper).child(card)
}

/// The vault door: rim, bolts and dial.
pub fn vault_dial(c: &Colors, size: f32) -> El {
    let rim = c.copper;
    let rim_inner = c.copper.mix(c.gold, 0.25);
    let face = c.well;
    let bolt = c.ink_faint;
    let tick = c.ink_soft;
    rune::canvas_with(move |[w, h], _| {
        let cx = w / 2.0;
        let cy = h / 2.0;
        let r = w.min(h) / 2.0 - 2.0;
        static UNIT48: OnceLock<[[f32; 2]; 48]> = OnceLock::new();
        let unit = UNIT48.get_or_init(|| {
            std::array::from_fn(|i| {
                let (s, c) = (i as f32 / 48.0 * std::f32::consts::TAU).sin_cos();
                [c, s]
            })
        });
        let circle = |rr: f32, x: f32, y: f32| -> Vec<[f32; 2]> {
            unit.iter().map(|&[ux, uy]| [x + ux * rr, y + uy * rr]).collect()
        };
        let mut shape = rune::Shape::new()
            .fill(circle(r, cx, cy), rim)
            .fill(circle(r * 0.90, cx, cy), rim_inner)
            .fill(circle(r * 0.84, cx, cy), face);
        for i in 0..8 {
            let a = i as f32 / 8.0 * std::f32::consts::TAU;
            shape = shape.fill(circle(r * 0.055, cx + a.cos() * r * 0.71, cy + a.sin() * r * 0.71), bolt);
        }
        shape = shape.fill(circle(r * 0.37, cx, cy), rim).fill(circle(r * 0.29, cx, cy), face);
        for i in 0..12 {
            let a = i as f32 / 12.0 * std::f32::consts::TAU;
            shape = shape.stroke(
                vec![
                    [cx + a.cos() * r * 0.30, cy + a.sin() * r * 0.30],
                    [cx + a.cos() * r * 0.35, cy + a.sin() * r * 0.35],
                ],
                1.2,
                tick,
            );
        }
        shape.stroke(vec![[cx, cy], [cx + r * 0.18, cy - r * 0.18]], 2.0, rim).fill(circle(r * 0.06, cx, cy), rim)
    })
    .key("vault")
    .size(size, size)
    .a11y_hidden()
}

pub fn failed(msg: &str, k: &Kit, c: &Colors) -> El {
    let card = col()
        .w(440.0)
        .gap(14.0)
        .padding(28.0)
        .radius(18.0)
        .fill(c.card)
        .border(1.0, c.rule)
        .shadow(6.0, 24.0, c.shadow)
        .items_center()
        .child(vault_dial(c, 72.0))
        .child(text("Copperwick couldn't open your ledger").font(ty::TITLE).color(c.ink).align(Align::Center))
        .child(w::body(msg.to_string(), c).align(Align::Center))
        .child(
            w::small("Your data hasn't been changed. Backups are in the backups folder next to the ledger.", c)
                .wrap()
                .align(Align::Center),
        )
        .child(
            Button::new("Quit")
                .variant(ButtonVariant::Neutral)
                .control_size(ControlSize::Small)
                .on_press(|_: &mut App, tx: &mut Tx| tx.quit())
                .build(k),
        );
    col().key("failed").w_full().h_full().center().padding(40.0).fill(c.paper).child(card)
}
