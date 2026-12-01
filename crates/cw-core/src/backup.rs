//! Automatic local backups: encrypted copies of the database in a `backups` folder, taken at
//! launch (at most once a day) and before risky operations (imports, restores), pruned to the
//! newest 10 plus one per month for six months.

use std::path::{Path, PathBuf};

use chrono::{NaiveDate, NaiveDateTime};

use crate::db::{Db, DbError};
use crate::keys::DbKey;

pub const BACKUP_EXT: &str = "cwbackup";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BackupFile {
    pub path: PathBuf,
    pub taken: NaiveDateTime,
    pub reason: String,
    pub bytes: u64,
}

fn parse_name(name: &str) -> Option<(NaiveDateTime, String)> {
    // copperwick-20261128-093000-daily.cwbackup
    let stem = name.strip_prefix("copperwick-")?.strip_suffix(&format!(".{BACKUP_EXT}"))?;
    let mut parts = stem.splitn(3, '-');
    let date = parts.next()?;
    let time = parts.next()?;
    let reason = parts.next().unwrap_or("manual").to_string();
    let dt = NaiveDateTime::parse_from_str(&format!("{date}{time}"), "%Y%m%d%H%M%S").ok()?;
    Some((dt, reason))
}

pub fn list(dir: &Path) -> Vec<BackupFile> {
    let Ok(entries) = std::fs::read_dir(dir) else { return vec![] };
    let mut out: Vec<BackupFile> = entries
        .flatten()
        .filter_map(|e| {
            let name = e.file_name().to_string_lossy().to_string();
            let (taken, reason) = parse_name(&name)?;
            let bytes = e.metadata().map(|m| m.len()).unwrap_or(0);
            Some(BackupFile { path: e.path(), taken, reason, bytes })
        })
        .collect();
    out.sort_by_key(|a| std::cmp::Reverse(a.taken));
    out
}

/// Take a backup now. `reason` is a short word: `daily`, `import`, `restore`, `manual`.
pub fn take(db: &Db, key: &DbKey, dir: &Path, now: NaiveDateTime, reason: &str) -> Result<BackupFile, DbError> {
    std::fs::create_dir_all(dir).map_err(|e| DbError::Io(e.to_string()))?;
    let reason: String = reason.chars().filter(|c| c.is_ascii_alphanumeric()).collect();
    let name = format!("copperwick-{}-{}.{BACKUP_EXT}", now.format("%Y%m%d-%H%M%S"), reason);
    let path = dir.join(name);
    db.backup_to(&path, key)?;
    let bytes = std::fs::metadata(&path).map(|m| m.len()).unwrap_or(0);
    prune(dir);
    Ok(BackupFile { path, taken: now, reason, bytes })
}

/// Whether a daily backup is due (none yet today).
pub fn daily_due(dir: &Path, today: NaiveDate) -> bool {
    !list(dir).iter().any(|b| b.taken.date() == today)
}

/// Keep the newest 10, plus the newest of each of the last six months.
pub fn prune(dir: &Path) {
    let all = list(dir);
    let mut keep: Vec<&BackupFile> = all.iter().take(10).collect();
    let mut months: Vec<(i32, u32)> = vec![];
    for b in &all {
        use chrono::Datelike;
        let key = (b.taken.date().year(), b.taken.date().month());
        if !months.contains(&key) && months.len() < 6 {
            months.push(key);
            keep.push(b);
        }
    }
    for b in &all {
        if !keep.iter().any(|k| k.path == b.path) {
            let _ = std::fs::remove_file(&b.path);
        }
    }
}

/// Check that a backup opens with `key` and holds a Copperwick ledger.
pub fn verify(path: &Path, key: &DbKey) -> Result<usize, DbError> {
    let tmp = std::env::temp_dir().join(format!("cw-verify-{}.db", rand::random::<u64>()));
    std::fs::copy(path, &tmp).map_err(|e| DbError::Io(e.to_string()))?;
    let result = Db::open(&tmp, key).and_then(|db| db.load_book().map(|b| b.txns.len()));
    for suffix in ["", "-wal", "-shm"] {
        let _ = std::fs::remove_file(format!("{}{suffix}", tmp.display()));
    }
    result
}

/// Replace the database at `db_path` with the backup at `backup` (the caller has closed the
/// database). The current file is kept as `<name>.before-restore`.
pub fn restore(backup: &Path, db_path: &Path) -> Result<(), DbError> {
    let before = db_path.with_extension("before-restore");
    if db_path.exists() {
        std::fs::copy(db_path, &before).map_err(|e| DbError::Io(e.to_string()))?;
    }
    for suffix in ["-wal", "-shm"] {
        let _ = std::fs::remove_file(format!("{}{suffix}", db_path.display()));
    }
    let tmp = db_path.with_extension("restoring");
    std::fs::copy(backup, &tmp).map_err(|e| DbError::Io(e.to_string()))?;
    std::fs::rename(&tmp, db_path).map_err(|e| DbError::Io(e.to_string()))?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::Db;
    use crate::sample;

    #[test]
    fn backups_are_encrypted_copies_that_restore() {
        let dir = tempfile::tempdir().unwrap();
        let db_path = dir.path().join("ledger.db");
        let key = DbKey::random();
        let mut db = Db::open(&db_path, &key).unwrap();
        let changes = sample::changes(sample::SampleOptions::default());
        db.persist(&changes).unwrap();
        let n = db.load_book().unwrap().txns.len();

        let bdir = dir.path().join("backups");
        let now = NaiveDateTime::parse_from_str("2026-11-28 09:30:00", "%Y-%m-%d %H:%M:%S").unwrap();
        let b = take(&db, &key, &bdir, now, "daily").unwrap();
        assert!(Db::is_encrypted_on_disk(&b.path));
        assert_eq!(verify(&b.path, &key).unwrap(), n);
        assert!(matches!(verify(&b.path, &DbKey::random()), Err(DbError::WrongKey)));
        assert!(!daily_due(&bdir, now.date()));
        assert!(daily_due(&bdir, now.date().succ_opt().unwrap()));

        // Wreck the ledger, then restore.
        db.persist(&crate::book::ChangeSet(vec![crate::book::Change::TxnDeleted(1)])).unwrap();
        drop(db);
        restore(&b.path, &db_path).unwrap();
        let db = Db::open(&db_path, &key).unwrap();
        assert_eq!(db.load_book().unwrap().txns.len(), n);
    }

    #[test]
    fn prune_keeps_recent_and_monthly() {
        let dir = tempfile::tempdir().unwrap();
        for i in 0..30 {
            let d = NaiveDate::from_ymd_opt(2026, 1, 1).unwrap() + chrono::Duration::days(i * 9);
            let name = format!("copperwick-{}-120000-daily.{BACKUP_EXT}", d.format("%Y%m%d"));
            std::fs::write(dir.path().join(name), b"x").unwrap();
        }
        prune(dir.path());
        let left = list(dir.path());
        assert!(left.len() <= 16 && left.len() >= 10, "{}", left.len());
    }
}
