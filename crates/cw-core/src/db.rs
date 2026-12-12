//! The encrypted SQLite (SQLCipher) database: open, migrate, load into a [`Book`], persist
//! [`ChangeSet`]s, back up, and a separate read-only connection for the Q&A.

use std::collections::BTreeMap;
use std::io::Read;
use std::path::{Path, PathBuf};

use chrono::NaiveDate;
use rusqlite::{Connection, OpenFlags, OptionalExtension, params};
use zeroize::Zeroizing;

use crate::book::{Book, Change, ChangeSet};
use crate::keys::DbKey;
use crate::model::*;
use crate::schema::{MIGRATIONS, QA_READABLE};

#[derive(Debug, thiserror::Error)]
pub enum DbError {
    #[error("The passphrase is wrong, or this isn't a Copperwick database.")]
    WrongKey,
    #[error("The database is damaged: {0}")]
    Corrupt(String),
    #[error("This database was made by a newer version of Copperwick (schema {0}). Update the app to open it.")]
    TooNew(i64),
    #[error("Couldn't read or write the database: {0}")]
    Io(String),
}

impl From<rusqlite::Error> for DbError {
    fn from(e: rusqlite::Error) -> Self {
        if let rusqlite::Error::SqliteFailure(f, _) = &e
            && f.code == rusqlite::ErrorCode::NotADatabase
        {
            return DbError::WrongKey;
        }
        DbError::Io(e.to_string())
    }
}

pub type Result<T> = std::result::Result<T, DbError>;

pub struct Db {
    conn: Connection,
    path: PathBuf,
}

fn key_pragma(conn: &Connection, key: &DbKey) -> Result<()> {
    // A raw 256-bit key skips SQLCipher's own PBKDF2 (passphrases go through Argon2id first).
    let sql = Zeroizing::new(format!("PRAGMA key = \"x'{}'\";", key.hex().as_str()));
    conn.execute_batch(sql.as_str())?;
    Ok(())
}

fn date_str(d: NaiveDate) -> String {
    d.format("%Y-%m-%d").to_string()
}

fn parse_date(s: &str) -> NaiveDate {
    NaiveDate::parse_from_str(s, "%Y-%m-%d").unwrap_or(NaiveDate::MIN)
}

impl Db {
    /// Open (or create) the database at `path` with `key`.
    pub fn open(path: &Path, key: &DbKey) -> Result<Db> {
        let conn = Connection::open(path).map_err(|e| DbError::Io(e.to_string()))?;
        key_pragma(&conn, key)?;
        // Touch the schema: with the wrong key this fails with "file is not a database".
        conn.query_row("SELECT count(*) FROM sqlite_master", [], |r| r.get::<_, i64>(0))?;
        conn.execute_batch(
            "PRAGMA journal_mode = WAL;
             PRAGMA synchronous = NORMAL;
             PRAGMA foreign_keys = ON;
             PRAGMA busy_timeout = 5000;
             PRAGMA temp_store = MEMORY;",
        )?;
        let mut db = Db { conn, path: path.to_path_buf() };
        db.migrate()?;
        Ok(db)
    }

    /// An in-memory database (tests, the sample-data preview).
    pub fn memory() -> Result<Db> {
        let conn = Connection::open_in_memory()?;
        conn.execute_batch("PRAGMA foreign_keys = ON;")?;
        let mut db = Db { conn, path: PathBuf::from(":memory:") };
        db.migrate()?;
        Ok(db)
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    pub fn schema_version(&self) -> Result<i64> {
        Ok(self.conn.query_row("PRAGMA user_version", [], |r| r.get(0))?)
    }

    fn migrate(&mut self) -> Result<()> {
        let current = self.schema_version()?;
        let latest = MIGRATIONS.len() as i64;
        if current > latest {
            return Err(DbError::TooNew(current));
        }
        for (i, sql) in MIGRATIONS.iter().enumerate().skip(current as usize) {
            let tx = self.conn.transaction()?;
            tx.execute_batch(sql)?;
            tx.execute_batch(&format!("PRAGMA user_version = {}", i + 1))?;
            tx.commit()?;
        }
        Ok(())
    }

    /// Change the encryption key (passphrase added, changed or removed).
    pub fn rekey(&self, key: &DbKey) -> Result<()> {
        let sql = Zeroizing::new(format!("PRAGMA rekey = \"x'{}'\";", key.hex().as_str()));
        self.conn.execute_batch(sql.as_str())?;
        Ok(())
    }

    /// Whether the file on disk is really encrypted (the first 16 bytes aren't SQLite's magic).
    pub fn is_encrypted_on_disk(path: &Path) -> bool {
        let Ok(mut f) = std::fs::File::open(path) else { return false };
        let mut head = [0u8; 16];
        f.read_exact(&mut head).is_ok() && &head != b"SQLite format 3\0"
    }

    /// Verify a backup file opens with `key` and holds a readable Copperwick schema, returning its
    /// transaction count without copying the file or loading every row into memory.
    pub fn verify_file(path: &Path, key: &DbKey) -> Result<usize> {
        let conn =
            Connection::open_with_flags(path, OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX)
                .map_err(|e| DbError::Io(e.to_string()))?;
        key_pragma(&conn, key)?;
        conn.execute_batch("PRAGMA query_only = ON;")?;
        let ver: i64 = conn.query_row("PRAGMA user_version", [], |r| r.get(0))?;
        let latest = MIGRATIONS.len() as i64;
        if ver > latest {
            return Err(DbError::TooNew(ver));
        }
        let n: i64 = conn.query_row("SELECT count(*) FROM transactions", [], |r| r.get(0))?;
        Ok(n.max(0) as usize)
    }

    pub fn load_book(&self) -> Result<Book> {
        let mut book = Book::default();
        let c = &self.conn;
        // Read every table from one consistent snapshot under WAL.
        let tx = c.unchecked_transaction()?;

        let mut meta = BTreeMap::new();
        {
            let mut st = tx.prepare("SELECT key, value FROM meta")?;
            for row in st.query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)))? {
                let (k, v) = row?;
                meta.insert(k, v);
            }
        }
        book.meta = meta;

        {
            let mut st = tx.prepare(
                "SELECT id, name, kind, currency, institution, number_masked, on_budget, closed, opening_balance, opening_date, sort FROM accounts",
            )?;
            book.accounts = st
                .query_map([], |r| {
                    Ok(Account {
                        id: r.get(0)?,
                        name: r.get(1)?,
                        kind: AccountKind::parse(&r.get::<_, String>(2)?),
                        currency: r.get(3)?,
                        institution: r.get(4)?,
                        number_masked: r.get(5)?,
                        on_budget: r.get(6)?,
                        closed: r.get(7)?,
                        opening_balance: r.get(8)?,
                        opening_date: r.get::<_, Option<String>>(9)?.map(|s| parse_date(&s)),
                        sort: r.get(10)?,
                    })
                })?
                .collect::<std::result::Result<_, _>>()?;
        }

        {
            let mut st = tx.prepare("SELECT id, name, sort, is_income, hidden FROM category_groups")?;
            book.groups = st
                .query_map([], |r| {
                    Ok(CategoryGroup {
                        id: r.get(0)?,
                        name: r.get(1)?,
                        sort: r.get(2)?,
                        is_income: r.get(3)?,
                        hidden: r.get(4)?,
                    })
                })?
                .collect::<std::result::Result<_, _>>()?;
        }

        {
            let mut st = tx.prepare("SELECT id, group_id, name, sort, hidden, is_income FROM categories")?;
            book.categories = st
                .query_map([], |r| {
                    Ok(Category {
                        id: r.get(0)?,
                        group_id: r.get(1)?,
                        name: r.get(2)?,
                        sort: r.get(3)?,
                        hidden: r.get(4)?,
                        is_income: r.get(5)?,
                    })
                })?
                .collect::<std::result::Result<_, _>>()?;
        }

        {
            let mut st = tx.prepare("SELECT id, name FROM payees")?;
            book.payees = st
                .query_map([], |r| Ok(Payee { id: r.get(0)?, name: r.get(1)? }))?
                .collect::<std::result::Result<_, _>>()?;
        }

        let mut splits: std::collections::HashMap<Id, Vec<Split>> = std::collections::HashMap::new();
        {
            let mut st = tx
                .prepare("SELECT transaction_id, category_id, amount, memo FROM splits ORDER BY transaction_id, idx")?;
            for row in st.query_map([], |r| {
                Ok((r.get::<_, Id>(0)?, Split { category_id: r.get(1)?, amount: r.get(2)?, memo: r.get(3)? }))
            })? {
                let (tid, s) = row?;
                splits.entry(tid).or_default().push(s);
            }
        }

        {
            let mut st = tx.prepare(
                "SELECT id, account_id, date, amount, amount_base, payee_id, raw_payee, memo, category_id, category_source,
                        category_confidence, transfer_id, bank_id, check_number, import_id FROM transactions",
            )?;
            book.txns = st
                .query_map([], |r| {
                    let id: Id = r.get(0)?;
                    Ok(Transaction {
                        id,
                        account_id: r.get(1)?,
                        date: parse_date(&r.get::<_, String>(2)?),
                        amount: r.get(3)?,
                        amount_base: r.get(4)?,
                        payee_id: r.get(5)?,
                        raw_payee: r.get(6)?,
                        memo: r.get(7)?,
                        category_id: r.get(8)?,
                        category_source: CategorySource::parse(&r.get::<_, String>(9)?),
                        category_confidence: r.get::<_, Option<f64>>(10)?.map(|f| f as f32),
                        transfer_id: r.get(11)?,
                        splits: Vec::new(),
                        bank_id: r.get(12)?,
                        check_number: r.get(13)?,
                        import_id: r.get(14)?,
                    })
                })?
                .collect::<std::result::Result<_, _>>()?;
        }
        if !splits.is_empty() {
            for t in &mut book.txns {
                if let Some(s) = splits.remove(&t.id) {
                    t.splits = s;
                }
            }
        }

        {
            let mut st = tx.prepare(
                "SELECT id, enabled, priority, field, op, value, amount_min, amount_max, account_id, set_category_id, set_payee FROM rules",
            )?;
            book.rules = st
                .query_map([], |r| {
                    Ok(Rule {
                        id: r.get(0)?,
                        enabled: r.get(1)?,
                        priority: r.get(2)?,
                        field: MatchField::parse(&r.get::<_, String>(3)?),
                        op: MatchOp::parse(&r.get::<_, String>(4)?),
                        value: r.get(5)?,
                        amount_min: r.get(6)?,
                        amount_max: r.get(7)?,
                        account_id: r.get(8)?,
                        set_category_id: r.get(9)?,
                        set_payee: r.get(10)?,
                    })
                })?
                .collect::<std::result::Result<_, _>>()?;
        }

        {
            let mut st = tx.prepare("SELECT month, category_id, amount FROM budgets")?;
            for row in st.query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, Id>(1)?, r.get::<_, i64>(2)?)))? {
                let (m, cat, amt) = row?;
                if let Some(m) = Month::parse(&m) {
                    book.budgets.insert((m, cat), amt);
                }
            }
        }

        {
            let mut st =
                tx.prepare("SELECT id, name, kind, target, target_date, category_id, account_id, archived FROM goals")?;
            book.goals = st
                .query_map([], |r| {
                    Ok(Goal {
                        id: r.get(0)?,
                        name: r.get(1)?,
                        kind: GoalKind::parse(&r.get::<_, String>(2)?),
                        target: r.get(3)?,
                        target_date: r.get::<_, Option<String>>(4)?.map(|s| parse_date(&s)),
                        category_id: r.get(5)?,
                        account_id: r.get(6)?,
                        archived: r.get(7)?,
                    })
                })?
                .collect::<std::result::Result<_, _>>()?;
        }

        {
            let mut st = tx.prepare(
                "SELECT id, name, payee_id, account_id, category_id, amount, currency, cadence, next_date, status, detected, remind FROM recurring",
            )?;
            book.recurring = st
                .query_map([], |r| {
                    Ok(Recurring {
                        id: r.get(0)?,
                        name: r.get(1)?,
                        payee_id: r.get(2)?,
                        account_id: r.get(3)?,
                        category_id: r.get(4)?,
                        amount: r.get(5)?,
                        currency: r.get(6)?,
                        cadence: Cadence::parse(&r.get::<_, String>(7)?),
                        next_date: parse_date(&r.get::<_, String>(8)?),
                        status: RecurringStatus::parse(&r.get::<_, String>(9)?),
                        detected: r.get(10)?,
                        remind: r.get(11)?,
                    })
                })?
                .collect::<std::result::Result<_, _>>()?;
        }

        {
            let mut st = tx.prepare("SELECT currency, date, rate FROM rates")?;
            book.rates = st
                .query_map([], |r| {
                    Ok(Rate { currency: r.get(0)?, date: parse_date(&r.get::<_, String>(1)?), rate: r.get(2)? })
                })?
                .collect::<std::result::Result<_, _>>()?;
        }

        {
            let mut st = tx.prepare("SELECT id, account_id, date, value FROM valuations")?;
            book.valuations = st
                .query_map([], |r| {
                    Ok(Valuation {
                        id: r.get(0)?,
                        account_id: r.get(1)?,
                        date: parse_date(&r.get::<_, String>(2)?),
                        value: r.get(3)?,
                    })
                })?
                .collect::<std::result::Result<_, _>>()?;
        }

        {
            let mut st =
                tx.prepare("SELECT id, account_id, file_name, format, imported_at, rows, added, skipped FROM imports")?;
            book.imports = st
                .query_map([], |r| {
                    Ok(ImportRecord {
                        id: r.get(0)?,
                        account_id: r.get(1)?,
                        file_name: r.get(2)?,
                        format: r.get(3)?,
                        imported_at: r.get(4)?,
                        rows: r.get(5)?,
                        added: r.get(6)?,
                        skipped: r.get(7)?,
                    })
                })?
                .collect::<std::result::Result<_, _>>()?;
        }

        tx.commit()?;
        book.reindex();
        Ok(book)
    }

    /// Write a change set in one transaction.
    pub fn persist(&mut self, changes: &ChangeSet) -> Result<()> {
        if changes.is_empty() {
            return Ok(());
        }
        let tx = self.conn.transaction()?;
        // Foreign keys are checked at commit so a change set can create a category and use it
        // in any order.
        tx.execute_batch("PRAGMA defer_foreign_keys = ON;")?;
        for c in &changes.0 {
            persist_one(&tx, c)?;
        }
        tx.commit()?;
        Ok(())
    }

    pub fn save_profile(&self, profile: &cw_import::Profile, account_id: Option<Id>) -> Result<()> {
        let json = serde_json::to_string(&profile.layout).map_err(|e| DbError::Io(e.to_string()))?;
        self.conn.execute(
            "INSERT INTO import_profiles (fingerprint, name, layout_json, account_id, updated_at)
             VALUES (?1, ?2, ?3, ?4, datetime('now'))
             ON CONFLICT(fingerprint) DO UPDATE SET name = excluded.name, layout_json = excluded.layout_json,
                 account_id = excluded.account_id, updated_at = excluded.updated_at",
            params![profile.fingerprint, profile.name, json, account_id],
        )?;
        Ok(())
    }

    pub fn load_profiles(&self) -> Result<Vec<(cw_import::Profile, Option<Id>)>> {
        let mut st = self.conn.prepare("SELECT fingerprint, name, layout_json, account_id FROM import_profiles")?;
        let rows = st.query_map([], |r| {
            Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?, r.get::<_, String>(2)?, r.get::<_, Option<Id>>(3)?))
        })?;
        let mut out = Vec::new();
        for row in rows {
            let (fingerprint, name, json, account) = row?;
            if let Ok(layout) = serde_json::from_str(&json) {
                out.push((cw_import::Profile { fingerprint, name, layout }, account));
            }
        }
        Ok(out)
    }

    pub fn profile(&self, fingerprint: &str) -> Result<Option<(cw_import::Profile, Option<Id>)>> {
        let row = self
            .conn
            .query_row(
                "SELECT name, layout_json, account_id FROM import_profiles WHERE fingerprint = ?1",
                [fingerprint],
                |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?, r.get::<_, Option<Id>>(2)?)),
            )
            .optional()?;
        Ok(row.and_then(|(name, json, account)| {
            serde_json::from_str(&json)
                .ok()
                .map(|layout| (cw_import::Profile { fingerprint: fingerprint.to_string(), name, layout }, account))
        }))
    }

    /// An encrypted copy of the whole database at `dest` (same key unless `key` is given).
    pub fn backup_to(&self, dest: &Path, key: &DbKey) -> Result<()> {
        if dest.exists() {
            std::fs::remove_file(dest).map_err(|e| DbError::Io(e.to_string()))?;
        }
        let dest_s = dest.to_string_lossy().replace('\'', "''");
        let attach_sql =
            Zeroizing::new(format!("ATTACH DATABASE '{dest_s}' AS cw_backup KEY \"x'{}'\";", key.hex().as_str()));
        self.conn.execute_batch(attach_sql.as_str())?;
        let export_res = self.conn.execute_batch("SELECT sqlcipher_export('cw_backup');");
        let detach_res = self.conn.execute_batch("DETACH DATABASE cw_backup;");
        export_res?;
        detach_res?;
        // sqlcipher_export copies data and schema but not user_version.
        let check = Connection::open(dest).map_err(|e| DbError::Io(e.to_string()))?;
        key_pragma(&check, key)?;
        check.execute_batch(&format!("PRAGMA user_version = {};", self.schema_version()?))?;
        Ok(())
    }

    /// A plain SQL connection (tests).
    pub fn conn(&self) -> &Connection {
        &self.conn
    }

    /// A separate **read-only** connection for the plain-English Q&A: opened read-only, with
    /// `query_only` on and an authorizer that allows nothing but `SELECT`s that read the `qa_*`
    /// views (and the tables behind them) and a short list of pure functions.
    pub fn open_read_only(path: &Path, key: &DbKey) -> Result<Connection> {
        let mut conn =
            Connection::open_with_flags(path, OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX)
                .map_err(|e| DbError::Io(e.to_string()))?;
        key_pragma(&conn, key)?;
        conn.execute_batch("PRAGMA query_only = ON;")?;
        install_read_only_authorizer(&mut conn)?;
        Ok(conn)
    }

    /// The same guards on an existing connection to the same file (used with in-memory tests).
    pub fn read_only_view_of_memory(&self) -> &Connection {
        &self.conn
    }
}

/// Functions a Q&A query may call.
const QA_FUNCTIONS: &[&str] = &[
    "sum",
    "total",
    "count",
    "avg",
    "min",
    "max",
    "abs",
    "round",
    "coalesce",
    "ifnull",
    "nullif",
    "lower",
    "upper",
    "substr",
    "substring",
    "length",
    "instr",
    "like",
    "strftime",
    "date",
    "julianday",
    "cast",
    "printf",
    "iif",
    "trim",
];

pub fn install_read_only_authorizer(conn: &mut Connection) -> Result<()> {
    use rusqlite::hooks::{AuthAction, AuthContext, Authorization};
    conn.authorizer(Some(|ctx: AuthContext<'_>| match ctx.action {
        AuthAction::Select => Authorization::Allow,
        AuthAction::Read { table_name, .. } => {
            // Reads inside one of the allowed views are fine (SQLite reports the view as the
            // accessor); direct reads must name an allowed view.
            let via_view = ctx.accessor.is_some_and(|v| QA_READABLE.contains(&v));
            if via_view || QA_READABLE.contains(&table_name) { Authorization::Allow } else { Authorization::Deny }
        }
        AuthAction::Function { function_name } => {
            if QA_FUNCTIONS.iter().any(|f| f.eq_ignore_ascii_case(function_name)) {
                Authorization::Allow
            } else {
                Authorization::Deny
            }
        }
        // `query_only` and setting the key are the only pragmas, and they ran before this hook.
        _ => Authorization::Deny,
    }))?;
    Ok(())
}

fn exec_cached<P: rusqlite::Params>(tx: &rusqlite::Transaction<'_>, sql: &str, p: P) -> Result<()> {
    let mut stmt = tx.prepare_cached(sql)?;
    stmt.execute(p)?;
    Ok(())
}

fn persist_one(tx: &rusqlite::Transaction<'_>, c: &Change) -> Result<()> {
    match c {
        Change::Account(a) => {
            exec_cached(
                tx,
                "INSERT INTO accounts (id, name, kind, currency, institution, number_masked, on_budget, closed, opening_balance, opening_date, sort)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)
                 ON CONFLICT(id) DO UPDATE SET name=excluded.name, kind=excluded.kind, currency=excluded.currency,
                   institution=excluded.institution, number_masked=excluded.number_masked, on_budget=excluded.on_budget,
                   closed=excluded.closed, opening_balance=excluded.opening_balance, opening_date=excluded.opening_date, sort=excluded.sort",
                params![
                    a.id,
                    a.name,
                    a.kind.as_str(),
                    a.currency,
                    a.institution,
                    a.number_masked,
                    a.on_budget,
                    a.closed,
                    a.opening_balance,
                    a.opening_date.map(date_str),
                    a.sort
                ],
            )?;
        }
        Change::AccountDeleted(id) => {
            exec_cached(tx, "DELETE FROM valuations WHERE account_id = ?1", [id])?;
            exec_cached(tx, "DELETE FROM accounts WHERE id = ?1", [id])?;
        }
        Change::Group(g) => {
            exec_cached(
                tx,
                "INSERT INTO category_groups (id, name, sort, is_income, hidden) VALUES (?1, ?2, ?3, ?4, ?5)
                 ON CONFLICT(id) DO UPDATE SET name=excluded.name, sort=excluded.sort, is_income=excluded.is_income, hidden=excluded.hidden",
                params![g.id, g.name, g.sort, g.is_income, g.hidden],
            )?;
        }
        Change::GroupDeleted(id) => {
            exec_cached(tx, "DELETE FROM category_groups WHERE id = ?1", [id])?;
        }
        Change::Category(cat) => {
            exec_cached(
                tx,
                "INSERT INTO categories (id, group_id, name, sort, hidden, is_income) VALUES (?1, ?2, ?3, ?4, ?5, ?6)
                 ON CONFLICT(id) DO UPDATE SET group_id=excluded.group_id, name=excluded.name, sort=excluded.sort,
                   hidden=excluded.hidden, is_income=excluded.is_income",
                params![cat.id, cat.group_id, cat.name, cat.sort, cat.hidden, cat.is_income],
            )?;
        }
        Change::CategoryDeleted(id) => {
            exec_cached(tx, "DELETE FROM budgets WHERE category_id = ?1", [id])?;
            exec_cached(tx, "DELETE FROM categories WHERE id = ?1", [id])?;
        }
        Change::Payee(p) => {
            exec_cached(
                tx,
                "INSERT INTO payees (id, name) VALUES (?1, ?2) ON CONFLICT(id) DO UPDATE SET name=excluded.name",
                params![p.id, p.name],
            )?;
        }
        Change::PayeeDeleted(id) => {
            exec_cached(tx, "UPDATE transactions SET payee_id = NULL WHERE payee_id = ?1", [id])?;
            exec_cached(tx, "DELETE FROM payees WHERE id = ?1", [id])?;
        }
        Change::Txn(t) => {
            exec_cached(
                tx,
                "INSERT INTO transactions (id, account_id, date, amount, amount_base, payee_id, raw_payee, memo, category_id,
                    category_source, category_confidence, transfer_id, bank_id, check_number, import_id)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15)
                 ON CONFLICT(id) DO UPDATE SET account_id=excluded.account_id, date=excluded.date, amount=excluded.amount,
                   amount_base=excluded.amount_base, payee_id=excluded.payee_id, raw_payee=excluded.raw_payee, memo=excluded.memo,
                   category_id=excluded.category_id, category_source=excluded.category_source,
                   category_confidence=excluded.category_confidence, transfer_id=excluded.transfer_id, bank_id=excluded.bank_id,
                   check_number=excluded.check_number, import_id=excluded.import_id",
                params![
                    t.id,
                    t.account_id,
                    date_str(t.date),
                    t.amount,
                    t.amount_base,
                    t.payee_id,
                    t.raw_payee,
                    t.memo,
                    t.category_id,
                    t.category_source.as_str(),
                    t.category_confidence.map(|f| f as f64),
                    t.transfer_id,
                    t.bank_id,
                    t.check_number,
                    t.import_id
                ],
            )?;
            exec_cached(tx, "DELETE FROM splits WHERE transaction_id = ?1", [t.id])?;
            if !t.splits.is_empty() {
                let mut stmt = tx.prepare_cached(
                    "INSERT INTO splits (transaction_id, idx, category_id, amount, memo) VALUES (?1, ?2, ?3, ?4, ?5)",
                )?;
                for (i, s) in t.splits.iter().enumerate() {
                    stmt.execute(params![t.id, i as i64, s.category_id, s.amount, s.memo])?;
                }
            }
        }
        Change::TxnDeleted(id) => {
            exec_cached(tx, "DELETE FROM splits WHERE transaction_id = ?1", [id])?;
            exec_cached(tx, "DELETE FROM transactions WHERE id = ?1", [id])?;
        }
        Change::Rule(r) => {
            exec_cached(
                tx,
                "INSERT INTO rules (id, enabled, priority, field, op, value, amount_min, amount_max, account_id, set_category_id, set_payee)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)
                 ON CONFLICT(id) DO UPDATE SET enabled=excluded.enabled, priority=excluded.priority, field=excluded.field, op=excluded.op,
                   value=excluded.value, amount_min=excluded.amount_min, amount_max=excluded.amount_max, account_id=excluded.account_id,
                   set_category_id=excluded.set_category_id, set_payee=excluded.set_payee",
                params![
                    r.id,
                    r.enabled,
                    r.priority,
                    r.field.as_str(),
                    r.op.as_str(),
                    r.value,
                    r.amount_min,
                    r.amount_max,
                    r.account_id,
                    r.set_category_id,
                    r.set_payee
                ],
            )?;
        }
        Change::RuleDeleted(id) => {
            exec_cached(tx, "DELETE FROM rules WHERE id = ?1", [id])?;
        }
        Change::Budget { month, category_id, amount } => match amount {
            Some(a) => {
                exec_cached(
                    tx,
                    "INSERT INTO budgets (month, category_id, amount) VALUES (?1, ?2, ?3)
                     ON CONFLICT(month, category_id) DO UPDATE SET amount=excluded.amount",
                    params![month.key(), category_id, a],
                )?;
            }
            None => {
                exec_cached(
                    tx,
                    "DELETE FROM budgets WHERE month = ?1 AND category_id = ?2",
                    params![month.key(), category_id],
                )?;
            }
        },
        Change::Goal(g) => {
            exec_cached(
                tx,
                "INSERT INTO goals (id, name, kind, target, target_date, category_id, account_id, archived)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)
                 ON CONFLICT(id) DO UPDATE SET name=excluded.name, kind=excluded.kind, target=excluded.target,
                   target_date=excluded.target_date, category_id=excluded.category_id, account_id=excluded.account_id, archived=excluded.archived",
                params![g.id, g.name, g.kind.as_str(), g.target, g.target_date.map(date_str), g.category_id, g.account_id, g.archived],
            )?;
        }
        Change::GoalDeleted(id) => {
            exec_cached(tx, "DELETE FROM goals WHERE id = ?1", [id])?;
        }
        Change::Recurring(r) => {
            exec_cached(
                tx,
                "INSERT INTO recurring (id, name, payee_id, account_id, category_id, amount, currency, cadence, next_date, status, detected, remind)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12)
                 ON CONFLICT(id) DO UPDATE SET name=excluded.name, payee_id=excluded.payee_id, account_id=excluded.account_id,
                   category_id=excluded.category_id, amount=excluded.amount, currency=excluded.currency, cadence=excluded.cadence,
                   next_date=excluded.next_date, status=excluded.status, detected=excluded.detected, remind=excluded.remind",
                params![
                    r.id,
                    r.name,
                    r.payee_id,
                    r.account_id,
                    r.category_id,
                    r.amount,
                    r.currency,
                    r.cadence.as_str(),
                    date_str(r.next_date),
                    r.status.as_str(),
                    r.detected,
                    r.remind
                ],
            )?;
        }
        Change::RecurringDeleted(id) => {
            exec_cached(tx, "DELETE FROM recurring WHERE id = ?1", [id])?;
        }
        Change::Rate(r) => {
            exec_cached(
                tx,
                "INSERT INTO rates (currency, date, rate) VALUES (?1, ?2, ?3)
                 ON CONFLICT(currency, date) DO UPDATE SET rate=excluded.rate",
                params![r.currency, date_str(r.date), r.rate],
            )?;
        }
        Change::RateDeleted { currency, date } => {
            exec_cached(tx, "DELETE FROM rates WHERE currency = ?1 AND date = ?2", params![currency, date_str(*date)])?;
        }
        Change::Valuation(v) => {
            exec_cached(
                tx,
                "INSERT INTO valuations (id, account_id, date, value) VALUES (?1, ?2, ?3, ?4)
                 ON CONFLICT(id) DO UPDATE SET account_id=excluded.account_id, date=excluded.date, value=excluded.value",
                params![v.id, v.account_id, date_str(v.date), v.value],
            )?;
        }
        Change::ValuationDeleted(id) => {
            exec_cached(tx, "DELETE FROM valuations WHERE id = ?1", [id])?;
        }
        Change::Import(i) => {
            exec_cached(
                tx,
                "INSERT INTO imports (id, account_id, file_name, format, imported_at, rows, added, skipped)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)
                 ON CONFLICT(id) DO UPDATE SET account_id=excluded.account_id, file_name=excluded.file_name, format=excluded.format,
                   imported_at=excluded.imported_at, rows=excluded.rows, added=excluded.added, skipped=excluded.skipped",
                params![i.id, i.account_id, i.file_name, i.format, i.imported_at, i.rows, i.added, i.skipped],
            )?;
        }
        Change::ImportDeleted(id) => {
            exec_cached(tx, "DELETE FROM imports WHERE id = ?1", [id])?;
        }
        Change::Meta { key, value } => match value {
            Some(v) => {
                exec_cached(
                    tx,
                    "INSERT INTO meta (key, value) VALUES (?1, ?2) ON CONFLICT(key) DO UPDATE SET value=excluded.value",
                    params![key, v],
                )?;
            }
            None => {
                exec_cached(tx, "DELETE FROM meta WHERE key = ?1", [key])?;
            }
        },
    }
    Ok(())
}
