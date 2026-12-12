//! Copperwick: a private, local-first budget with on-device AI.

#![forbid(unsafe_code)]
#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

mod actions;
mod boot;
mod keystore;
mod paths;
mod replies;
mod scenes;
mod settings;
mod state;
mod theme;
mod tray;
mod ui;
mod worker;

#[cfg(test)]
mod tests;

use std::sync::{Arc, OnceLock};

use rune::{AppSpec, Chord, Chrome, KeyEvent, MenuItem, Tx};

use crate::state::{App, Screen};

pub const APP_ID: &str = "io.github.nearbycoder.Copperwick";

fn headless_args() -> bool {
    std::env::args().any(|a| {
        matches!(
            a.as_str(),
            "--snap"
                | "--tree"
                | "--script"
                | "--list-scenes"
                | "--trace"
                | "--strip"
                | "--video"
                | "--html"
                | "--desktop"
                | "--out"
        )
    })
}

type ShortcutAction = fn(&mut App, &mut Tx);

struct Shortcuts {
    global: [(Chord, ShortcutAction); 12],
    undo: Chord,
    redo_win: Chord,
}

fn shortcuts() -> &'static Shortcuts {
    static CACHE: OnceLock<Shortcuts> = OnceLock::new();
    CACHE.get_or_init(|| {
        let p = |s: &str| Chord::parse(s).expect("valid chord");
        Shortcuts {
            global: [
                (p("mod+k"), |s, _| s.go(Screen::Ask)),
                (p("mod+i"), |s, tx| actions::pick_import_file(s, tx)),
                (p("mod+f"), |s, tx| {
                    s.go(Screen::Transactions);
                    tx.focus("txn-search", true);
                }),
                (p("mod+1"), |s, _| s.go(Screen::Overview)),
                (p("mod+2"), |s, _| s.go(Screen::Transactions)),
                (p("mod+3"), |s, _| s.go(Screen::Budget)),
                (p("mod+4"), |s, _| s.go(Screen::Reports)),
                (p("mod+5"), |s, _| s.go(Screen::Accounts)),
                (p("mod+,"), |s, _| s.go(Screen::Settings)),
                (p("mod+shift+z"), |s, _| s.redo()),
                (p("mod+e"), |s, tx| actions::export(s, tx, false)),
                (p("mod+n"), |s, _| ui::transactions::new_transaction(s)),
            ],
            undo: p("mod+z"),
            redo_win: p("ctrl+y"),
        }
    })
}

fn on_key(s: &mut App, ev: &KeyEvent, tx: &mut Tx) -> bool {
    if s.phase != state::Phase::Ready {
        return false;
    }
    if rune_kit::shell::is_sidebar_toggle(ev) {
        s.sidebar.toggle();
        return true;
    }
    let sc = shortcuts();
    for (c, f) in &sc.global {
        if c.matches_tx(ev, tx) {
            f(s, tx);
            return true;
        }
    }
    // Undo/redo when no text field has focus (fields keep their own undo).
    if !tx.text_focused() {
        if sc.undo.matches_tx(ev, tx) {
            s.undo();
            return true;
        }
        if sc.redo_win.matches_tx(ev, tx) && !cfg!(target_os = "macos") {
            s.redo();
            return true;
        }
    }
    false
}

fn poll(s: &mut App, t: f64, tx: &mut Tx) -> bool {
    s.clock = t;
    let mut changed = replies::drain(s, tx);
    if boot::live_clock(s) {
        // A session left open for days (the tray keeps it running) moves on with the date.
        changed |= s.tick_clock(chrono::Utc::now(), boot::today());
        tx.wake_at(t + boot::secs_to_midnight());
    }
    let before = s.toasts.len();
    s.toasts.retain(|x| x.until > t);
    if s.toasts.len() != before {
        changed = true;
    }
    if let Some(next) = s.toasts.iter().map(|x| x.until).reduce(f64::min) {
        tx.wake_at(next);
    }
    changed
}

fn menus() -> Vec<MenuItem<App>> {
    let item = |title: &str, id: &str, key: Option<&str>| {
        let id_owned = id.to_string();
        let mut m =
            MenuItem::with_action(title, move |s: &mut App, tx: &mut Tx| actions::menu_action(s, &id_owned, tx))
                .id(id.to_string());
        if let Some(k) = key {
            m = m.key_equivalent(k.parse().expect("shortcut"));
        }
        m
    };
    vec![
        MenuItem::about("About Copperwick", |s: &mut App, _| s.dialog = Some(state::Dialog::About)).id("about"),
        item("Import Bank File…", "import", Some("cmd+i")).menu("File"),
        item("Export Transactions (CSV)…", "export-csv", Some("cmd+e")).menu("File"),
        item("Export Everything (JSON)…", "export-json", None).menu("File"),
        item("Back Up Now", "backup", None).menu("File"),
        item("Ask a Question", "ask", Some("cmd+k")).menu("View"),
        item("Check for Updates…", "check-updates", None).menu("Help"),
        item("View Source on GitHub…", "source", None).menu("Help"),
    ]
}

/// The configured app, shared by `main` and the UI tests.
pub fn build_app(init: impl FnOnce() -> App + 'static) -> rune::App<App> {
    let spec = AppSpec {
        scenes: scenes::SCENES,
        poll: Some(poll),
        on_key: Some(on_key),
        min_size: Some((900.0, 620.0)),
        ..AppSpec::new("Copperwick", (1280.0, 820.0), boot::placeholder, ui::view)
    };
    let mut app = rune::App::new(spec)
        .init(init)
        .chrome(Chrome { full_size_content: true, traffic_lights: Some((16.0, 25.0)), drag_regions: true })
        .on_open_files(|s: &mut App, paths: &[std::path::PathBuf], _tx: &mut Tx| boot::open_files(s, paths))
        .on_popup_menu(ui::dialogs::popup_fallback)
        .standard_menus();
    for m in menus() {
        app = app.menu_item(m);
    }
    app
}

fn main() {
    let headless = headless_args();
    if !headless {
        rune::prewarm_gpu();
        // Windows and Linux: a second launch (e.g. opening a bank file) hands its arguments to
        // the running app and exits.
        if !rune::single_instance(APP_ID) {
            return;
        }
        let _ = rune_notify::register(&rune_notify::Identity::new(APP_ID, "Copperwick"));
    }
    theme::register_fonts();
    #[allow(clippy::arc_with_non_send_sync)]
    let worker = Arc::new(if headless { worker::Worker::inline() } else { worker::Worker::threaded() });
    let w = worker.clone();
    let mut app = build_app(move || boot::init(w, headless));
    let handle = app.handle();
    worker.set_waker(Arc::new({
        let h = handle.clone();
        move || h.wake()
    }));
    if cfg!(target_os = "macos") {
        // Closing the window keeps the app (Dock and menu bar), as Mac apps do.
        app = app.keep_running();
    }
    app = app.on_ready(move |_w| {
        let h = handle.clone();
        handle.update(move |s: &mut App, tx: &mut Tx| {
            if s.settings.tray && s.tray.is_none() {
                s.tray = tray::start(h.clone());
            }
            boot::start(s, tx);
        });
    });
    app.run();
}
