//! Things buttons and menus do that need the shell: file dialogs, the browser, menus, exports.

use std::path::PathBuf;

use rune::{FileDialogOptions, PopupItem, PopupMenu, Tx};

use crate::state::{App, Dialog, Screen, ToastKind, UpdateState};
use crate::worker::Job;

pub fn open_url(s: &mut App, tx: &mut Tx, url: &str) {
    if tx.open_url(url).is_err() {
        tx.copy(url.to_string());
        s.toast(format!("Couldn't open your browser. The link is copied: {url}"), ToastKind::Warning);
    }
}

pub fn pick_import_file(s: &mut App, tx: &mut Tx) {
    let dir = s.settings.last_import_dir.clone().map(PathBuf::from).or_else(crate::paths::downloads);
    let mut opts = FileDialogOptions { title: "Import a bank or card file".into(), ..Default::default() }
        .filter("Bank files", &["csv", "tsv", "txt", "ofx", "qfx", "qif"])
        .filter("All files", &["*"]);
    if let Some(d) = dir {
        opts.directory = Some(d);
    }
    tx.open_file(opts, |s: &mut App, result, _tx: &mut Tx| match result {
        Ok(Some(path)) => start_import(s, path),
        Ok(None) => {}
        Err(e) => s.toast(format!("Couldn't open the file dialog: {e}"), ToastKind::Error),
    });
}

/// Read and sniff a file (worker), then show the wizard.
pub fn start_import(s: &mut App, path: PathBuf) {
    if let Some(dir) = path.parent() {
        s.settings.last_import_dir = Some(dir.to_string_lossy().to_string());
        s.save_settings();
    }
    s.go(Screen::Import);
    s.worker.send(Job::ReadImport { path });
}

pub fn export(_s: &mut App, tx: &mut Tx, json: bool) {
    let (name, ext, label) =
        if json { ("copperwick-export.json", "json", "JSON") } else { ("copperwick-transactions.csv", "csv", "CSV") };
    let opts =
        FileDialogOptions { title: format!("Export {label}"), file_name: Some(name.into()), ..Default::default() }
            .filter(label, &[ext]);
    tx.save_file(opts, move |s: &mut App, result, _tx: &mut Tx| {
        if let Ok(Some(path)) = result {
            let bytes = if json {
                cw_core::export::everything_json(&s.book, &chrono::Utc::now().to_rfc3339()).into_bytes()
            } else {
                cw_core::export::transactions_csv(&s.book).into_bytes()
            };
            s.worker.send(Job::WriteFile { path, bytes, label: format!("export-{ext}") });
        }
    });
}

/// The toolbar's "More" menu (the menu bar's items, for Windows and Linux too).
pub fn more_menu(s: &mut App, tx: &mut Tx) {
    let m = PopupMenu::new()
        .item(PopupItem::new("import", "Import a bank file…"))
        .item(PopupItem::new("export-csv", "Export transactions (CSV)…"))
        .item(PopupItem::new("export-json", "Export everything (JSON)…"))
        .separator()
        .item(PopupItem::new("undo", "Undo").enabled(!s.undo.is_empty()))
        .item(PopupItem::new("redo", "Redo").enabled(!s.redo.is_empty()))
        .item(PopupItem::new("backup", "Back up now"))
        .separator()
        .item(PopupItem::new("settings", "Settings"))
        .item(PopupItem::new("check-updates", "Check for updates…"))
        .item(PopupItem::new("about", "About Copperwick"));
    tx.popup_menu(m, "tb-more", |s: &mut App, picked, tx: &mut Tx| {
        if let Some(id) = picked {
            menu_action(s, id, tx);
        }
    });
}

pub fn menu_action(s: &mut App, id: &str, tx: &mut Tx) {
    match id {
        "import" => pick_import_file(s, tx),
        "export-csv" => export(s, tx, false),
        "export-json" => export(s, tx, true),
        "undo" => s.undo(),
        "redo" => s.redo(),
        "backup" => s.worker.send(Job::Backup { dir: s.paths.backups(), reason: "manual".into() }),
        "check-updates" => {
            s.go(Screen::Settings);
            s.update = UpdateState::Checking;
            s.worker.send(Job::CheckUpdate { url: crate::boot::update_url() });
        }
        "source" => open_url(s, tx, crate::boot::SOURCE_URL),
        "settings" => s.go(Screen::Settings),
        "about" => s.dialog = Some(Dialog::About),
        "ask" => s.go(Screen::Ask),
        _ => {}
    }
}
