//! Copperwick's ledger.
//!
//! - [`db`]: the encrypted SQLite database (SQLCipher).
//! - [`Book`]: the whole ledger in memory; [`Command`]s change it and return what to persist.
//! - [`budget`], [`reports`], [`recurring`], [`networth`]: derived views.
//! - [`categorize`] and [`rules`]: the on-device categoriser and user rules.
//! - [`importer`]: from parsed bank files to ledger changes.
//! - [`sample`]: a realistic sample household for the first run.
//! - [`export`] and [`backup`]: CSV/JSON export and rotating encrypted backups.

#![forbid(unsafe_code)]

pub mod backup;
pub mod book;
pub mod budget;
pub mod categorize;
pub mod command;
pub mod db;
pub mod defaults;
pub mod export;
pub mod importer;
pub mod keys;
pub mod model;
pub mod money;
pub mod networth;
pub mod recurring;
pub mod reports;
pub mod rules;
pub mod sample;
pub mod schema;

pub use book::{Book, Change, ChangeSet, Table};
pub use command::{Applied, Command, CommandError, NewAccount, NewTxn, TxnEdit};
pub use db::{Db, DbError};
pub use keys::{DbKey, KdfParams, KeyInfo, KeyMode};
pub use model::*;
pub use money::{Money, format_compact, format_minor, parse_amount};
pub use rusqlite::Connection as ReadOnlyConnection;
