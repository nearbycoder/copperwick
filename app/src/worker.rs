//! Background work: the database (open, persist, backups, exports, the read-only Q&A connection)
//! on one thread and the on-device model (download, load, plan) on another, so the UI thread never
//! touches the disk. Replies come back over a channel; the waker makes `poll` drain them.
//!
//! Headless runs and tests use the inline mode: jobs run immediately on the calling thread, so
//! scripted captures are deterministic.

use std::collections::{HashSet, VecDeque};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Mutex};

use chrono::NaiveDate;
use cw_ask::{Answer, Plan};
use cw_core::backup::{self, BackupFile};
use cw_core::model::Id;
use cw_core::{Book, ChangeSet, Db, DbKey, KeyInfo, KeyMode, ReadOnlyConnection};
use cw_import::{Detection, Profile};
use zeroize::Zeroize;

pub enum Job {
    /// Open (or create, with the given initial changes) the database and load it.
    Open {
        path: PathBuf,
        key: DbKey,
        init: Option<ChangeSet>,
    },
    /// First run: make a key (random, kept in the keychain or a key file; or from a passphrase),
    /// record how in `copperwick.keyinfo`, create the ledger with `init` and load it.
    Create {
        paths: crate::paths::Paths,
        passphrase: Option<String>,
        init: ChangeSet,
        use_keychain: bool,
    },
    /// Open with the key stored in the keychain or key file (as `copperwick.keyinfo` says).
    OpenStored {
        paths: crate::paths::Paths,
    },
    /// Open with a passphrase.
    Unlock {
        paths: crate::paths::Paths,
        passphrase: String,
    },
    /// Change how the ledger is locked: `Some` sets or changes a passphrase, `None` removes it.
    /// Current passphrase verification runs on the worker thread so Argon2id never stalls the UI.
    ChangePassphrase {
        paths: crate::paths::Paths,
        current: Option<String>,
        new: Option<String>,
        use_keychain: bool,
    },
    Persist(ChangeSet),
    Backup {
        dir: PathBuf,
        reason: String,
    },
    /// Run a daily backup only if one hasn't been taken today (checked on the worker thread).
    DailyBackupIfDue {
        dir: PathBuf,
        today: NaiveDate,
    },
    ListBackups {
        dir: PathBuf,
    },
    Restore {
        backup: PathBuf,
    },
    Rekey {
        key: DbKey,
    },
    Ask {
        question: String,
        plan: Plan,
        notes: Vec<String>,
        interpreted_by: String,
        currency: String,
    },
    WriteFile {
        path: PathBuf,
        bytes: Vec<u8>,
        label: String,
    },
    ReadImport {
        path: PathBuf,
    },
    SaveProfile {
        profile: Profile,
        account: Option<Id>,
    },
    /// Quietly clean up legacy files from 1.0.0 pre-releases.
    CleanupLegacy {
        dir: PathBuf,
    },
    // The model thread.
    LoadModel {
        path: PathBuf,
        gpu: bool,
    },
    PlanWithModel {
        question: String,
        prompt: String,
        grammar: String,
    },
    Download {
        spec: &'static cw_llm::ModelSpec,
        dir: PathBuf,
    },
    ImportModel {
        src: PathBuf,
        dir: PathBuf,
    },
    RemoveModel {
        spec: &'static cw_llm::ModelSpec,
        dir: PathBuf,
        unload: bool,
    },
    RefreshModels {
        dir: PathBuf,
    },
    CheckUpdate {
        url: String,
    },
}

pub type OpenedLedger = (Book, Vec<(Profile, Option<Id>)>, Option<KeyMode>);

pub enum Reply {
    Opened(Result<OpenedLedger, OpenError>),
    PassphraseChanged(Result<KeyMode, String>),
    Saved(Result<(), String>),
    BackedUp(Result<BackupFile, String>),
    Backups(Vec<BackupFile>),
    Restored(Result<Book, String>),
    Rekeyed(Result<(), String>),
    Answered(Result<Answer, String>),
    Wrote { label: String, path: PathBuf, result: Result<(), String> },
    ImportRead { path: PathBuf, result: Result<(Vec<u8>, Detection), String> },
    ModelLoaded(Result<String, String>),
    Planned { question: String, result: Result<String, String>, ms: u128 },
    DownloadProgress(cw_llm::Progress),
    Downloaded(Result<&'static cw_llm::ModelSpec, String>),
    ModelRemoved(&'static cw_llm::ModelSpec),
    InstalledModels(HashSet<&'static str>),
    UpdateChecked(Result<cw_update::UpdateManifest, String>),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum OpenError {
    WrongKey,
    Other(String),
}

/// Something that can wake the UI loop (Rune's waker in a window; nothing headless).
pub type WakeFn = Arc<dyn Fn() + Send + Sync>;

pub struct Worker {
    db_tx: Option<Sender<Job>>,
    ai_tx: Option<Sender<Job>>,
    replies: Receiver<Reply>,
    reply_tx: Sender<Reply>,
    inline: Option<Mutex<Inline>>,
    pub cancel_download: Arc<AtomicBool>,
    waker: Arc<Mutex<Option<WakeFn>>>,
}

struct Inline {
    db: DbThread,
    queue: VecDeque<Reply>,
}

fn is_ai_job(job: &Job) -> bool {
    matches!(
        job,
        Job::LoadModel { .. }
            | Job::PlanWithModel { .. }
            | Job::Download { .. }
            | Job::ImportModel { .. }
            | Job::RemoveModel { .. }
            | Job::RefreshModels { .. }
            | Job::CheckUpdate { .. }
    )
}

fn build_http_agent() -> ureq::Agent {
    ureq::Agent::new_with_config(
        ureq::config::Config::builder()
            .user_agent(concat!("Copperwick/", env!("CARGO_PKG_VERSION")))
            .timeout_global(Some(std::time::Duration::from_secs(15)))
            .build(),
    )
}

impl Worker {
    /// Two background threads.
    pub fn threaded() -> Worker {
        let (reply_tx, replies) = channel();
        let waker: Arc<Mutex<Option<WakeFn>>> = Arc::new(Mutex::new(None));
        let cancel = Arc::new(AtomicBool::new(false));

        let (db_tx, db_rx) = channel::<Job>();
        {
            let reply_tx = reply_tx.clone();
            let waker = waker.clone();
            std::thread::Builder::new()
                .name("copperwick-db".into())
                .spawn(move || {
                    let mut t = DbThread::default();
                    while let Ok(job) = db_rx.recv() {
                        let r = t.run(job);
                        if let Some(r) = r {
                            let _ = reply_tx.send(r);
                            wake(&waker);
                        }
                    }
                })
                .expect("db thread");
        }
        let (ai_tx, ai_rx) = channel::<Job>();
        {
            let reply_tx = reply_tx.clone();
            let waker = waker.clone();
            let cancel = cancel.clone();
            std::thread::Builder::new()
                .name("copperwick-ai".into())
                .spawn(move || {
                    let mut engine: Option<cw_llm::Engine> = None;
                    let mut http: Option<ureq::Agent> = None;
                    while let Ok(job) = ai_rx.recv() {
                        ai_run(job, &mut engine, &mut http, &reply_tx, &waker, &cancel);
                    }
                })
                .expect("ai thread");
        }
        Worker {
            db_tx: Some(db_tx),
            ai_tx: Some(ai_tx),
            replies,
            reply_tx,
            inline: None,
            cancel_download: cancel,
            waker,
        }
    }

    /// Jobs run immediately on the caller's thread (headless captures and tests).
    pub fn inline() -> Worker {
        let (reply_tx, replies) = channel();
        Worker {
            db_tx: None,
            ai_tx: None,
            replies,
            reply_tx,
            inline: Some(Mutex::new(Inline { db: DbThread::default(), queue: VecDeque::new() })),
            cancel_download: Arc::new(AtomicBool::new(false)),
            waker: Arc::new(Mutex::new(None)),
        }
    }

    pub fn is_inline(&self) -> bool {
        self.inline.is_some()
    }

    pub fn set_waker(&self, f: WakeFn) {
        if let Ok(mut w) = self.waker.lock() {
            *w = Some(f);
        }
    }

    pub fn send(&self, job: Job) {
        if let Some(inline) = &self.inline {
            let Ok(mut st) = inline.lock() else { return };
            if is_ai_job(&job) {
                let mut none = None;
                let mut http = None;
                let tx = self.reply_tx.clone();
                ai_run(job, &mut none, &mut http, &tx, &self.waker, &self.cancel_download);
            } else if let Some(r) = st.db.run(job) {
                st.queue.push_back(r);
            }
            return;
        }
        let tx = if is_ai_job(&job) { &self.ai_tx } else { &self.db_tx };
        if let Some(tx) = tx {
            let _ = tx.send(job);
        }
    }

    /// Replies that have arrived.
    pub fn drain(&self) -> Vec<Reply> {
        let mut out: Vec<Reply> = vec![];
        if let Some(inline) = &self.inline
            && let Ok(mut st) = inline.lock()
        {
            out.extend(st.queue.drain(..));
        }
        while let Ok(r) = self.replies.try_recv() {
            out.push(r);
        }
        out
    }
}

fn wake(w: &Arc<Mutex<Option<WakeFn>>>) {
    if let Ok(g) = w.lock()
        && let Some(f) = g.as_ref()
    {
        f();
    }
}

#[derive(Default)]
struct DbThread {
    db: Option<Db>,
    ro_conn: Option<ReadOnlyConnection>,
    path: Option<PathBuf>,
    key: Option<DbKey>,
}

impl DbThread {
    fn run(&mut self, job: Job) -> Option<Reply> {
        Some(match job {
            Job::Open { path, key, init } => {
                if let Some(dir) = path.parent() {
                    let _ = std::fs::create_dir_all(dir);
                    let _ = std::fs::remove_file(dir.join("license.json"));
                }
                self.ro_conn = None;
                let mode = path.parent().and_then(|d| KeyInfo::read(&d.join("copperwick.keyinfo"))).map(|k| k.mode);
                let result = Db::open(&path, &key)
                    .and_then(|mut db| {
                        if let Some(init) = init {
                            db.persist(&init)?;
                        }
                        let book = db.load_book()?;
                        let profiles = db.load_profiles().unwrap_or_default();
                        Ok((db, book, profiles))
                    })
                    .map(|(db, book, profiles)| {
                        self.db = Some(db);
                        self.path = Some(path.clone());
                        self.key = Some(key.clone());
                        (book, profiles, mode)
                    })
                    .map_err(|e| match e {
                        cw_core::DbError::WrongKey => OpenError::WrongKey,
                        e => OpenError::Other(e.to_string()),
                    });
                Reply::Opened(result)
            }
            Job::Create { paths, mut passphrase, init, use_keychain } => {
                let made = crate::keystore::create_key(&paths, passphrase.as_deref(), use_keychain);
                if let Some(p) = &mut passphrase {
                    p.zeroize();
                }
                match made {
                    Ok(key) => return self.run(Job::Open { path: paths.db(), key, init: Some(init) }),
                    Err(e) => Reply::Opened(Err(OpenError::Other(e))),
                }
            }
            Job::OpenStored { paths } => match crate::keystore::stored_key(&paths) {
                Ok(key) => return self.run(Job::Open { path: paths.db(), key, init: None }),
                Err(e) => Reply::Opened(Err(OpenError::Other(e))),
            },
            Job::Unlock { paths, mut passphrase } => {
                let res = crate::keystore::passphrase_key(&paths, &passphrase);
                passphrase.zeroize();
                match res {
                    Ok(key) => return self.run(Job::Open { path: paths.db(), key, init: None }),
                    Err(e) => Reply::Opened(Err(e)),
                }
            }
            Job::ChangePassphrase { paths, mut current, mut new, use_keychain } => {
                let Some(db) = &self.db else {
                    if let Some(p) = &mut current {
                        p.zeroize();
                    }
                    if let Some(p) = &mut new {
                        p.zeroize();
                    }
                    return Some(Reply::PassphraseChanged(Err("The ledger isn't open.".into())));
                };
                // Drop cached read-only handle before re-encrypting the file.
                self.ro_conn = None;
                let res = crate::keystore::change_key(&paths, db, current.as_deref(), new.as_deref(), use_keychain);
                if let Some(p) = &mut current {
                    p.zeroize();
                }
                if let Some(p) = &mut new {
                    p.zeroize();
                }
                match res {
                    Ok((key, mode)) => {
                        self.key = Some(key);
                        Reply::PassphraseChanged(Ok(mode))
                    }
                    Err(e) => Reply::PassphraseChanged(Err(e)),
                }
            }
            Job::Persist(cs) => match self.db.as_mut() {
                Some(db) => Reply::Saved(db.persist(&cs).map_err(|e| e.to_string())),
                None => Reply::Saved(Err("The ledger isn't open.".into())),
            },
            Job::Backup { dir, reason } => match (&self.db, &self.key) {
                (Some(db), Some(key)) => Reply::BackedUp(
                    backup::take(db, key, &dir, chrono::Local::now().naive_local(), &reason).map_err(|e| e.to_string()),
                ),
                _ => Reply::BackedUp(Err("The ledger isn't open.".into())),
            },
            Job::DailyBackupIfDue { dir, today } => {
                if !backup::daily_due(&dir, today) {
                    return None;
                }
                match (&self.db, &self.key) {
                    (Some(db), Some(key)) => Reply::BackedUp(
                        backup::take(db, key, &dir, chrono::Local::now().naive_local(), "daily")
                            .map_err(|e| e.to_string()),
                    ),
                    _ => return None,
                }
            }
            Job::ListBackups { dir } => Reply::Backups(backup::list(&dir)),
            Job::Restore { backup: file } => {
                let (Some(path), Some(key)) = (self.path.clone(), self.key.clone()) else {
                    return Some(Reply::Restored(Err("The ledger isn't open.".into())));
                };
                if let Err(e) = backup::verify(&file, &key) {
                    return Some(Reply::Restored(Err(format!(
                        "That backup can't be opened with this ledger's key: {e}"
                    ))));
                }
                // Keep a safety copy, close all handles, swap in the backup, reopen.
                if let Some(db) = &self.db
                    && let Some(dir) = path.parent()
                {
                    let _ = backup::take(
                        db,
                        &key,
                        &dir.join("backups"),
                        chrono::Local::now().naive_local(),
                        "before-restore",
                    );
                }
                self.ro_conn = None;
                self.db = None;
                let r = backup::restore(&file, &path).and_then(|_| Db::open(&path, &key)).and_then(|db| {
                    let book = db.load_book()?;
                    self.db = Some(db);
                    Ok(book)
                });
                Reply::Restored(r.map_err(|e| e.to_string()))
            }
            Job::Rekey { key } => match &self.db {
                Some(db) => {
                    self.ro_conn = None;
                    let r = db.rekey(&key).map_err(|e| e.to_string());
                    if r.is_ok() {
                        self.key = Some(key);
                    }
                    Reply::Rekeyed(r)
                }
                None => Reply::Rekeyed(Err("The ledger isn't open.".into())),
            },
            Job::Ask { question, plan, notes, interpreted_by, currency } => {
                let (Some(path), Some(key)) = (&self.path, &self.key) else {
                    return Some(Reply::Answered(Err("The ledger isn't open.".into())));
                };
                if self.ro_conn.is_none() {
                    match Db::open_read_only(path, key) {
                        Ok(conn) => self.ro_conn = Some(conn),
                        Err(e) => return Some(Reply::Answered(Err(e.to_string()))),
                    }
                }
                let conn = self.ro_conn.as_ref().expect("opened above");
                let r =
                    cw_ask::run(conn, &question, &plan, &currency, &interpreted_by, notes).map_err(|e| e.to_string());
                Reply::Answered(r)
            }
            Job::WriteFile { path, bytes, label } => {
                let result = cw_core::keys::write_atomic(&path, &bytes, label == "settings").map_err(|e| e.to_string());
                Reply::Wrote { label, path, result }
            }
            Job::CleanupLegacy { dir } => {
                let _ = std::fs::remove_file(dir.join("license.json"));
                return None;
            }
            Job::ReadImport { path } => {
                let result = std::fs::metadata(&path)
                    .map_err(|e| e.to_string())
                    .and_then(|meta| {
                        if meta.len() > cw_import::MAX_FILE_BYTES as u64 {
                            return Err(cw_import::ImportError::TooLarge.to_string());
                        }
                        std::fs::read(&path).map_err(|e| e.to_string())
                    })
                    .and_then(|bytes| {
                        if bytes.len() > cw_import::MAX_FILE_BYTES {
                            return Err(cw_import::ImportError::TooLarge.to_string());
                        }
                        let name = crate::paths::file_name(&path);
                        let det = cw_import::detect(&bytes, Some(&name)).map_err(|e| e.to_string())?;
                        Ok((bytes, det))
                    });
                Reply::ImportRead { path, result }
            }
            Job::SaveProfile { profile, account } => match &self.db {
                Some(db) => Reply::Saved(db.save_profile(&profile, account).map_err(|e| e.to_string())),
                None => Reply::Saved(Ok(())),
            },
            _ => return None,
        })
    }
}

fn scan_installed_models(dir: &std::path::Path) -> HashSet<&'static str> {
    cw_llm::MODELS.iter().filter(|m| cw_llm::is_installed(dir, m)).map(|m| m.id).collect()
}

fn ai_run(
    job: Job,
    engine: &mut Option<cw_llm::Engine>,
    http: &mut Option<ureq::Agent>,
    tx: &Sender<Reply>,
    waker: &Arc<Mutex<Option<WakeFn>>>,
    cancel: &Arc<AtomicBool>,
) {
    let send = |r: Reply| {
        let _ = tx.send(r);
        wake(waker);
    };
    match job {
        Job::LoadModel { path, gpu } => {
            let choice = if gpu { cw_llm::GpuChoice::Auto } else { cw_llm::GpuChoice::Off };
            match cw_llm::Engine::load(&path, choice) {
                Ok(e) => {
                    let d = e.describe();
                    *engine = Some(e);
                    send(Reply::ModelLoaded(Ok(d)));
                }
                Err(e) => send(Reply::ModelLoaded(Err(e.to_string()))),
            }
        }
        Job::PlanWithModel { question, prompt, grammar } => {
            let t = std::time::Instant::now();
            let result = match engine.as_ref() {
                Some(e) => e.generate(&prompt, &grammar, 320).map_err(|e| e.to_string()),
                None => Err("The on-device model isn't loaded.".into()),
            };
            send(Reply::Planned { question, result, ms: t.elapsed().as_millis() });
        }
        Job::Download { spec, dir } => {
            cancel.store(false, Ordering::SeqCst);
            let r = cw_llm::download(spec, &dir, |p| {
                let _ = tx.send(Reply::DownloadProgress(p));
                wake(waker);
                !cancel.load(Ordering::SeqCst)
            });
            send(Reply::Downloaded(r.map(|_| spec).map_err(|e| e.to_string())));
        }
        Job::ImportModel { src, dir } => {
            send(Reply::Downloaded(cw_llm::import_file(&src, &dir).map_err(|e| e.to_string())));
        }
        Job::RemoveModel { spec, dir, unload } => {
            if unload {
                *engine = None;
            }
            cw_llm::remove(&dir, spec);
            send(Reply::ModelRemoved(spec));
        }
        Job::RefreshModels { dir } => {
            send(Reply::InstalledModels(scan_installed_models(&dir)));
        }
        Job::CheckUpdate { url } => {
            let agent = http.get_or_insert_with(build_http_agent);
            let r =
                fetch_text(agent, &url).and_then(|text| cw_update::verify_manifest(&text).map_err(|e| e.to_string()));
            send(Reply::UpdateChecked(r));
        }
        _ => {}
    }
}

fn fetch_text(agent: &ureq::Agent, url: &str) -> Result<String, String> {
    let mut resp = agent.get(url).call().map_err(|e| e.to_string())?;
    resp.body_mut().with_config().limit(256 * 1024).read_to_string().map_err(|e| e.to_string())
}
