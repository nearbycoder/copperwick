//! UI tests: the real app, driven headlessly through Rune's runtime — real view, real handlers,
//! a real encrypted ledger in a temporary folder, the worker running inline.

use std::sync::Arc;

use rune::{Env, Key, KeyEvent, Mods, Runtime};

use crate::paths::Paths;
use crate::state::*;
use crate::worker::Worker;

const SIZE: (f32, f32) = (1280.0, 820.0);

struct Harness {
    rt: Runtime<App>,
    _dir: tempfile::TempDir,
}

fn harness_at(dir: tempfile::TempDir, scene: fn(&mut App)) -> Harness {
    let paths = Paths::at(dir.path().join("data"));
    let worker = Arc::new(Worker::inline());
    let app = crate::build_app(move || {
        let mut s = crate::boot::init_at(worker, true, paths);
        scene(&mut s);
        s
    });
    let mut rt = app.headless_runtime(SIZE, Env::new(false, 1.0));
    rt.frame(0.0);
    let mut h = Harness { rt, _dir: dir };
    h.settle();
    h
}

fn harness(scene: fn(&mut App)) -> Harness {
    harness_at(tempfile::tempdir().expect("tempdir"), scene)
}

impl Harness {
    fn settle(&mut self) {
        for _ in 0..4 {
            self.rt.frame(0.0);
        }
    }
    fn has(&self, key: &str) -> bool {
        self.rt.find(key).is_some()
    }
    fn press(&mut self, key: &str) {
        let (x, y) = self.rt.find(key).unwrap_or_else(|| panic!("no element `{key}` on screen"));
        self.rt.pointer_down(x, y);
        self.rt.pointer_up(x, y);
        self.settle();
    }
    fn type_text(&mut self, s: &str) {
        self.rt.key(KeyEvent { key: Key::Text(s.into()), mods: Mods::default() });
        self.settle();
    }
    fn enter(&mut self) {
        self.rt.key(KeyEvent { key: Key::Enter, mods: Mods::default() });
        self.settle();
    }
    /// All visible text, joined.
    fn text(&self) -> String {
        self.rt.elements().into_iter().filter_map(|e| e.text).collect::<Vec<_>>().join(" | ")
    }
    fn state(&self) -> &App {
        &self.rt.state
    }
    /// Answer the open pop-up menu. On Linux (no native pop-ups) the app also shows it in the
    /// window; picking there clears that, so do the same when answering through the runtime.
    fn pick(&mut self, id: Option<&str>) {
        self.rt.resolve_popup(id).unwrap();
        self.rt.update(|s, _| s.popup = None);
        self.settle();
    }
}

fn loaded(s: &mut App) {
    crate::scenes::load_sample(s);
}

#[test]
fn welcome_then_explore_sample_data() {
    let mut h = harness(|_| {});
    assert_eq!(h.state().phase, Phase::Welcome);
    assert!(h.has("start-sample") && h.has("create-ledger"));
    assert!(h.text().contains("A private ledger that lives on this computer."));
    h.press("start-sample");
    assert_eq!(h.state().phase, Phase::Ready, "{}", h.text());
    assert!(h.state().book.is_sample());
    assert!(h.has("tile-spent") && h.has("banner-sample"));
    // The ledger on disk is encrypted.
    assert!(cw_core::Db::is_encrypted_on_disk(&h.state().paths.db()));
}

#[test]
fn fresh_ledger_with_passphrase_locks_and_unlocks() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().join("data");
    {
        let mut h = harness_at(tempfile::tempdir().unwrap(), |_| {});
        // Point this run at the shared folder.
        h.rt.state.paths = Paths::at(root.clone());
        h.press("passphrase-switch");
        h.press("pass-1");
        h.type_text("correct horse battery");
        h.press("pass-2");
        h.type_text("correct horse battery");
        h.press("create-ledger");
        assert_eq!(h.state().phase, Phase::Ready, "{}", h.text());
        assert!(!h.state().book.is_sample());
        assert_eq!(h.state().book.base_currency(), h.state().welcome.currency);
        let info = cw_core::KeyInfo::read(&Paths::at(root.clone()).keyinfo()).unwrap();
        assert_eq!(info.mode, cw_core::KeyMode::Passphrase);
    }
    // A second launch: locked.
    let mut h = harness_at(dir, |_| {});
    assert_eq!(h.state().phase, Phase::Locked);
    assert!(h.has("vault"));
    h.press("unlock-input");
    h.type_text("wrong horse");
    h.enter();
    assert_eq!(h.state().phase, Phase::Locked);
    assert!(h.has("unlock-error"), "{}", h.text());
    h.press("unlock-input");
    h.type_text("correct horse battery");
    h.press("unlock-button");
    assert_eq!(h.state().phase, Phase::Ready, "{}", h.text());
}

#[test]
fn mismatched_passphrases_are_refused() {
    let mut h = harness(|_| {});
    h.press("passphrase-switch");
    h.press("pass-1");
    h.type_text("abcdefgh1");
    h.press("pass-2");
    h.type_text("abcdefgh2");
    h.press("create-ledger");
    assert_eq!(h.state().phase, Phase::Welcome);
    assert!(h.has("welcome-error"));
    assert!(h.text().contains("don't match"));
}

#[test]
fn every_screen_renders_with_named_controls() {
    let mut h = harness(loaded);
    for sc in Screen::NAV.into_iter().chain([Screen::Settings]) {
        h.rt.update(move |s, _| s.go(sc));
        h.settle();
        let a11y = h.rt.accessibility_json().to_string();
        assert!(a11y.len() > 200, "{sc:?}");
        // Every button has a name a screen reader can say.
        let tree = h.rt.accessibility_json();
        let mut unnamed = vec![];
        walk(&tree, &mut |node| {
            let role = node.get("role").and_then(|r| r.as_str()).unwrap_or("");
            if role == "button" {
                let name = node.get("name").and_then(|n| n.as_str()).unwrap_or("");
                if name.trim().is_empty() {
                    unnamed.push(node.get("key").cloned().unwrap_or_default().to_string());
                }
            }
        });
        assert!(unnamed.is_empty(), "{sc:?}: unnamed buttons {unnamed:?}");
    }
}

fn walk(v: &serde_json::Value, f: &mut dyn FnMut(&serde_json::Map<String, serde_json::Value>)) {
    match v {
        serde_json::Value::Object(m) => {
            f(m);
            for (_, x) in m {
                walk(x, f);
            }
        }
        serde_json::Value::Array(a) => {
            for x in a {
                walk(x, f);
            }
        }
        _ => {}
    }
}

#[test]
fn keyboard_tab_moves_through_the_sidebar() {
    let mut h = harness(loaded);
    let mut seen = std::collections::HashSet::new();
    for _ in 0..30 {
        h.rt.key(KeyEvent { key: Key::Tab, mods: Mods::default() });
        h.rt.frame(0.0);
        if let Some(k) = h.rt.presented_focus_key() {
            seen.insert(k.to_string());
        }
    }
    assert!(seen.len() >= 5, "Tab reached only {seen:?}");
}

#[test]
fn categorize_from_the_review_queue_teaches_the_categorizer() {
    let mut h = harness(|s| {
        crate::scenes::load_sample(s);
        s.go(Screen::Transactions);
        s.txv.category = Some(None);
        s.refresh_txn_rows();
    });
    let before = h.state().d.uncategorized;
    assert!(before > 0);
    let id = h.state().txv.rows[0];
    let learned = h.state().cats.learned;
    h.press(&format!("cat-chip-{id}"));
    let menu = h.rt.popup_menu().expect("category menu opens").clone();
    let gifts = h.state().book.category_named("Gifts & donations").unwrap().id;
    assert!(menu.entries().iter().any(|e| matches!(e, rune::PopupEntry::Submenu { .. } | rune::PopupEntry::Item(_))));
    h.pick(Some(&format!("cat-{gifts}")));
    let t = h.state().book.txn(id).unwrap();
    assert_eq!(t.category_id, Some(gifts));
    assert_eq!(t.category_source, cw_core::CategorySource::User);
    assert_eq!(h.state().d.uncategorized, before - 1);
    assert_eq!(h.state().cats.learned, learned + 1);
    // Undo puts it back.
    h.rt.update(|s, _| s.undo());
    h.settle();
    assert_eq!(h.state().book.txn(id).unwrap().category_id, None);
    // A suggested category (the ✦ items at the top, repeated in the lists below) works too.
    h.press(&format!("cat-chip-{id}"));
    let menu = h.rt.popup_menu().expect("category menu opens again").clone();
    let suggestion = menu.entries().iter().find_map(|e| match e {
        rune::PopupEntry::Item(i) if i.id().starts_with("sug-") => Some(i.id().to_string()),
        _ => None,
    });
    if let Some(sug) = suggestion {
        let want: i64 = sug.trim_start_matches("sug-").parse().unwrap();
        h.pick(Some(&sug));
        assert_eq!(h.state().book.txn(id).unwrap().category_id, Some(want));
    } else {
        h.pick(None);
    }
}

#[test]
fn edit_dialog_saves_changes() {
    let mut h = harness(|s| {
        crate::scenes::load_sample(s);
        s.go(Screen::Transactions);
    });
    let id = h.state().txv.rows[0];
    h.rt.update(move |s, _| crate::ui::transactions::open_editor(s, id));
    h.settle();
    assert!(h.has("txn-editor"));
    h.press("ed-memo");
    h.type_text("Birthday dinner");
    h.press("ed-save");
    assert!(h.state().dialog.is_none());
    assert_eq!(h.state().book.txn(id).unwrap().memo, "Birthday dinner");
}

#[test]
fn trial_expiry_makes_the_app_read_only() {
    let mut h = harness(|s| {
        crate::scenes::load_sample(s);
        s.now += chrono::Duration::days(30);
        s.refresh_entitlement();
    });
    assert!(h.has("banner-readonly"));
    assert!(h.text().contains("read-only"));
    let n = h.state().book.txns.len();
    // Editing is refused with the paywall.
    h.press("tb-import");
    assert!(matches!(h.state().dialog, Some(Dialog::Paywall)));
    h.rt.update(|s, _| s.dialog = None);
    let id = h.state().book.txns[0].id;
    let ok = {
        let mut ok = true;
        h.rt.update(move |s, _| ok = s.exec(cw_core::Command::DeleteTxns(vec![id])));
        h.settle();
        ok
    };
    let _ = ok;
    assert_eq!(h.state().book.txns.len(), n, "nothing deleted");
    // Reports, Ask and export still work.
    h.rt.update(|s, _| s.go(Screen::Reports));
    h.settle();
    assert!(h.has("spend-list"));
    h.rt.update(|s, _| crate::ui::ask::submit_question(s, "How much did I spend last month?"));
    h.settle();
    assert_eq!(h.state().ask.history.len(), 1);
}

fn vector_key(i: usize) -> String {
    let raw = include_str!("../../crates/cw-license/testdata/vectors.json");
    let v: serde_json::Value = serde_json::from_str(raw).unwrap();
    v["licenses"][i]["key"].as_str().unwrap().to_string()
}

#[test]
fn deep_link_activates_the_license() {
    let mut h = harness(|s| {
        crate::scenes::load_sample(s);
        s.now += chrono::Duration::days(30);
        s.refresh_entitlement();
    });
    assert!(!h.state().ent.can_edit());
    let link = cw_license::activation_link(&vector_key(1));
    h.rt.update(move |s, _| crate::boot::link(s, &link));
    h.settle();
    assert!(h.state().ent.is_licensed());
    assert!(!h.has("banner-readonly"));
    assert!(h.text().contains("Copperwick is activated"), "{}", h.text());
    // The license file was written.
    let file = crate::license::LicenseFile::load(&h.state().paths);
    assert!(file.key.is_some());
}

#[test]
fn deep_link_works_before_any_ledger_exists() {
    // Bought right after installing: the link arrives while the welcome screen shows.
    let mut h = harness(|_| {});
    assert_eq!(h.state().phase, Phase::Welcome);
    let link = cw_license::activation_link(&vector_key(1));
    h.rt.update(move |s, _| crate::boot::link(s, &link));
    h.settle();
    assert!(h.state().ent.is_licensed());
    assert!(h.text().contains("Copperwick is activated"), "{}", h.text());
    assert!(crate::license::LicenseFile::load(&h.state().paths).key.is_some());
    // A bad link explains itself in the license dialog, also on the welcome screen.
    h.rt.update(|s, _| crate::boot::link(s, "copperwick://activate?key=CW1-nope"));
    h.settle();
    assert!(matches!(h.state().dialog, Some(Dialog::License(_))));
}

#[test]
fn license_dialog_rejects_bad_keys_and_accepts_good_ones() {
    let mut h = harness(|s| {
        crate::scenes::load_sample(s);
        s.dialog = Some(Dialog::License(Default::default()));
    });
    assert!(h.has("license-input"));
    h.press("license-input");
    h.type_text("CW1-not-a-real-key.abc");
    h.press("license-activate");
    assert!(h.has("form-error"), "{}", h.text());
    assert!(!h.state().ent.is_licensed());
    h.rt.update(|s, _| {
        s.dialog = Some(Dialog::License(LicenseForm { key: rune::TextEdit::new(vector_key(0)), error: None }))
    });
    h.settle();
    h.press("license-activate");
    assert!(h.state().ent.is_licensed());
    assert!(h.state().dialog.is_none());
    // Deactivate (transfer to another computer).
    h.rt.update(|s, _| s.go(Screen::Settings));
    h.settle();
    h.press("deactivate");
    h.press("confirm-ok");
    assert!(!h.state().ent.is_licensed());
}

#[test]
fn ask_answers_and_shows_its_work() {
    let mut h = harness(|s| {
        crate::scenes::load_sample(s);
        s.go(Screen::Ask);
    });
    h.press("ask-input");
    h.type_text("What did I spend on groceries in October vs September?");
    h.enter();
    assert!(h.state().ask.pending.is_none());
    let a = h.state().ask.history.first().expect("an answer").clone();
    assert!(a.headline.contains("Groceries"), "{}", a.headline);
    assert_eq!(a.values.len(), 2);
    assert!(a.sql.iter().all(|q| q.starts_with("SELECT")));
    assert!(h.has("answer-0") && h.has("work"));
    assert!(h.text().contains("qa_transactions"));
}

#[test]
fn budget_cells_edit_in_place() {
    let mut h = harness(|s| {
        crate::scenes::load_sample(s);
        s.go(Screen::Budget);
    });
    let groceries = h.state().book.category_named("Groceries").unwrap().id;
    h.press(&format!("bud-amt-{groceries}"));
    assert!(h.has(&format!("bud-input-{groceries}")));
    // Select-all then type over the old value.
    h.rt.key(KeyEvent { key: Key::Command('a'), mods: Mods { cmd: true, ..Mods::default() } });
    h.type_text("725");
    h.enter();
    let m = h.state().month;
    assert_eq!(h.state().book.budgets.get(&(m, groceries)), Some(&72_500));
}

#[test]
fn envelope_mode_shows_money_left_to_assign() {
    let mut h = harness(|s| {
        crate::scenes::load_sample(s);
        s.go(Screen::Budget);
        s.exec_unchecked(cw_core::Command::SetBudgetMode(cw_core::BudgetMode::Envelope));
    });
    assert!(h.has("left-to-assign"));
    assert!(h.text().contains("LEFT TO ASSIGN"), "{}", h.text());
}

#[test]
fn failed_open_shows_a_calm_error() {
    let h = harness(|s| s.phase = Phase::Failed("The ledger's key doesn't open it.".into()));
    assert!(h.has("failed"));
    assert!(h.text().contains("couldn't open your ledger"));
}

#[test]
fn unreadable_import_files_explain_themselves() {
    let mut h = harness(loaded);
    h.rt.update(|s, _| {
        crate::ui::import::on_file_read(s, "statement.pdf".into(), Err("This doesn't look like a bank export".into()))
    });
    h.settle();
    assert!(h.text().contains("Couldn't import statement.pdf"), "{}", h.text());
}

#[test]
fn leaving_sample_data_starts_an_empty_ledger() {
    let mut h = harness(loaded);
    h.press("banner-leave-sample");
    h.press("confirm-ok");
    assert!(!h.state().book.is_sample());
    assert!(h.state().book.txns.is_empty());
    assert!(!h.state().book.categories.is_empty());
    assert_eq!(h.state().screen, Screen::Import);
    assert!(h.has("drop-zone"));
}

#[test]
fn the_trial_is_kept_inside_the_ledger_too() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().join("data");
    {
        let mut h = harness_at(tempfile::tempdir().unwrap(), |s| {
            // This trial began 20 days ago.
            s.license.file.trial = Some(cw_license::TrialClock::start(s.now - chrono::Duration::days(20)));
        });
        h.rt.state.paths = Paths::at(root.clone());
        h.press("passphrase-switch");
        h.press("pass-1");
        h.type_text("correct horse battery");
        h.press("pass-2");
        h.type_text("correct horse battery");
        h.press("create-ledger");
        assert_eq!(h.state().phase, Phase::Ready, "{}", h.text());
        assert!(h.state().book.meta.contains_key(cw_core::book::META_TRIAL));
    }
    // license.json is gone (this launch starts a fresh clock), but the ledger remembers.
    let mut h = harness_at(dir, |_| {});
    assert!(h.state().ent.can_edit(), "a fresh clock before the ledger opens");
    h.press("unlock-input");
    h.type_text("correct horse battery");
    h.press("unlock-button");
    assert_eq!(h.state().phase, Phase::Ready, "{}", h.text());
    assert!(!h.state().ent.can_edit(), "the trial ended 6 days ago: {:?}", h.state().ent);
    assert!(h.has("banner-readonly"));
}

#[test]
fn a_session_left_open_follows_the_date() {
    let mut h = harness(loaded);
    let (now, today) = (h.state().now, h.state().today);
    assert!(h.state().ent.can_edit());
    // Polls in the same minute do nothing.
    h.rt.update(move |s, _| assert!(!s.tick_clock(now, today)));
    h.rt.update(move |s, _| {
        assert!(s.tick_clock(now + chrono::Duration::days(1), today + chrono::Days::new(1)));
    });
    assert_eq!(h.state().today, today + chrono::Days::new(1));
    // Fifteen days on, still open: the trial ends without a relaunch.
    h.rt.update(move |s, _| {
        s.tick_clock(now + chrono::Duration::days(15), today + chrono::Days::new(15));
    });
    h.settle();
    assert!(!h.state().ent.can_edit());
    assert!(h.has("banner-readonly"));
}

/// Serves `body` to every request on a local port (for the update check).
fn serve_once_per_request(body: String) -> String {
    use std::io::{Read, Write};
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let addr = listener.local_addr().unwrap();
    std::thread::spawn(move || {
        for stream in listener.incoming().flatten().take(4) {
            let mut stream = stream;
            let mut buf = [0u8; 2048];
            let _ = stream.read(&mut buf);
            let _ = write!(
                stream,
                "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                body.len()
            );
        }
    });
    format!("http://{addr}/update-manifest.json")
}

#[test]
fn update_check_trusts_only_signed_manifests() {
    let key = cw_license::decode_signing_seed(
        include_str!("../../crates/cw-license/testdata/test_update_signing.key").trim(),
    )
    .unwrap();
    let manifest = cw_license::UpdateManifest {
        product: "copperwick".into(),
        version: "1.0.1".into(),
        published: "2026-12-15".into(),
        notes: "Fixes".into(),
        notes_url: String::new(),
        download_page: "https://nearbycoder.github.io/copperwick-site/download/".into(),
        artifacts: vec![],
    };
    let signed = cw_license::sign_manifest(&manifest, &key);
    let mut h = harness(loaded);
    // A newer, correctly signed version: offered.
    let url = serve_once_per_request(signed.clone());
    h.rt.update(move |s, _| s.worker.send(crate::worker::Job::CheckUpdate { url }));
    h.settle();
    assert!(matches!(&h.state().update, UpdateState::Available(m) if m.version == "1.0.1"), "{:?}", h.state().update);
    assert!(h.text().contains("Copperwick 1.0.1 is available"), "{}", h.text());
    // The same manifest with its version changed after signing: refused.
    let tampered = {
        let mut env: serde_json::Value = serde_json::from_str(&signed).unwrap();
        let mut m = manifest.clone();
        m.version = "9.9.9".into();
        env["payload"] = serde_json::Value::String(base64_url(&serde_json::to_vec(&m).unwrap()));
        env.to_string()
    };
    let url = serve_once_per_request(tampered);
    h.rt.update(move |s, _| s.worker.send(crate::worker::Job::CheckUpdate { url }));
    h.settle();
    assert!(matches!(&h.state().update, UpdateState::Failed(e) if e.contains("signature")), "{:?}", h.state().update);
}

fn base64_url(bytes: &[u8]) -> String {
    const A: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";
    let mut out = String::new();
    for chunk in bytes.chunks(3) {
        let n = chunk.iter().enumerate().fold(0u32, |n, (i, b)| n | (u32::from(*b) << (16 - 8 * i)));
        for i in 0..=chunk.len() {
            out.push(A[((n >> (18 - 6 * i)) & 63) as usize] as char);
        }
    }
    out
}
