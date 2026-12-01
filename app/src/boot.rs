//! Startup: build the state, decide where to begin, and start background work after the first
//! frame.

use std::sync::Arc;

use chrono::{NaiveDate, Utc};
use cw_core::Book;
use cw_core::categorize::Categorizer;
use cw_core::keys::{KeyInfo, KeyMode};
use cw_core::model::Month;
use cw_license::Entitlement;
use rune::{TextEdit, Tx};
use rune_kit::PaneState;

use crate::license::{LicenseFile, LicenseState};
use crate::paths::Paths;
use crate::settings::Settings;
use crate::state::*;
use crate::worker::{Job, Worker};

/// `AppSpec` wants a plain `fn`; the real state comes from `App::init`.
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
    let license =
        LicenseState::from_file(if headless { LicenseFile::default() } else { LicenseFile::load(&paths) }, now);
    let ent = license.entitlement(now);
    let phase = if !paths.exists() {
        Phase::Welcome
    } else {
        match KeyInfo::read(&paths.keyinfo()).map(|k| k.mode) {
            Some(KeyMode::Passphrase) => Phase::Locked,
            _ => Phase::Starting,
        }
    };
    let ai = initial_ai_status(&paths, &settings);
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
        undo: vec![],
        redo: vec![],
        license,
        ent,
        sidebar: PaneState::new(236.0).range(180.0, 360.0),
        month: Month::of(today),
        toasts: vec![],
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
        welcome: Welcome { currency: guess_currency(), ..Default::default() },
        unlock: Unlock::default(),
        ai,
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

/// The selected on-device model and whether it's on disk.
pub fn chosen_model(paths: &Paths, settings: &Settings) -> &'static cw_llm::ModelSpec {
    let _ = paths;
    settings.model.as_deref().and_then(cw_llm::spec).unwrap_or_else(|| cw_llm::recommended(cw_llm::total_ram()))
}

fn initial_ai_status(paths: &Paths, settings: &Settings) -> AiStatus {
    let spec = chosen_model(paths, settings);
    if cw_llm::is_installed(&paths.models(), spec) { AiStatus::Loading } else { AiStatus::Missing }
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

/// After the first frame: open the ledger, load the model, check for updates.
pub fn start(s: &mut App, _tx: &mut Tx) {
    if !s.headless {
        // Records the trial's start on first launch and the latest time seen on every launch.
        s.save_license();
    }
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
    if s.settings.daily_backup && cw_core::backup::daily_due(&s.paths.backups(), s.today) && !s.book.is_sample() {
        s.worker.send(Job::Backup { dir: s.paths.backups(), reason: "daily".into() });
    }
    if s.settings.check_updates {
        s.update = UpdateState::Checking;
        s.worker.send(Job::CheckUpdate { url: update_url() });
    }
    if let Entitlement::Trial { days_left, .. } = s.ent
        && days_left <= 2
        && s.settings.notifications
    {
        notify(
            "trial",
            "Your Copperwick trial ends soon",
            &format!(
                "{days_left} day{} left. Buy once to keep importing and editing.",
                if days_left == 1 { "" } else { "s" }
            ),
        );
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

/// The signed update manifest, published with the website at each release. (GitHub's
/// `releases/latest` skips pre-releases, so it can't be the source while builds are unsigned.)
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
    let due: Vec<String> = cw_core::recurring::upcoming(&s.book, s.today, 1)
        .into_iter()
        .filter(|(d, r)| *d == tomorrow && r.remind)
        .map(|(_, r)| format!("{} {}", r.name, cw_core::format_minor(r.amount.abs(), &r.currency)))
        .collect();
    if !due.is_empty() {
        notify("bills", "Bills due tomorrow", &due.join(" · "));
    }
}

/// `copperwick://…` from the browser. Licenses don't depend on the ledger, so a link works on
/// the welcome and unlock screens too (dialogs and toasts show in every phase).
pub fn link(s: &mut App, url: &str) {
    s.handle_link(url);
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
