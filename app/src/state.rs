//! The app's state and the logic that changes it. Views live in `ui/`.

use std::sync::Arc;

use chrono::{DateTime, NaiveDate, Utc};
use cw_ask::Answer;
use cw_core::categorize::Categorizer;
use cw_core::model::*;
use cw_core::reports::{self, Range};
use cw_core::{Applied, Book, Command};
use cw_import::{Detection, Profile};
use cw_license::Entitlement;
use rune::TextEdit;
use rune_kit::{PaneState, TableState};

use crate::license::LicenseState;
use crate::paths::Paths;
use crate::settings::Settings;
use crate::worker::Worker;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Screen {
    Overview,
    Transactions,
    Budget,
    Reports,
    Ask,
    Accounts,
    Bills,
    Organize,
    Import,
    Settings,
}

impl Screen {
    pub const NAV: [Screen; 9] = [
        Screen::Overview,
        Screen::Transactions,
        Screen::Budget,
        Screen::Reports,
        Screen::Ask,
        Screen::Accounts,
        Screen::Bills,
        Screen::Organize,
        Screen::Import,
    ];
    pub fn title(self) -> &'static str {
        match self {
            Screen::Overview => "Overview",
            Screen::Transactions => "Transactions",
            Screen::Budget => "Budget",
            Screen::Reports => "Reports",
            Screen::Ask => "Ask",
            Screen::Accounts => "Accounts & net worth",
            Screen::Bills => "Bills & goals",
            Screen::Organize => "Categories & rules",
            Screen::Import => "Import",
            Screen::Settings => "Settings",
        }
    }
    pub fn key(self) -> &'static str {
        match self {
            Screen::Overview => "overview",
            Screen::Transactions => "transactions",
            Screen::Budget => "budget",
            Screen::Reports => "reports",
            Screen::Ask => "ask",
            Screen::Accounts => "accounts",
            Screen::Bills => "bills",
            Screen::Organize => "organize",
            Screen::Import => "import",
            Screen::Settings => "settings",
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum Phase {
    /// Deciding where to go (reading key info, opening the ledger).
    Starting,
    /// First run: no ledger yet.
    Welcome,
    /// The ledger has a passphrase.
    Locked,
    Ready,
    /// The ledger couldn't be opened.
    Failed(String),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ToastKind {
    Info,
    Success,
    Warning,
    Error,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Toast {
    pub id: u64,
    pub text: String,
    pub kind: ToastKind,
    pub until: f64,
    /// Offer undo for the last change.
    pub undo: bool,
}

#[derive(Clone, Debug, Default)]
pub struct Welcome {
    pub currency: String,
    pub passphrase: TextEdit,
    pub confirm: TextEdit,
    pub use_passphrase: bool,
    pub error: Option<String>,
    pub busy: bool,
}

#[derive(Clone, Debug, Default)]
pub struct Unlock {
    pub passphrase: TextEdit,
    pub error: Option<String>,
    pub busy: bool,
}

/// The transactions screen's filters and selection.
pub struct TxnView {
    pub table: TableState,
    pub search: TextEdit,
    pub account: Option<Id>,
    /// `Some(None)` = uncategorised only.
    pub category: Option<Option<Id>>,
    pub month: Option<Month>,
    /// Filtered, sorted ids.
    pub rows: Vec<Id>,
    pub sort: (String, rune_kit::SortDir),
}

impl Default for TxnView {
    fn default() -> Self {
        TxnView {
            table: TableState::new().multi_select(true),
            search: TextEdit::new(""),
            account: None,
            category: None,
            month: None,
            rows: vec![],
            sort: ("date".into(), rune_kit::SortDir::Descending),
        }
    }
}

#[derive(Clone, Debug)]
pub struct EditTxn {
    pub id: Option<Id>,
    pub account_id: Id,
    pub date: TextEdit,
    pub payee: TextEdit,
    pub amount: TextEdit,
    pub memo: TextEdit,
    pub category: Option<Id>,
    pub outflow: bool,
    pub error: Option<String>,
}

#[derive(Clone, Debug)]
pub struct AccountForm {
    pub id: Option<Id>,
    pub name: TextEdit,
    pub kind: AccountKind,
    pub currency: String,
    pub institution: TextEdit,
    pub opening: TextEdit,
    pub on_budget: bool,
    pub error: Option<String>,
}

#[derive(Clone, Debug)]
pub struct GoalForm {
    pub id: Option<Id>,
    pub name: TextEdit,
    pub kind: GoalKind,
    pub target: TextEdit,
    pub date: TextEdit,
    pub category: Option<Id>,
    pub account: Option<Id>,
    pub error: Option<String>,
}

#[derive(Clone, Debug)]
pub struct RuleForm {
    pub id: Option<Id>,
    pub field: MatchField,
    pub op: MatchOp,
    pub value: TextEdit,
    pub category: Option<Id>,
    pub rename: TextEdit,
    pub apply_existing: bool,
    pub error: Option<String>,
}

#[derive(Clone, Debug)]
pub struct NameForm {
    pub id: Option<Id>,
    pub group: Option<Id>,
    pub name: TextEdit,
    pub error: Option<String>,
}

#[derive(Clone, Debug)]
pub struct ValueForm {
    pub account: Id,
    pub date: TextEdit,
    pub value: TextEdit,
    pub error: Option<String>,
}

#[derive(Clone, Debug)]
pub struct RateForm {
    pub currency: String,
    pub date: TextEdit,
    pub rate: TextEdit,
    pub error: Option<String>,
}

#[derive(Clone, Debug, Default)]
pub struct PassForm {
    pub current: TextEdit,
    pub new: TextEdit,
    pub confirm: TextEdit,
    pub remove: bool,
    pub error: Option<String>,
    pub busy: bool,
}

#[derive(Clone, Debug, Default)]
pub struct LicenseForm {
    pub key: TextEdit,
    pub error: Option<String>,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Confirm {
    DeleteTxns(Vec<Id>),
    UndoImport(Id),
    DeleteCategory(Id),
    DeleteRule(Id),
    DeleteGoal(Id),
    RemoveAccount(Id),
    Restore(std::path::PathBuf),
    Deactivate,
    LeaveSample,
}

pub enum Dialog {
    EditTxn(EditTxn),
    Account(AccountForm),
    Goal(GoalForm),
    Rule(RuleForm),
    Category(NameForm),
    Value(ValueForm),
    Rate(RateForm),
    Passphrase(PassForm),
    License(LicenseForm),
    /// The trial has ended: what still works and how to unlock.
    Paywall,
    Confirm(Confirm),
    About,
}

#[derive(Clone, Debug, PartialEq)]
pub enum AiStatus {
    /// No model on disk.
    Missing,
    Downloading {
        done: u64,
        total: u64,
        rate: f64,
        verifying: bool,
    },
    Loading,
    Ready(String),
    Failed(String),
}

pub struct AskView {
    pub input: TextEdit,
    pub history: Vec<Answer>,
    pub pending: Option<String>,
    /// Show the SQL and the plan for each answer.
    pub show_work: bool,
    pub error: Option<String>,
    /// The parser's reading, kept while the model works, in case the model fails.
    pub fallback: Option<cw_ask::Parsed>,
}

pub struct ImportWizard {
    pub step: ImportStep,
    pub path: std::path::PathBuf,
    pub bytes: Vec<u8>,
    pub detection: Detection,
    pub profile_name: TextEdit,
    pub account: Option<Id>,
    pub new_account_name: TextEdit,
    pub new_account_kind: AccountKind,
    pub plan: Option<cw_core::importer::ImportPlan>,
    pub error: Option<String>,
    pub done: Option<(usize, usize, usize)>,
    pub used_profile: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ImportStep {
    Mapping,
    Account,
    Review,
    Done,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ReportTab {
    Spending,
    Merchants,
    Trends,
    CashFlow,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ReportRange {
    ThisMonth,
    LastMonth,
    Last3,
    Last6,
    Last12,
    ThisYear,
}

impl ReportRange {
    pub const ALL: [ReportRange; 6] = [
        ReportRange::ThisMonth,
        ReportRange::LastMonth,
        ReportRange::Last3,
        ReportRange::Last6,
        ReportRange::Last12,
        ReportRange::ThisYear,
    ];
    pub fn label(self) -> &'static str {
        match self {
            ReportRange::ThisMonth => "This month",
            ReportRange::LastMonth => "Last month",
            ReportRange::Last3 => "Last 3 months",
            ReportRange::Last6 => "Last 6 months",
            ReportRange::Last12 => "Last 12 months",
            ReportRange::ThisYear => "This year",
        }
    }
    pub fn range(self, today: NaiveDate) -> Range {
        let m = Month::of(today);
        match self {
            ReportRange::ThisMonth => Range::new(m.first_day(), today),
            ReportRange::LastMonth => Range::month(m.prev()),
            ReportRange::Last3 => Range::new(m.add(-2).first_day(), today),
            ReportRange::Last6 => Range::new(m.add(-5).first_day(), today),
            ReportRange::Last12 => Range::new(m.add(-11).first_day(), today),
            ReportRange::ThisYear => Range::new(NaiveDate::from_ymd_opt(m.year, 1, 1).expect("date"), today),
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum UpdateState {
    Idle,
    Checking,
    UpToDate,
    Available(cw_license::UpdateManifest),
    Failed(String),
}

pub struct App {
    pub paths: Paths,
    pub settings: Settings,
    pub worker: Arc<Worker>,
    pub today: NaiveDate,
    pub now: DateTime<Utc>,
    /// Seconds on the frame clock (toasts, timers).
    pub clock: f64,
    pub phase: Phase,
    pub screen: Screen,
    pub book: Book,
    pub cats: Categorizer,
    pub profiles: Vec<(Profile, Option<Id>)>,
    pub undo: Vec<Applied>,
    pub redo: Vec<Applied>,
    pub license: LicenseState,
    pub ent: Entitlement,
    pub sidebar: PaneState,
    pub month: Month,
    pub toasts: Vec<Toast>,
    pub next_toast: u64,
    pub dialog: Option<Dialog>,
    /// Which pop-up (kit Select or menu) is open, by key.
    pub open_popup: Option<String>,
    pub txv: TxnView,
    pub import: Option<ImportWizard>,
    pub ask: AskView,
    pub report_tab: ReportTab,
    pub report_range: ReportRange,
    pub welcome: Welcome,
    pub unlock: Unlock,
    pub ai: AiStatus,
    pub update: UpdateState,
    pub backups: Vec<cw_core::backup::BackupFile>,
    /// A budget cell being edited: (category, text).
    pub budget_edit: Option<(Id, TextEdit)>,
    /// Set when a passphrase change is waiting on the worker.
    pub pending_key: Option<(cw_core::DbKey, cw_core::KeyInfo)>,
    /// The key the ledger is open with (for backups and the Q&A connection).
    pub key: Option<cw_core::DbKey>,
    /// Set in headless runs: no OS dialogs, keychain or notifications.
    pub headless: bool,
    /// Derived data for the views, recomputed when the ledger changes.
    pub d: Derived,
    /// A deep link waiting until the ledger is open.
    pub pending_link: Option<String>,
    /// A pop-up menu to draw in the window (Linux has no native pop-up menus).
    pub popup: Option<rune::PopupMenuRequest>,
    /// The menu-bar / tray icon, while it shows.
    pub tray: Option<rune::Tray>,
}

/// Numbers the views read, computed once per change instead of every frame.
#[derive(Clone, Debug, Default)]
pub struct Derived {
    pub version: u64,
    pub month: Option<Month>,
    pub this_month: reports::Totals,
    pub last_month: reports::Totals,
    pub by_category: Vec<reports::CategoryAmount>,
    pub flow: Vec<reports::MonthFlow>,
    pub budget: Option<cw_core::budget::BudgetMonth>,
    pub networth: Vec<cw_core::networth::NetWorthPoint>,
    pub balances: Vec<cw_core::networth::AccountBalance>,
    pub uncategorized: usize,
}

impl App {
    pub fn kit(&self, system_dark: bool) -> rune_kit::Kit {
        crate::theme::kit(self.dark(system_dark))
    }

    pub fn dark(&self, system_dark: bool) -> bool {
        match self.settings.appearance {
            crate::settings::Appearance::System => system_dark,
            crate::settings::Appearance::Light => false,
            crate::settings::Appearance::Dark => true,
        }
    }

    pub fn currency(&self) -> &str {
        self.book.base_currency()
    }

    pub fn money(&self, minor: i64) -> String {
        cw_core::format_minor(minor, self.currency())
    }

    pub fn toast(&mut self, text: impl Into<String>, kind: ToastKind) {
        self.next_toast += 1;
        let until = self.clock + if kind == ToastKind::Error { 7.0 } else { 4.0 };
        self.toasts.push(Toast { id: self.next_toast, text: text.into(), kind, until, undo: false });
        if self.toasts.len() > 3 {
            self.toasts.remove(0);
        }
    }

    fn toast_undo(&mut self, text: impl Into<String>) {
        self.toast(text, ToastKind::Info);
        if let Some(t) = self.toasts.last_mut() {
            t.undo = true;
        }
    }

    pub fn refresh_entitlement(&mut self) {
        self.ent = self.license.entitlement(self.now);
    }

    /// Whether editing is allowed; otherwise show the paywall and say no.
    pub fn can_edit(&mut self) -> bool {
        if self.ent.can_edit() {
            true
        } else {
            self.dialog = Some(Dialog::Paywall);
            false
        }
    }

    /// Apply a command to the ledger: instant in the UI, persisted by the worker, undoable.
    pub fn exec(&mut self, cmd: Command) -> bool {
        if !self.can_edit() {
            return false;
        }
        self.exec_unchecked(cmd)
    }

    /// Changes that are allowed in read-only mode too (none edit the ledger's data).
    pub fn exec_unchecked(&mut self, cmd: Command) -> bool {
        let learn = matches!(cmd, Command::SetCategory { .. } | Command::UpdateTxn(_));
        match self.book.apply(cmd) {
            Ok(applied) => {
                if learn {
                    self.learn_from(&applied);
                }
                self.worker.send(crate::worker::Job::Persist(applied.changes.clone()));
                if !applied.changes.is_empty() {
                    self.undo.push(applied);
                    if self.undo.len() > 100 {
                        self.undo.remove(0);
                    }
                    self.redo.clear();
                }
                self.after_change();
                true
            }
            Err(e) => {
                self.toast(e.to_string(), ToastKind::Error);
                false
            }
        }
    }

    fn learn_from(&mut self, applied: &Applied) {
        for c in &applied.changes.0 {
            if let cw_core::Change::Txn(t) = c
                && t.category_source == CategorySource::User
                && let Some(cat) = t.category_id
            {
                let merchant = self.book.payee_name(t).to_string();
                self.cats.learn(&merchant, &t.raw_payee, &t.memo, t.amount, cat, t.date);
            }
        }
    }

    pub fn undo(&mut self) {
        if !self.can_edit() {
            return;
        }
        if let Some(a) = self.undo.pop() {
            let redo_changes = self.book.inverse_of(&a.undo);
            self.book.apply_changes(&a.undo);
            self.worker.send(crate::worker::Job::Persist(a.undo.clone()));
            self.toast(format!("Undid: {}", a.label), ToastKind::Info);
            self.redo.push(Applied { label: a.label, changes: a.undo, undo: redo_changes });
            self.after_change();
        }
    }

    pub fn redo(&mut self) {
        if !self.can_edit() {
            return;
        }
        if let Some(a) = self.redo.pop() {
            let undo_changes = self.book.inverse_of(&a.undo);
            self.book.apply_changes(&a.undo);
            self.worker.send(crate::worker::Job::Persist(a.undo.clone()));
            self.toast(format!("Redid: {}", a.label), ToastKind::Info);
            self.undo.push(Applied { label: a.label, changes: a.undo, undo: undo_changes });
            self.after_change();
        }
    }

    /// Categorise with the undo toast.
    pub fn set_category(&mut self, ids: Vec<Id>, category: Option<Id>) {
        let n = ids.len();
        if self.exec(Command::SetCategory { txn_ids: ids, category_id: category }) && n > 1 {
            let name = self.book.category_name(category).to_string();
            self.toast_undo(format!("Moved {n} transactions to {name}"));
        }
    }

    pub fn after_change(&mut self) {
        self.refresh_txn_rows();
        self.recompute(true);
    }

    /// Recompute derived data when the ledger or the selected month changed.
    pub fn recompute(&mut self, force: bool) {
        if !force && self.d.version == self.book.version && self.d.month == Some(self.month) {
            return;
        }
        let b = &self.book;
        let m = self.month;
        let this_range =
            if m == Month::of(self.today) { Range::new(m.first_day(), self.today) } else { Range::month(m) };
        self.d = Derived {
            version: b.version,
            month: Some(m),
            this_month: reports::totals(b, this_range),
            last_month: reports::totals(b, Range::month(m.prev())),
            by_category: reports::spending_by_category(b, this_range),
            flow: reports::cash_flow(b, m, 6),
            budget: Some(cw_core::budget::month(b, m)),
            networth: cw_core::networth::series(b, Month::of(self.today), 12, self.today),
            balances: cw_core::networth::balances(b, self.today),
            uncategorized: b.uncategorized_count(),
        };
        if let Some(t) = &self.tray {
            t.set_menu(crate::tray::menu(self));
            t.set_tooltip(format!(
                "Copperwick · {} spent in {}",
                self.money(self.d.this_month.spending),
                self.month.label()
            ));
        }
    }

    /// Filter and sort the transactions list.
    pub fn refresh_txn_rows(&mut self) {
        let q = self.txv.search.text.trim().to_lowercase();
        let b = &self.book;
        let mut rows: Vec<&Transaction> = b
            .txns
            .iter()
            .filter(|t| self.txv.account.is_none_or(|a| t.account_id == a))
            .filter(|t| match self.txv.category {
                None => true,
                Some(None) => t.category_id.is_none() && !t.is_transfer() && !t.is_split(),
                Some(Some(c)) => t.category_id == Some(c) || t.splits.iter().any(|s| s.category_id == Some(c)),
            })
            .filter(|t| self.txv.month.is_none_or(|m| m.contains(t.date)))
            .filter(|t| {
                if q.is_empty() {
                    return true;
                }
                b.payee_name(t).to_lowercase().contains(&q)
                    || t.raw_payee.to_lowercase().contains(&q)
                    || t.memo.to_lowercase().contains(&q)
                    || b.category_name(t.category_id).to_lowercase().contains(&q)
                    || cw_core::format_minor(t.amount, b.account_currency(t.account_id)).contains(&q)
            })
            .collect();
        let (col, dir) = (&self.txv.sort.0, self.txv.sort.1);
        rows.sort_by(|a, c| {
            let o = match col.as_str() {
                "payee" => b.payee_name(a).to_lowercase().cmp(&b.payee_name(c).to_lowercase()),
                "category" => b.category_name(a.category_id).cmp(b.category_name(c.category_id)),
                "account" => b
                    .account(a.account_id)
                    .map(|x| x.name.as_str())
                    .cmp(&b.account(c.account_id).map(|x| x.name.as_str())),
                "amount" => a.amount_base.unwrap_or(a.amount).cmp(&c.amount_base.unwrap_or(c.amount)),
                _ => a.date.cmp(&c.date).then(a.id.cmp(&c.id)),
            };
            dir.apply(o)
        });
        self.txv.rows = rows.into_iter().map(|t| t.id).collect();
    }

    pub fn go(&mut self, screen: Screen) {
        self.screen = screen;
        self.open_popup = None;
        if screen == Screen::Settings {
            self.worker.send(crate::worker::Job::ListBackups { dir: self.paths.backups() });
        }
    }

    /// Persist settings (worker writes the file).
    pub fn save_settings(&mut self) {
        self.worker.send(crate::worker::Job::WriteFile {
            path: self.paths.settings(),
            bytes: self.settings.to_json().into_bytes(),
            label: "settings".into(),
        });
    }

    pub fn save_license(&mut self) {
        self.worker.send(crate::worker::Job::WriteFile {
            path: self.paths.license(),
            bytes: self.license.file.to_json().into_bytes(),
            label: "license".into(),
        });
        self.refresh_entitlement();
    }

    /// The ledger opened: set everything up.
    pub fn on_opened(&mut self, book: Book, profiles: Vec<(Profile, Option<Id>)>) {
        self.book = book;
        self.profiles = profiles;
        self.cats = Categorizer::train(&self.book);
        self.phase = Phase::Ready;
        self.month = Month::of(self.today);
        // Bills drift; refresh detection at every open.
        let bills = cw_core::recurring::refresh(&self.book, self.today);
        if !bills.is_empty() {
            self.book.apply_changes(&bills);
            self.worker.send(crate::worker::Job::Persist(bills));
        }
        self.sync_trial();
        self.after_change();
        if let Some(link) = self.pending_link.take() {
            self.handle_link(&link);
        }
    }

    /// Keep the trial clock in `license.json` and a copy inside the (encrypted) ledger in step,
    /// so deleting either file doesn't restart the trial. Sample ledgers don't count.
    pub fn sync_trial(&mut self) {
        use cw_core::book::META_TRIAL;
        if self.book.is_sample() {
            return;
        }
        let Some(clock) = self.license.file.trial.as_mut() else { return };
        let stored: Option<cw_license::TrialClock> =
            self.book.meta.get(META_TRIAL).and_then(|v| serde_json::from_str(v).ok());
        let file_changed = stored.as_ref().is_some_and(|st| clock.merge(st));
        if stored.as_ref() != Some(&*clock) {
            let cs = cw_core::ChangeSet(vec![cw_core::Change::Meta {
                key: META_TRIAL.into(),
                value: Some(serde_json::to_string(&*clock).unwrap_or_default()),
            }]);
            self.book.apply_changes(&cs);
            self.worker.send(crate::worker::Job::Persist(cs));
        }
        if file_changed && !self.headless {
            self.save_license();
        } else {
            self.refresh_entitlement();
        }
    }

    /// The wall clock moved on (a long-running session): update today, the trial clock and
    /// everything that depends on the date. Returns whether anything changed.
    pub fn tick_clock(&mut self, now: DateTime<Utc>, today: NaiveDate) -> bool {
        let new_day = today != self.today;
        if !new_day && now.timestamp() / 60 == self.now.timestamp() / 60 {
            return false; // polls come often; once a minute is plenty
        }
        self.now = now;
        let observed = self.license.file.trial.as_mut().is_some_and(|c| c.observe(now));
        if !new_day {
            let before = self.ent.clone();
            self.refresh_entitlement();
            return self.ent != before;
        }
        let follow_month = self.month == Month::of(self.today);
        self.today = today;
        if follow_month {
            self.month = Month::of(today);
        }
        if observed {
            self.save_license();
            self.sync_trial();
        } else {
            self.refresh_entitlement();
        }
        let bills = cw_core::recurring::refresh(&self.book, self.today);
        if !bills.is_empty() {
            self.book.apply_changes(&bills);
            self.worker.send(crate::worker::Job::Persist(bills));
        }
        self.after_change();
        true
    }

    /// `copperwick://activate?key=…` (from the browser after buying).
    pub fn handle_link(&mut self, url: &str) {
        let Some(key) = cw_license::parse_activation_link(url) else {
            self.toast("That link isn't a Copperwick activation link.", ToastKind::Warning);
            return;
        };
        match self.license.activate(&key) {
            Ok(l) => {
                self.save_license();
                self.dialog = None;
                self.toast(
                    format!("Copperwick is activated. Thank you, {}!", l.name().unwrap_or(l.email())),
                    ToastKind::Success,
                );
            }
            Err(e) => {
                self.dialog =
                    Some(Dialog::License(LicenseForm { key: TextEdit::new(key), error: Some(e.to_string()) }));
            }
        }
    }
}
