//! Startup: build the state, decide where to begin, and start background work after the first
//! frame.

use std::collections::{HashSet, VecDeque};
use std::sync::Arc;

use chrono::{NaiveDate, Utc};
use cw_core::Book;
use cw_core::categorize::Categorizer;
use cw_core::keys::{KeyInfo, KeyMode};
use cw_core::model::Month;
use rune::{TextEdit, Tx};
use rune_kit::PaneState;

use crate::paths::Paths;
use crate::settings::Settings;
use crate::state::*;
use crate::worker::{Job, Worker};

pub const SOURCE_URL: &str = "https://github.com/nearbycoder/copperwick";
pub const ISSUES_URL: &str = "https://github.com/nearbycoder/copperwick/issues";

/// `AppSpec` wants a plain `fn`; the real state comes from `App::init`.
#[allow(clippy::arc_with_non_send_sync)]
pub fn placeholder() -> App {
    init(Arc::new(Worker::inline()), true)
}

pub fn today() -> NaiveDate {
    std::env::var("COPPERWICK_TODAY")
        .ok()
        .and_then(|s| NaiveDate::parse_from_str(&s, "%Y-%m-%d").ok())
        .unwrap_or_else(|| chrono::Local::now().date_naive())
}

pub fn init(worker: Arc<Worker>, headless: bool) -> App {
    let paths = if headless && std::env::var_os("COPPERWICK_HOME").is_none() {
        // Captures and tests never touch the real data folder.
        Paths::at(std::env::temp_dir().join(format!("copperwick-headless-{}", std::process::id())))
    } else {
        Paths::resolve()
    };
    init_at(worker, headless, paths)
}

pub fn init_at(worker: Arc<Worker>, headless: bool, paths: Paths) -> App {
    let settings = if headless { Settings::default() } else { Settings::load(&paths) };
    let today = today();
    let now = if std::env::var_os("COPPERWICK_TODAY").is_some() {
        today.and_hms_opt(12, 0, 0).expect("time").and_utc()
    } else {
        Utc::now()
    };
    let key_mode = if paths.exists() { KeyInfo::read(&paths.keyinfo()).map(|k| k.mode) } else { None };
    let phase = if !paths.exists() {
        Phase::Welcome
    } else {
        match key_mode {
            Some(KeyMode::Passphrase) => Phase::Locked,
            _ => Phase::Starting,
        }
    };
    let models_dir = paths.models();
    let installed_models: HashSet<&'static str> =
        cw_llm::MODELS.iter().filter(|m| cw_llm::is_installed(&models_dir, m)).map(|m| m.id).collect();
    let chosen = chosen_model(&paths, &settings);
    let ai = if installed_models.contains(chosen.id) { AiStatus::Loading } else { AiStatus::Missing };
    App {
        paths,
        settings,
        worker,
        today,
        now,
        clock: 0.0,
        phase,
        screen: Screen::Overview,
        book: Book::default(),
        cats: Categorizer::default(),
        profiles: vec![],
        undo: VecDeque::new(),
        redo: VecDeque::new(),
        sidebar: PaneState::new(236.0).range(180.0, 360.0),
        month: Month::of(today),
        toasts: VecDeque::new(),
        next_toast: 0,
        dialog: None,
        open_popup: None,
        txv: TxnView::default(),
        import: None,
        ask: AskView {
            input: TextEdit::new(""),
            history: vec![],
            pending: None,
            show_work: true,
            error: None,
            fallback: None,
        },
        report_tab: ReportTab::Spending,
        report_range: ReportRange::Last6,
        report_cache: ReportCache::default(),
        welcome: Welcome { currency: guess_currency(), ..Default::default() },
        unlock: Unlock::default(),
        ai,
        installed_models,
        key_mode,
        update: UpdateState::Idle,
        backups: vec![],
        budget_edit: None,
        pending_key: None,
        key: None,
        headless,
        d: Derived::default(),
        popup: None,
        tray: None,
    }
}

/// The selected on-device model.
pub fn chosen_model(paths: &Paths, settings: &Settings) -> &'static cw_llm::ModelSpec {
    let _ = paths;
    settings.model.as_deref().and_then(cw_llm::spec).unwrap_or_else(|| cw_llm::recommended(cw_llm::total_ram()))
}

/// A sensible default currency from the locale.
fn guess_currency() -> String {
    let lang = std::env::var("LANG").or_else(|_| std::env::var("LC_ALL")).unwrap_or_default();
    let region =
        lang.split(['.', '@']).next().unwrap_or("").split(['_', '-']).nth(1).unwrap_or("").to_ascii_uppercase();
    match region.as_str() {
        "GB" => "GBP",
        "CA" => "CAD",
        "AU" => "AUD",
        "NZ" => "NZD",
        "JP" => "JPY",
        "CH" => "CHF",
        "SE" => "SEK",
        "NO" => "NOK",
        "DK" => "DKK",
        "PL" => "PLN",
        "IN" => "INR",
        "MX" => "MXN",
        "BR" => "BRL",
        "DE" | "FR" | "ES" | "IT" | "NL" | "BE" | "AT" | "IE" | "PT" | "FI" | "GR" => "EUR",
        _ => "USD",
    }
    .to_string()
}

/// After the first frame: clean up any leftover 1.0.0 beta state, open the ledger, load the model,
/// and check for updates.
pub fn start(s: &mut App, _tx: &mut Tx) {
    s.worker.send(Job::CleanupLegacy { dir: s.paths.root.clone() });
    if s.phase == Phase::Starting {
        s.worker.send(Job::OpenStored { paths: s.paths.clone() });
    }
}

/// Background work that waits until the ledger is open.
pub fn after_open(s: &mut App) {
    if s.headless {
        return;
    }
    if s.ai == AiStatus::Loading {
        let spec = chosen_model(&s.paths, &s.settings);
        s.worker.send(Job::LoadModel { path: cw_llm::model_path(&s.paths.models(), spec), gpu: s.settings.use_gpu });
    }
    if s.settings.daily_backup && !s.book.is_sample() {
        s.worker.send(Job::DailyBackupIfDue { dir: s.paths.backups(), today: s.today });
    }
    if s.settings.check_updates {
        s.update = UpdateState::Checking;
        s.worker.send(Job::CheckUpdate { url: update_url() });
    }
    bill_reminders(s);
}

/// Whether the app follows the wall clock (not in headless runs or with `COPPERWICK_TODAY`).
pub fn live_clock(s: &App) -> bool {
    !s.headless && std::env::var_os("COPPERWICK_TODAY").is_none()
}

/// Seconds until just after the next local midnight.
pub fn secs_to_midnight() -> f64 {
    let now = chrono::Local::now();
    let next = (now.date_naive() + chrono::Days::new(1)).and_hms_opt(0, 0, 5).expect("time");
    (next - now.naive_local()).num_milliseconds().max(1_000) as f64 / 1000.0
}

/// The signed update manifest, published with each release. Only its Ed25519 signature is trusted.
pub const UPDATE_URL: &str = "https://nearbycoder.github.io/copperwick-site/update-manifest.json";

/// Where to check for updates: `COPPERWICK_UPDATE_URL` overrides it (testing a staged release).
pub fn update_url() -> String {
    std::env::var("COPPERWICK_UPDATE_URL").ok().filter(|u| !u.trim().is_empty()).unwrap_or_else(|| UPDATE_URL.into())
}

pub fn notify(id: &str, title: &str, body: &str) {
    if rune_notify::available() {
        rune_notify::post(&rune_notify::Notification::new(id, title).body(body));
    }
}

/// One notification for bills due tomorrow (once per launch).
fn bill_reminders(s: &App) {
    if !s.settings.notifications {
        return;
    }
    let tomorrow = s.today.succ_opt().unwrap_or(s.today);
    let due: Vec<String> =
        s.d.upcoming_31
            .iter()
            .take_while(|(d, _)| *d <= tomorrow)
            .filter(|(d, r)| *d == tomorrow && r.remind)
            .map(|(_, r)| format!("{} {}", r.name, cw_core::format_minor(r.amount.abs(), &r.currency)))
            .collect();
    if !due.is_empty() {
        notify("bills", "Bills due tomorrow", &due.join(" · "));
    }
}

pub fn open_files(s: &mut App, paths: &[std::path::PathBuf]) {
    if s.phase != Phase::Ready {
        return;
    }
    if let Some(p) = paths.iter().find(|p| {
        let e = p.extension().and_then(|e| e.to_str()).unwrap_or("").to_ascii_lowercase();
        matches!(e.as_str(), "csv" | "tsv" | "txt" | "ofx" | "qfx" | "qif")
    }) {
        crate::actions::start_import(s, p.clone());
    }
}
