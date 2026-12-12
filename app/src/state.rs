//! The app's state and the logic that changes it. Views live in `ui/`.

use std::collections::{HashMap, HashSet, VecDeque};
use std::sync::Arc;

use chrono::{DateTime, Datelike, Duration, NaiveDate, Utc};
use cw_ask::Answer;
use cw_core::categorize::Categorizer;
use cw_core::model::*;
use cw_core::reports::{self, Range};
use cw_core::{Applied, Book, Command, KeyMode};
use cw_import::{Detection, Profile};
use rune::TextEdit;
use rune_kit::{PaneState, TableState};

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
    /// Cached sum of non-transfer `amount_base` across `rows`.
    pub net_total: i64,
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
            net_total: 0,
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

#[derive(Clone, Debug, PartialEq)]
pub enum Confirm {
    DeleteTxns(Vec<Id>),
    UndoImport(Id),
    DeleteCategory(Id),
    DeleteRule(Id),
    DeleteGoal(Id),
    RemoveAccount(Id),
    Restore(std::path::PathBuf),
    LeaveSample,
}

#[allow(clippy::large_enum_variant)]
pub enum Dialog {
    EditTxn(EditTxn),
    Account(AccountForm),
    Goal(GoalForm),
    Rule(RuleForm),
    Category(NameForm),
    Value(ValueForm),
    Rate(RateForm),
    Passphrase(PassForm),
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

pub type MappingPreview = Result<(usize, Vec<(NaiveDate, String, i64)>), String>;

pub struct ImportWizard {
    pub step: ImportStep,
    pub path: std::path::PathBuf,
    pub bytes: Vec<u8>,
    pub detection: Detection,
    pub mapping_preview: MappingPreview,
    pub profile_name: TextEdit,
    pub account: Option<Id>,
    pub new_account_name: TextEdit,
    pub new_account_kind: AccountKind,
    pub plan: Option<cw_core::importer::ImportPlan>,
    pub error: Option<String>,
    pub done: Option<(usize, usize, usize)>,
    pub used_profile: bool,
}

impl ImportWizard {
    pub fn compute_mapping_preview(bytes: &[u8], detection: &Detection) -> MappingPreview {
        match cw_import::parse(bytes, detection) {
            Ok(p) => {
                let sample = p
                    .txns
                    .iter()
                    .take(6)
                    .map(|t| (t.date, cw_import::normalize_merchant(&t.payee), t.amount_minor))
                    .collect();
                Ok((p.txns.len(), sample))
            }
            Err(e) => Err(e.to_string()),
        }
    }

    pub fn refresh_mapping_preview(&mut self) {
        self.mapping_preview = Self::compute_mapping_preview(&self.bytes, &self.detection);
    }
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
    Available(cw_update::UpdateManifest),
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
    pub undo: VecDeque<Applied>,
    pub redo: VecDeque<Applied>,
    pub sidebar: PaneState,
    pub month: Month,
    pub toasts: VecDeque<Toast>,
    pub next_toast: u64,
    pub dialog: Option<Dialog>,
    /// Which pop-up (kit Select or menu) is open, by key.
    pub open_popup: Option<String>,
    pub txv: TxnView,
    pub import: Option<ImportWizard>,
    pub ask: AskView,
    pub report_tab: ReportTab,
    pub report_range: ReportRange,
    pub report_cache: ReportCache,
    pub welcome: Welcome,
    pub unlock: Unlock,
    pub ai: AiStatus,
    pub installed_models: HashSet<&'static str>,
    pub key_mode: Option<KeyMode>,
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
    /// A pop-up menu to draw in the window (Linux has no native pop-up menus).
    pub popup: Option<rune::PopupMenuRequest>,
    /// The menu-bar / tray icon, while it shows.
    pub tray: Option<rune::Tray>,
}

/// Cached aggregations for the active Reports tab and range.
#[derive(Clone, Debug, Default)]
pub struct ReportCache {
    pub key: Option<(u64, ReportTab, ReportRange, NaiveDate)>,
    pub range: Option<Range>,
    pub spending_cats: Vec<reports::CategoryAmount>,
    pub spending_total: i64,
    pub spending_months: Vec<(Month, i64)>,
    pub merchants: Vec<reports::MerchantAmount>,
    pub trends_series: Vec<(Month, i64)>,
    pub trends_avg: i64,
    pub trends_list: Vec<reports::Trend>,
    pub cash_flow: Vec<reports::MonthFlow>,
}

impl ReportCache {
    pub fn compute(book: &Book, tab: ReportTab, report_range: ReportRange, today: NaiveDate) -> Self {
        let range = report_range.range(today);
        let mut cache =
            Self { key: Some((book.version, tab, report_range, today)), range: Some(range), ..Self::default() };
        match tab {
            ReportTab::Spending => {
                let cats = reports::spending_by_category(book, range);
                cache.spending_total = cats.iter().map(|x| x.amount).sum();
                if !cats.is_empty() {
                    let last = Month::of(range.end);
                    let months = range.month_list().len().clamp(2, 12) as i32;
                    cache.spending_months = reports::spending_series(book, last, months, None);
                }
                cache.spending_cats = cats;
            }
            ReportTab::Merchants => {
                cache.merchants = reports::spending_by_merchant(book, range, 15);
            }
            ReportTab::Trends => {
                let last = Month::of(range.end);
                let months = range.month_list().len().max(3) as i32;
                let series = reports::spending_series(book, last, months, None);
                cache.trends_avg =
                    if series.is_empty() { 0 } else { series.iter().map(|x| x.1).sum::<i64>() / series.len() as i64 };
                cache.trends_series = series;
                cache.trends_list = reports::trends(book, last, 3);
            }
            ReportTab::CashFlow => {
                let last = Month::of(range.end);
                let months = range.month_list().len().max(3) as i32;
                cache.cash_flow = reports::cash_flow(book, last, months);
            }
        }
        cache
    }
}

/// Numbers the views read, computed once per change instead of every frame.
#[derive(Clone, Debug, Default)]
pub struct Derived {
    pub version: u64,
    pub version_computed: u64,
    pub today_computed: Option<NaiveDate>,
    pub month: Option<Month>,
    pub this_month: reports::Totals,
    pub last_month: reports::Totals,
    pub by_category: Vec<reports::CategoryAmount>,
    pub flow: Vec<reports::MonthFlow>,
    pub budget: Option<cw_core::budget::BudgetMonth>,
    pub networth: Vec<cw_core::networth::NetWorthPoint>,
    pub balances: Vec<cw_core::networth::AccountBalance>,
    pub uncategorized: usize,
    pub upcoming_31: Vec<(NaiveDate, Recurring)>,
    pub upcoming_7_count: usize,
    pub monthly_bill_cost: i64,
    pub recurring_sorted: Vec<Recurring>,
    pub goal_progress: Vec<(Id, i64, String)>,
    pub cat_3m_spending: HashMap<Option<Id>, (i64, usize)>,
    pub rule_matches: HashMap<Id, usize>,
}

fn contains_ci(haystack: &str, needle_lower: &str, needle_ascii: bool) -> bool {
    if needle_lower.is_empty() {
        return true;
    }
    if needle_ascii && haystack.is_ascii() {
        let h = haystack.as_bytes();
        let n = needle_lower.as_bytes();
        h.len() >= n.len() && h.windows(n.len()).any(|w| w.eq_ignore_ascii_case(n))
    } else {
        haystack.to_lowercase().contains(needle_lower)
    }
}

fn cmp_ci(a: &str, b: &str) -> std::cmp::Ordering {
    if a.is_ascii() && b.is_ascii() {
        for (&x, &y) in a.as_bytes().iter().zip(b.as_bytes()) {
            let ord = x.to_ascii_lowercase().cmp(&y.to_ascii_lowercase());
            if ord != std::cmp::Ordering::Equal {
                return ord;
            }
        }
        a.len().cmp(&b.len())
    } else {
        a.to_lowercase().cmp(&b.to_lowercase())
    }
}

fn compute_goal_progress(
    book: &Book,
    balances: &[cw_core::networth::AccountBalance],
    today: NaiveDate,
) -> Vec<(Id, i64, String)> {
    let cur = book.base_currency();
    let live: Vec<&Goal> = book.goals.iter().filter(|g| !g.archived).collect();
    if live.is_empty() {
        return Vec::new();
    }
    let needs_cat = live.iter().any(|g| !matches!(g.kind, GoalKind::Balance) && g.category_id.is_some());
    let mut spent_by_cat: HashMap<Id, i64> = HashMap::new();
    let mut budgeted_by_cat: HashMap<Id, i64> = HashMap::new();
    if needs_cat {
        let year_start = NaiveDate::from_ymd_opt(today.year(), 1, 1).expect("date");
        let first_m = Month::new(today.year(), 1);
        let cur_m = Month::of(today);
        for (&(_, c), &amt) in book.budgets.range((first_m, Id::MIN)..=(cur_m, Id::MAX)) {
            *budgeted_by_cat.entry(c).or_insert(0) += amt;
        }
        for l in reports::lines(book, Range::new(year_start, today)) {
            if let (Some(c), Some(amt)) = (l.category_id, l.amount_base) {
                *spent_by_cat.entry(c).or_insert(0) -= amt;
            }
        }
    }
    let mut out = Vec::with_capacity(live.len());
    for g in live {
        let (saved, note) = match g.kind {
            GoalKind::Balance => {
                let bal = g
                    .account_id
                    .map(|a| {
                        balances
                            .iter()
                            .find(|x| x.account_id == a)
                            .map(|x| x.balance)
                            .unwrap_or_else(|| book.balance(a))
                    })
                    .unwrap_or(0);
                (
                    bal,
                    format!(
                        "{} of {} in {}",
                        cw_core::format_minor(bal, cur),
                        cw_core::format_minor(g.target, cur),
                        g.account_id.and_then(|a| book.account(a)).map(|a| a.name.as_str()).unwrap_or("")
                    ),
                )
            }
            GoalKind::SaveByDate | GoalKind::Monthly => {
                let saved = match g.category_id {
                    Some(cat) => {
                        let budgeted = budgeted_by_cat.get(&cat).copied().unwrap_or(0);
                        let spent = spent_by_cat.get(&cat).copied().unwrap_or(0);
                        (budgeted - spent).max(0)
                    }
                    None => 0,
                };
                let note = match (g.kind, g.target_date) {
                    (GoalKind::SaveByDate, Some(d)) => {
                        let months = ((d - today).num_days() as f64 / 30.44).ceil().max(1.0) as i64;
                        let need = (g.target - saved).max(0);
                        if need == 0 {
                            "Reached. Nicely done.".to_string()
                        } else {
                            format!(
                                "Put aside {} a month to reach it by {}",
                                cw_core::format_minor(need / months, cur),
                                d.format("%b %-d, %Y")
                            )
                        }
                    }
                    _ => format!("{} a month", cw_core::format_minor(g.target, cur)),
                };
                (saved, note)
            }
        };
        out.push((g.id, saved, note));
    }
    out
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
        self.toasts.push_back(Toast { id: self.next_toast, text: text.into(), kind, until, undo: false });
        if self.toasts.len() > 3 {
            self.toasts.pop_front();
        }
    }

    fn toast_undo(&mut self, text: impl Into<String>) {
        self.toast(text, ToastKind::Info);
        if let Some(t) = self.toasts.back_mut() {
            t.undo = true;
        }
    }

    /// Apply a command to the ledger: instant in the UI, persisted by the worker, undoable.
    pub fn exec(&mut self, cmd: Command) -> bool {
        let learn = matches!(cmd, Command::SetCategory { .. } | Command::UpdateTxn(_));
        match self.book.apply(cmd) {
            Ok(applied) => {
                if learn {
                    self.learn_from(&applied);
                }
                if !applied.changes.is_empty() {
                    self.worker.send(crate::worker::Job::Persist(applied.changes.clone()));
                    self.undo.push_back(applied);
                    if self.undo.len() > 100 {
                        self.undo.pop_front();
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
        if let Some(a) = self.undo.pop_back() {
            let redo_changes = self.book.inverse_of(&a.undo);
            self.book.apply_changes(&a.undo);
            self.worker.send(crate::worker::Job::Persist(a.undo.clone()));
            self.toast(format!("Undid: {}", a.label), ToastKind::Info);
            self.redo.push_back(Applied { label: a.label, changes: a.undo, undo: redo_changes });
            self.after_change();
        }
    }

    pub fn redo(&mut self) {
        if let Some(a) = self.redo.pop_back() {
            let undo_changes = self.book.inverse_of(&a.undo);
            self.book.apply_changes(&a.undo);
            self.worker.send(crate::worker::Job::Persist(a.undo.clone()));
            self.toast(format!("Redid: {}", a.label), ToastKind::Info);
            self.undo.push_back(Applied { label: a.label, changes: a.undo, undo: undo_changes });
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

    pub fn set_report_tab(&mut self, tab: ReportTab) {
        self.report_tab = tab;
        self.refresh_report();
    }

    pub fn set_report_range(&mut self, range: ReportRange) {
        self.report_range = range;
        self.refresh_report();
    }

    pub fn refresh_report(&mut self) {
        let want = (self.book.version, self.report_tab, self.report_range, self.today);
        if self.report_cache.key != Some(want) {
            self.report_cache = ReportCache::compute(&self.book, self.report_tab, self.report_range, self.today);
        }
    }

    pub fn after_change(&mut self) {
        self.refresh_txn_rows();
        self.recompute(true);
    }

    /// Recompute derived data when the ledger or the selected month changed.
    pub fn recompute(&mut self, force: bool) {
        let version_changed =
            force || self.d.version_computed != self.book.version || self.d.today_computed != Some(self.today);
        let month_changed = force || self.d.month != Some(self.month);
        if !version_changed && !month_changed {
            return;
        }
        let b = &self.book;
        let m = self.month;
        let this_range =
            if m == Month::of(self.today) { Range::new(m.first_day(), self.today) } else { Range::month(m) };

        if version_changed {
            let (networth, balances) =
                cw_core::networth::series_with_balances(b, Month::of(self.today), 12, self.today);
            let upcoming_31: Vec<(NaiveDate, Recurring)> =
                cw_core::recurring::upcoming(b, self.today, 31).into_iter().map(|(d, r)| (d, r.clone())).collect();
            let week_cutoff = self.today + Duration::days(7);
            let upcoming_7_count = upcoming_31.iter().take_while(|(d, _)| *d <= week_cutoff).count();
            let monthly_bill_cost = cw_core::recurring::monthly_cost(b, self.today);
            let mut recurring_sorted = b.recurring.clone();
            recurring_sorted.sort_by(|a, c| {
                (a.status != RecurringStatus::Active)
                    .cmp(&(c.status != RecurringStatus::Active))
                    .then(a.name.cmp(&c.name))
            });
            let goal_progress = compute_goal_progress(b, &balances, self.today);
            let range_3m = Range::new(Month::of(self.today).add(-2).first_day(), self.today);
            let cat_3m_spending = reports::spending_by_category(b, range_3m)
                .into_iter()
                .map(|x| (x.category_id, (x.amount, x.count)))
                .collect();
            let mut rule_matches = HashMap::with_capacity(b.rules.len());
            for r in &b.rules {
                rule_matches.insert(r.id, cw_core::rules::preview(b, r, 0).0);
            }
            self.d.version_computed = b.version;
            self.d.today_computed = Some(self.today);
            self.d.networth = networth;
            self.d.balances = balances;
            self.d.uncategorized = b.uncategorized_count();
            self.d.upcoming_31 = upcoming_31;
            self.d.upcoming_7_count = upcoming_7_count;
            self.d.monthly_bill_cost = monthly_bill_cost;
            self.d.recurring_sorted = recurring_sorted;
            self.d.goal_progress = goal_progress;
            self.d.cat_3m_spending = cat_3m_spending;
            self.d.rule_matches = rule_matches;
        }

        self.d.version = b.version;
        self.d.month = Some(m);
        self.d.this_month = reports::totals(b, this_range);
        self.d.last_month = reports::totals(b, Range::month(m.prev()));
        self.d.by_category = reports::spending_by_category(b, this_range);
        self.d.flow = reports::cash_flow(b, m, 6);
        self.d.budget = Some(cw_core::budget::month(b, m));

        if self.screen == Screen::Reports {
            self.refresh_report();
        }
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
        let q_ascii = q.is_ascii();
        let q_has_amt_char =
            !q.is_empty() && q.bytes().any(|b| b.is_ascii_digit() || matches!(b, b'$' | b'-' | b'.' | b','));
        let b = &self.book;
        let source: &[Transaction] = match self.txv.month {
            Some(m) => b.txns_in_range(m.first_day(), m.last_day()),
            None => &b.txns,
        };
        let mut rows: Vec<&Transaction> = Vec::with_capacity(source.len().min(512));
        let mut net_total = 0i64;
        for t in source {
            if self.txv.account.is_some_and(|a| t.account_id != a) {
                continue;
            }
            let cat_ok = match self.txv.category {
                None => true,
                Some(None) => t.category_id.is_none() && !t.is_transfer() && !t.is_split(),
                Some(Some(c)) => t.category_id == Some(c) || t.splits.iter().any(|s| s.category_id == Some(c)),
            };
            if !cat_ok {
                continue;
            }
            if !q.is_empty() {
                let matched = contains_ci(b.payee_name(t), &q, q_ascii)
                    || contains_ci(&t.raw_payee, &q, q_ascii)
                    || contains_ci(&t.memo, &q, q_ascii)
                    || contains_ci(b.category_name(t.category_id), &q, q_ascii)
                    || (q_has_amt_char
                        && cw_core::format_minor(t.amount, b.account_currency(t.account_id)).contains(&q));
                if !matched {
                    continue;
                }
            }
            if !t.is_transfer()
                && let Some(ab) = t.amount_base
            {
                net_total += ab;
            }
            rows.push(t);
        }
        let (col, dir) = (self.txv.sort.0.as_str(), self.txv.sort.1);
        match (col, dir) {
            // `b.txns` is already sorted `(date desc, id desc)`.
            ("date", rune_kit::SortDir::Descending) => {}
            ("date", rune_kit::SortDir::Ascending) => rows.reverse(),
            _ => {
                rows.sort_by(|a, c| {
                    let o = match col {
                        "payee" => cmp_ci(b.payee_name(a), b.payee_name(c)),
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
            }
        }
        self.txv.net_total = net_total;
        self.txv.rows.clear();
        self.txv.rows.reserve(rows.len());
        self.txv.rows.extend(rows.into_iter().map(|t| t.id));
    }

    pub fn go(&mut self, screen: Screen) {
        self.screen = screen;
        self.open_popup = None;
        match screen {
            Screen::Reports => self.refresh_report(),
            Screen::Settings => {
                self.worker.send(crate::worker::Job::ListBackups { dir: self.paths.backups() });
                self.worker.send(crate::worker::Job::RefreshModels { dir: self.paths.models() });
            }
            _ => {}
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

    /// The ledger opened: set everything up and quietly remove any legacy 1.0.0 beta state.
    pub fn on_opened(&mut self, book: Book, profiles: Vec<(Profile, Option<Id>)>) {
        self.book = book;
        self.profiles = profiles;
        self.cats = Categorizer::train(&self.book);
        self.phase = Phase::Ready;
        self.month = Month::of(self.today);
        // Quietly clean up legacy 1.0.0 pre-release clock metadata if present.
        if self.book.meta.contains_key("trial_clock") {
            let cs = cw_core::ChangeSet(vec![cw_core::Change::Meta { key: "trial_clock".into(), value: None }]);
            self.book.apply_changes(&cs);
            self.worker.send(crate::worker::Job::Persist(cs));
        }
        // Bills drift; refresh detection at every open.
        let bills = cw_core::recurring::refresh(&self.book, self.today);
        if !bills.is_empty() {
            self.book.apply_changes(&bills);
            self.worker.send(crate::worker::Job::Persist(bills));
        }
        self.after_change();
    }

    /// The wall clock moved on (a long-running session): update today and everything that depends
    /// on the date. Returns whether anything changed.
    pub fn tick_clock(&mut self, now: DateTime<Utc>, today: NaiveDate) -> bool {
        let new_day = today != self.today;
        if !new_day && now.timestamp() / 60 == self.now.timestamp() / 60 {
            return false; // polls come often; once a minute is plenty
        }
        self.now = now;
        if !new_day {
            return false;
        }
        let follow_month = self.month == Month::of(self.today);
        self.today = today;
        if follow_month {
            self.month = Month::of(today);
        }
        let bills = cw_core::recurring::refresh(&self.book, self.today);
        if !bills.is_empty() {
            self.book.apply_changes(&bills);
            self.worker.send(crate::worker::Job::Persist(bills));
        }
        self.after_change();
        true
    }
}
