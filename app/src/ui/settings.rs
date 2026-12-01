//! Settings: about & updates, appearance, the on-device model, security, backups, currencies,
//! export and privacy.

use chrono::NaiveDate;
use cw_core::keys::{KeyInfo, KeyMode};
use cw_core::{Command, format_minor};
use rune::{El, TextEdit, Tx, col, el, row, text};
use rune_kit::{Button, ButtonVariant, ControlSize, Field, Kit, SegmentedControl, Switch, TextInput};

use super::dialogs::{buttons, close, error_line};
use super::widgets as w;
use crate::settings::Appearance;
use crate::state::*;
use crate::theme::{Colors, ty};
use crate::worker::Job;

fn section(key: &str, title: &str, c: &Colors) -> El {
    w::card(c).key(key.to_string()).child(text(title.to_string()).font(ty::TITLE).color(c.ink))
}

fn setting_row(title: &str, detail: &str, control: El, c: &Colors) -> El {
    row()
        .w_full()
        .py(6.0)
        .gap(16.0)
        .center_y()
        .justify_between()
        .child(
            col()
                .gap(2.0)
                .shrink()
                .child(text(title.to_string()).font(ty::BODY_MEDIUM).color(c.ink))
                .child(w::small(detail.to_string(), c).wrap()),
        )
        .child(control)
}

fn about_section(s: &App, k: &Kit, c: &Colors) -> El {
    let update_status = match &s.update {
        UpdateState::Idle => format!("Version {} · not checked yet.", env!("CARGO_PKG_VERSION")),
        UpdateState::Checking => "Checking for updates…".into(),
        UpdateState::UpToDate => format!("You have the latest version ({}).", env!("CARGO_PKG_VERSION")),
        UpdateState::Available(m) => format!(
            "Copperwick {} is available{}.",
            m.version,
            if m.notes.is_empty() { String::new() } else { format!(": {}", m.notes) }
        ),
        UpdateState::Failed(e) => format!("Couldn't check for updates: {e}"),
    };
    let mut sec = section("set-about", "About", c)
        .child(
            row()
                .w_full()
                .flex_wrap()
                .justify_between()
                .center_y()
                .gap(12.0)
                .child(
                    row()
                        .gap(10.0)
                        .center_y()
                        .child(super::coin(c, 26.0))
                        .child(
                            col()
                                .gap(2.0)
                                .child(
                                    row()
                                        .gap(8.0)
                                        .center_y()
                                        .child(
                                            text(format!("Copperwick {}", env!("CARGO_PKG_VERSION")))
                                                .font(ty::BODY_MEDIUM)
                                                .color(c.ink),
                                        )
                                        .child(w::pill("Free and open source (MIT)", c.sage, c.sage_soft)),
                                )
                                .child(w::small("No account, no subscription, no telemetry.", c)),
                        ),
                )
                .child(
                    row()
                        .gap(8.0)
                        .center_y()
                        .child(
                            Button::new("View source")
                                .variant(ButtonVariant::Neutral)
                                .control_size(ControlSize::Small)
                                .on_press_tx(|s: &mut App, tx: &mut Tx| {
                                    crate::actions::open_url(s, tx, crate::boot::SOURCE_URL);
                                })
                                .build(k)
                                .key("set-source"),
                        )
                        .child(
                            Button::new("Report a bug")
                                .variant(ButtonVariant::Ghost)
                                .control_size(ControlSize::Small)
                                .on_press_tx(|s: &mut App, tx: &mut Tx| {
                                    crate::actions::open_url(s, tx, crate::boot::ISSUES_URL);
                                })
                                .build(k)
                                .key("set-issues"),
                        ),
                ),
        )
        .child(el().w_full().h(1.0).fill(c.rule))
        .child(setting_row(
            "Check for updates",
            "One small request to GitHub when Copperwick opens, for a signed list of the latest version. No data about you or your money is sent. Turn off to make Copperwick fully silent.",
            Switch::new(s.settings.check_updates)
                .label("Check for updates")
                .hide_label()
                .on_toggle(|s: &mut App| {
                    s.settings.check_updates = !s.settings.check_updates;
                    s.save_settings();
                })
                .build(k),
            c,
        ))
        .child(
            row()
                .w_full()
                .justify_between()
                .center_y()
                .gap(10.0)
                .child(w::small(update_status, c).wrap().shrink())
                .child(
                    row()
                        .gap(8.0)
                        .center_y()
                        .child(
                            Button::new("Check now")
                                .variant(ButtonVariant::Ghost)
                                .control_size(ControlSize::Small)
                                .on_press(|s: &mut App| {
                                    s.update = UpdateState::Checking;
                                    s.worker.send(Job::CheckUpdate { url: crate::boot::update_url() });
                                })
                                .build(k)
                                .key("check-updates"),
                        ),
                ),
        );
    if let UpdateState::Available(m) = &s.update {
        let url = if m.download_page.is_empty() {
            "https://nearbycoder.github.io/copperwick-site/download/".to_string()
        } else {
            m.download_page.clone()
        };
        sec = sec.child(
            Button::new("Get the update")
                .variant(ButtonVariant::Contrast)
                .control_size(ControlSize::Small)
                .on_press_tx(move |s: &mut App, tx: &mut Tx| crate::actions::open_url(s, tx, &url))
                .build(k)
                .key("get-update"),
        );
    }
    sec
}

fn ai_section(s: &App, k: &Kit, c: &Colors) -> El {
    let ram = cw_llm::total_ram();
    let chosen = crate::boot::chosen_model(&s.paths, &s.settings);
    let recommended = cw_llm::recommended(ram);
    let mut sec = section("set-ai", "On-device AI", c)
        .child(w::body("Categorizing runs on this computer with no download. For freer plain-English questions, Copperwick can download an open model once (from Hugging Face, checksum-verified) and run it locally. Your questions and data never leave this computer.", c));
    for m in cw_llm::available(ram) {
        let installed = cw_llm::is_installed(&s.paths.models(), m);
        let is_chosen = m.id == chosen.id;
        let id = m.id;
        let mut right = row().gap(8.0).center_y();
        if installed {
            right = right.child(w::pill("Installed", c.sage, c.sage_soft));
            if !is_chosen {
                right = right.child(
                    Button::new("Use")
                        .variant(ButtonVariant::Neutral)
                        .control_size(ControlSize::Small)
                        .on_press(move |s: &mut App| {
                            s.settings.model = Some(id.to_string());
                            s.save_settings();
                            s.ai = AiStatus::Loading;
                            if let Some(spec) = cw_llm::spec(id) {
                                s.worker.send(Job::LoadModel {
                                    path: cw_llm::model_path(&s.paths.models(), spec),
                                    gpu: s.settings.use_gpu,
                                });
                            }
                        })
                        .build(k),
                );
            }
            right = right.child(
                Button::new("Remove")
                    .variant(ButtonVariant::Ghost)
                    .control_size(ControlSize::Small)
                    .on_press(move |s: &mut App| {
                        if let Some(spec) = cw_llm::spec(id) {
                            cw_llm::remove(&s.paths.models(), spec);
                            if crate::boot::chosen_model(&s.paths, &s.settings).id == id {
                                s.ai = AiStatus::Missing;
                            }
                            s.toast(format!("Removed {}", spec.name), ToastKind::Info);
                        }
                    })
                    .build(k)
                    .key(format!("rm-model-{id}")),
            );
        } else {
            right = right.child(
                Button::new("Download")
                    .variant(ButtonVariant::Neutral)
                    .control_size(ControlSize::Small)
                    .disabled(matches!(s.ai, AiStatus::Downloading { .. }))
                    .on_press(move |s: &mut App| {
                        s.settings.model = Some(id.to_string());
                        s.save_settings();
                        super::ask::start_download(s);
                    })
                    .build(k)
                    .key(format!("dl-model-{id}")),
            );
        }
        sec = sec.child(w::ledger_line(
            col()
                .gap(2.0)
                .child(
                    row().gap(8.0).center_y().child(text(m.name.to_string()).font(ty::BODY_MEDIUM).color(c.ink)).child(
                        if m.id == recommended.id {
                            w::pill("Recommended for this computer", c.copper, c.copper_soft)
                        } else {
                            el()
                        },
                    ),
                )
                .child(w::small(
                    format!(
                        "{} parameters · {} download · {} license{}",
                        m.params,
                        m.size_label(),
                        m.license,
                        if is_chosen { " · selected" } else { "" }
                    ),
                    c,
                )),
            right,
            c,
        ));
    }
    let status = match &s.ai {
        AiStatus::Ready(d) => format!("Ready: {d}."),
        AiStatus::Loading => "Loading…".into(),
        AiStatus::Downloading { done, total, verifying, .. } => {
            if *verifying {
                "Verifying the checksum…".into()
            } else {
                format!("Downloading: {:.0}%", *done as f64 * 100.0 / (*total).max(1) as f64)
            }
        }
        AiStatus::Missing => "Not downloaded. The built-in parser answers common questions.".into(),
        AiStatus::Failed(e) => format!("Problem: {e}"),
    };
    sec = sec.child(w::small(status, c));
    if matches!(s.ai, AiStatus::Downloading { .. }) {
        sec = sec.child(
            Button::new("Cancel download")
                .variant(ButtonVariant::Ghost)
                .control_size(ControlSize::Small)
                .on_press(|s: &mut App| s.worker.cancel_download.store(true, std::sync::atomic::Ordering::SeqCst))
                .build(k)
                .key("cancel-dl"),
        );
    }
    sec.child(setting_row(
        "Use the graphics card",
        if cfg!(target_os = "macos") {
            "Metal on Apple silicon. Turn off to use only the CPU."
        } else {
            "Vulkan when your graphics driver supports it, otherwise the CPU."
        },
        Switch::new(s.settings.use_gpu)
            .label("Use the graphics card")
            .hide_label()
            .on_toggle(|s: &mut App| {
                s.settings.use_gpu = !s.settings.use_gpu;
                s.save_settings();
                s.toast("Takes effect the next time Copperwick opens.", ToastKind::Info);
            })
            .build(k),
        c,
    ))
    .child(setting_row(
        "Use a model file you already have",
        "For computers without internet: pick a copy of one of the files above; it's checked against its checksum.",
        Button::new("Choose file…")
            .variant(ButtonVariant::Neutral)
            .control_size(ControlSize::Small)
            .on_press_tx(|_: &mut App, tx: &mut Tx| {
                let opts = rune::FileDialogOptions { title: "Choose a model file".into(), ..Default::default() }
                    .filter("GGUF model", &["gguf"]);
                tx.open_file(opts, |s: &mut App, r, _: &mut Tx| {
                    if let Ok(Some(p)) = r {
                        s.ai = AiStatus::Downloading { done: 0, total: 1, rate: 0.0, verifying: true };
                        s.worker.send(Job::ImportModel { src: p, dir: s.paths.models() });
                    }
                });
            })
            .build(k)
            .key("import-model"),
        c,
    ))
}

fn security_section(s: &App, k: &Kit, c: &Colors) -> El {
    let mode = KeyInfo::read(&s.paths.keyinfo()).map(|i| i.mode);
    let desc = match mode {
        Some(KeyMode::Passphrase) => {
            "Encrypted with your passphrase (Argon2id + AES-256). You'll enter it each time Copperwick opens."
        }
        Some(KeyMode::Keychain) => {
            "Encrypted (AES-256). The key is in your system keychain, so anyone signed in as you can open it. Add a passphrase for more protection."
        }
        Some(KeyMode::KeyFile) => {
            "Encrypted (AES-256). The key is in a private file next to the ledger. Add a passphrase for more protection."
        }
        None => "Encrypted (AES-256).",
    };
    let has = mode == Some(KeyMode::Passphrase);
    section("set-security", "Security", c).child(w::body(desc, c)).child(
        row()
            .gap(10.0)
            .child(
                Button::new(if has { "Change passphrase" } else { "Add a passphrase" })
                    .variant(ButtonVariant::Neutral)
                    .control_size(ControlSize::Small)
                    .on_press(|s: &mut App| {
                        s.dialog = Some(Dialog::Passphrase(PassForm::default()));
                    })
                    .build(k)
                    .key("set-passphrase"),
            )
            .child(if has {
                Button::new("Remove passphrase")
                    .variant(ButtonVariant::Ghost)
                    .control_size(ControlSize::Small)
                    .on_press(|s: &mut App| {
                        s.dialog = Some(Dialog::Passphrase(PassForm { remove: true, ..Default::default() }));
                    })
                    .build(k)
                    .key("remove-passphrase")
            } else {
                el()
            }),
    )
}

fn backups_section(s: &App, k: &Kit, c: &Colors) -> El {
    let mut sec = section("set-backups", "Backups", c)
        .child(setting_row(
            "Back up every day",
            "An encrypted copy of your ledger, kept on this computer. The newest ten and one a month for six months are kept.",
            Switch::new(s.settings.daily_backup).label("Back up every day").hide_label().on_toggle(|s: &mut App| {
                s.settings.daily_backup = !s.settings.daily_backup;
                s.save_settings();
            }).build(k),
            c,
        ))
        .child(row().gap(10.0).child(Button::new("Back up now").variant(ButtonVariant::Neutral).control_size(ControlSize::Small).on_press(|s: &mut App| s.worker.send(Job::Backup { dir: s.paths.backups(), reason: "manual".into() })).build(k).key("backup-now")).child(
            Button::new("Show folder").variant(ButtonVariant::Ghost).control_size(ControlSize::Small).on_press_tx(|s: &mut App, tx: &mut Tx| {
                let _ = std::fs::create_dir_all(s.paths.backups());
                let _ = tx.open_path(s.paths.backups());
            }).build(k),
        ));
    for b in s.backups.iter().take(8) {
        let p = b.path.clone();
        sec = sec.child(w::ledger_line(
            col()
                .gap(2.0)
                .child(text(b.taken.format("%b %-d, %Y at %H:%M").to_string()).font(ty::BODY).color(c.ink))
                .child(w::small(format!("{} · {:.1} MB", b.reason, b.bytes as f64 / 1e6), c)),
            Button::new("Restore")
                .variant(ButtonVariant::Ghost)
                .control_size(ControlSize::Small)
                .on_press(move |s: &mut App| {
                    s.dialog = Some(Dialog::Confirm(Confirm::Restore(p.clone())));
                })
                .build(k),
            c,
        ));
    }
    sec
}

fn currency_section(s: &App, k: &Kit, c: &Colors) -> El {
    let base = s.currency().to_string();
    let mut foreign: Vec<String> = s.book.accounts.iter().map(|a| a.currency.clone()).filter(|x| *x != base).collect();
    foreign.sort();
    foreign.dedup();
    let mut sec = section("set-currency", "Currencies", c).child(w::body(format!("Reports and budgets are in {base}. Copperwick works offline, so exchange rates are yours to enter: it uses the latest rate on or before each transaction."), c));
    for cur in foreign {
        let latest = s.book.rates.iter().filter(|r| r.currency == cur).max_by_key(|r| r.date).cloned();
        let cur2 = cur.clone();
        let today = s.today;
        sec = sec.child(w::ledger_line(
            col().gap(2.0).child(text(cur.clone()).font(ty::BODY_MEDIUM).color(c.ink)).child(w::small(
                match &latest {
                    Some(r) => format!("1 {cur} = {:.4} {base} since {}", r.rate, r.date.format("%b %-d, %Y")),
                    None => "No rate yet: transactions in this currency are left out of totals.".into(),
                },
                c,
            )),
            Button::new("Set rate")
                .variant(ButtonVariant::Neutral)
                .control_size(ControlSize::Small)
                .on_press(move |s: &mut App| {
                    s.dialog = Some(Dialog::Rate(RateForm {
                        currency: cur2.clone(),
                        date: TextEdit::new(today.format("%Y-%m-%d").to_string()),
                        rate: TextEdit::new(""),
                        error: None,
                    }));
                })
                .build(k)
                .key(format!("rate-{cur}")),
            c,
        ));
    }
    sec
}

pub fn view(s: &App, k: &Kit, c: &Colors, _layer: &mut Vec<El>) -> El {
    let appearance = SegmentedControl::new(
        &["System", "Light", "Dark"],
        Some(match s.settings.appearance {
            Appearance::System => 0,
            Appearance::Light => 1,
            Appearance::Dark => 2,
        }),
    )
    .label("Appearance")
    .on_pick(|s: &mut App, i: usize, tx: &mut Tx| {
        s.settings.appearance = match i {
            1 => Appearance::Light,
            2 => Appearance::Dark,
            _ => Appearance::System,
        };
        tx.set_color_scheme(match s.settings.appearance {
            Appearance::Light => rune::ColorScheme::Light,
            Appearance::Dark => rune::ColorScheme::Dark,
            Appearance::System => rune::ColorScheme::System,
        });
        s.save_settings();
    })
    .build(k);
    let general = section("set-general", "General", c)
        .child(setting_row("Appearance", "Follow the system, or always light or dark.", appearance, c))
        .child(setting_row(
            "Notifications",
            "Bills due tomorrow and finished imports.",
            Switch::new(s.settings.notifications)
                .label("Notifications")
                .hide_label()
                .on_toggle(|s: &mut App| {
                    s.settings.notifications = !s.settings.notifications;
                    s.save_settings();
                })
                .build(k),
            c,
        ));
    let export = section("set-export", "Your data", c)
        .child(w::body(
            "Export at any time. CSV opens in any spreadsheet; JSON holds everything, for moving to another app.",
            c,
        ))
        .child(
            row()
                .gap(10.0)
                .child(
                    Button::new("Export transactions (CSV)")
                        .variant(ButtonVariant::Neutral)
                        .control_size(ControlSize::Small)
                        .on_press_tx(|s: &mut App, tx: &mut Tx| crate::actions::export(s, tx, false))
                        .build(k)
                        .key("export-csv"),
                )
                .child(
                    Button::new("Export everything (JSON)")
                        .variant(ButtonVariant::Neutral)
                        .control_size(ControlSize::Small)
                        .on_press_tx(|s: &mut App, tx: &mut Tx| crate::actions::export(s, tx, true))
                        .build(k)
                        .key("export-json"),
                ),
        )
        .child(w::small(format!("Data folder: {}", s.paths.root.display()), c).wrap());
    let privacy = section("set-privacy", "Privacy", c).child(w::body(
        "Copperwick has no account, no analytics and no telemetry. Your ledger, your questions and your files stay on this computer. The only network requests are the optional update check above and the one-time model download, both to GitHub or Hugging Face, carrying nothing about you.",
        c,
    ));
    col()
        .key("settings")
        .w_full()
        .gap(16.0)
        .child(about_section(s, k, c))
        .child(general)
        .child(ai_section(s, k, c))
        .child(security_section(s, k, c))
        .child(backups_section(s, k, c))
        .child(currency_section(s, k, c))
        .child(export)
        .child(privacy)
}

fn rate_edit(s: &mut App, which: u8) -> &mut TextEdit {
    match &mut s.dialog {
        Some(Dialog::Rate(f)) => {
            if which == 0 {
                &mut f.date
            } else {
                &mut f.rate
            }
        }
        Some(Dialog::Passphrase(f)) => match which {
            2 => &mut f.current,
            3 => &mut f.new,
            _ => &mut f.confirm,
        },
        _ => &mut s.ask.input,
    }
}

fn save_rate(s: &mut App) {
    let Some(Dialog::Rate(f)) = &s.dialog else { return };
    let f = f.clone();
    let date = NaiveDate::parse_from_str(f.date.text.trim(), "%Y-%m-%d");
    let rate: Result<f64, _> = f.rate.text.trim().replace(',', ".").parse();
    match (date, rate) {
        (Ok(date), Ok(rate)) if rate > 0.0 => {
            if s.exec(Command::SetRate { currency: f.currency.clone(), date, rate }) {
                close(s);
                s.toast(format!("Rate saved; {} amounts updated.", f.currency), ToastKind::Success);
            }
        }
        _ => {
            if let Some(Dialog::Rate(f)) = &mut s.dialog {
                f.error = Some("Use a date like 2026-11-01 and a rate like 1.08.".into());
            }
        }
    }
}

pub fn rate_form(_s: &App, f: &RateForm, k: &Kit, c: &Colors) -> El {
    let mut form = col()
        .w_full()
        .gap(12.0)
        .child(
            Field::new()
                .label("From")
                .control(
                    TextInput::new(&f.date).label("Date").width(None).on_edit(|s: &mut App| rate_edit(s, 0)).build(k),
                )
                .build(k),
        )
        .child(
            Field::new()
                .label("Rate")
                .control(
                    TextInput::new(&f.rate)
                        .label("Rate")
                        .placeholder("1.0800")
                        .width(None)
                        .on_edit(|s: &mut App| rate_edit(s, 1))
                        .on_submit(|s: &mut App, _: &mut Tx| save_rate(s))
                        .build(k)
                        .key("rate-value"),
                )
                .build(k),
        );
    if let Some(e) = error_line(&f.error, c) {
        form = form.child(e);
    }
    form.child(buttons(vec![
        Button::new("Cancel").variant(ButtonVariant::Ghost).on_press(close).build(k),
        Button::new("Save").variant(ButtonVariant::Contrast).on_press(save_rate).build(k).key("rate-save"),
    ]))
}

fn save_passphrase(s: &mut App) {
    let Some(Dialog::Passphrase(f)) = &s.dialog else { return };
    let f = f.clone();
    let info = KeyInfo::read(&s.paths.keyinfo());
    let err = |s: &mut App, m: &str| {
        if let Some(Dialog::Passphrase(f)) = &mut s.dialog {
            f.error = Some(m.into());
        }
    };
    // With a passphrase in place, prove you know it first.
    if let Some(i) = &info
        && i.mode == KeyMode::Passphrase
    {
        let ok = i
            .kdf
            .as_ref()
            .and_then(|kdf| cw_core::DbKey::from_passphrase(&f.current.text, kdf).ok())
            .map(|k| Some(cw_core::keys::key_check(&k)) == i.check)
            .unwrap_or(false);
        if !ok {
            return err(s, "The current passphrase isn't right.");
        }
    }
    let new = if f.remove {
        None
    } else {
        if f.new.text.chars().count() < 8 {
            return err(s, "Use at least 8 characters.");
        }
        if f.new.text != f.confirm.text {
            return err(s, "The new passphrases don't match.");
        }
        Some(f.new.text.clone())
    };
    if let Some(Dialog::Passphrase(f)) = &mut s.dialog {
        f.busy = true;
        f.error = None;
    }
    let use_keychain = std::env::var("COPPERWICK_KEYSTORE").map(|v| v != "file").unwrap_or(true);
    s.worker.send(Job::ChangePassphrase { paths: s.paths.clone(), new, use_keychain });
}

pub fn passphrase_form(s: &App, f: &PassForm, k: &Kit, c: &Colors) -> El {
    let has = KeyInfo::read(&s.paths.keyinfo()).is_some_and(|i| i.mode == KeyMode::Passphrase);
    let mut form = col().w_full().gap(12.0);
    if has {
        form = form.child(
            Field::new()
                .label("Current passphrase")
                .control(
                    TextInput::new(&f.current)
                        .label("Current passphrase")
                        .secure()
                        .width(None)
                        .on_edit(|s: &mut App| rate_edit(s, 2))
                        .build(k)
                        .key("pass-current"),
                )
                .build(k),
        );
    }
    if f.remove {
        form = form.child(w::body(
            "Copperwick will keep the ledger encrypted with a random key stored in your system keychain instead.",
            c,
        ));
    } else {
        form = form
            .child(
                Field::new()
                    .label("New passphrase")
                    .control(
                        TextInput::new(&f.new)
                            .label("New passphrase")
                            .secure()
                            .width(None)
                            .on_edit(|s: &mut App| rate_edit(s, 3))
                            .build(k)
                            .key("pass-new"),
                    )
                    .build(k),
            )
            .child(
                Field::new()
                    .label("Confirm")
                    .control(
                        TextInput::new(&f.confirm)
                            .label("Confirm passphrase")
                            .secure()
                            .width(None)
                            .on_edit(|s: &mut App| rate_edit(s, 4))
                            .on_submit(|s: &mut App, _: &mut Tx| save_passphrase(s))
                            .build(k)
                            .key("pass-confirm"),
                    )
                    .suffix("There's no way to recover a forgotten passphrase.")
                    .build(k),
            );
    }
    if let Some(e) = error_line(&f.error, c) {
        form = form.child(e);
    }
    form.child(buttons(vec![
        Button::new("Cancel").variant(ButtonVariant::Ghost).on_press(close).build(k),
        Button::new(if f.busy {
            "Re-encrypting…"
        } else if f.remove {
            "Remove passphrase"
        } else {
            "Save passphrase"
        })
        .variant(ButtonVariant::Contrast)
        .disabled(f.busy)
        .on_press(save_passphrase)
        .build(k)
        .key("pass-save"),
    ]))
}

#[allow(dead_code)]
fn money(s: &App, v: i64) -> String {
    format_minor(v, s.currency())
}
