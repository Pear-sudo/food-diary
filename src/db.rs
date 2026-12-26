use std::fs::OpenOptions;
use std::io;
use std::path::Path;
use std::sync::{Arc, Mutex, PoisonError};

use jiff::Timestamp;
use rusqlite::{Connection, Row, params};

use crate::error::{ApiError, ApiResult};

/// Applied in order; the position of the last one applied is SQLite's `user_version`.
/// Never edit an entry that has shipped: append a new one.
const MIGRATIONS: &[&str] = &[
    include_str!("../migrations/001_initial.sql"),
    include_str!("../migrations/002_second_bristol_type.sql"),
    include_str!("../migrations/003_demo_accounts.sql"),
];

type BoxError = Box<dyn std::error::Error + Send + Sync>;

/// One connection behind a mutex. Queries here take microseconds and SQLite allows a
/// single writer anyway, so a pool would add complexity without adding throughput.
#[derive(Clone)]
pub struct Db(Arc<Mutex<Connection>>);

impl Db {
    pub fn open(path: &Path) -> Result<Self, BoxError> {
        // Created up front so that it is private from its first byte. SQLite gives the
        // -wal and -shm files the same permissions as the database.
        private_file(OpenOptions::new().append(true).create(true), path)?;
        let mut conn = Connection::open(path)?;
        conn.busy_timeout(std::time::Duration::from_secs(5))?;
        conn.pragma_update(None, "journal_mode", "WAL")?;
        conn.pragma_update(None, "foreign_keys", true)?;
        // Overwrite deleted rows, so a deleted entry is not still readable in the file.
        conn.pragma_update(None, "secure_delete", true)?;
        migrate(&mut conn)?;
        Ok(Self(Arc::new(Mutex::new(conn))))
    }

    /// Runs `work` in a transaction off the async threads. Returning an error, or
    /// panicking, rolls everything back.
    pub async fn run<T, F>(&self, work: F) -> ApiResult<T>
    where
        T: Send + 'static,
        F: FnOnce(&Connection) -> ApiResult<T> + Send + 'static,
    {
        let db = self.clone();
        tokio::task::spawn_blocking(move || db.run_blocking(work))
            .await
            .map_err(ApiError::internal)?
    }

    pub fn run_blocking<T>(&self, work: impl FnOnce(&Connection) -> ApiResult<T>) -> ApiResult<T> {
        let mut conn = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        let tx = conn.transaction()?;
        let value = work(&tx)?;
        tx.commit()?;
        Ok(value)
    }

    /// Writes a consistent copy while the server may be running. Copying the file by
    /// hand can miss changes that are still in the write-ahead log.
    pub fn backup(&self, target: &Path) -> Result<(), BoxError> {
        let name = target.to_str().ok_or("the backup path must be valid UTF-8")?;
        private_file(OpenOptions::new().write(true).create_new(true), target)?;
        let conn = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        conn.execute("VACUUM INTO ?1", params![name])?;
        Ok(())
    }
}

fn private_file(options: &mut OpenOptions, path: &Path) -> io::Result<()> {
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(options, 0o600);
    options.open(path).map(drop)
}

fn migrate(conn: &mut Connection) -> Result<(), BoxError> {
    let tx = conn.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
    let version: u32 = tx.pragma_query_value(None, "user_version", |row| row.get(0))?;
    let version = version as usize;
    if version > MIGRATIONS.len() {
        return Err("this database was created by a newer version of food-diary".into());
    }
    for migration in &MIGRATIONS[version..] {
        tx.execute_batch(migration)?;
    }
    tx.pragma_update(None, "user_version", MIGRATIONS.len() as u32)?;
    tx.commit()?;
    Ok(())
}

pub fn new_id() -> String {
    uuid::Uuid::new_v4().to_string()
}

pub fn now() -> i64 {
    Timestamp::now().as_microsecond()
}

/// Reads a timestamp column.
pub fn timestamp(row: &Row, column: &str) -> rusqlite::Result<Timestamp> {
    let micros: i64 = row.get(column)?;
    Timestamp::from_microsecond(micros).map_err(|e| {
        rusqlite::Error::FromSqlConversionFailure(0, rusqlite::types::Type::Integer, Box::new(e))
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_older_diary_is_upgraded_with_its_entries_intact() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("old.db");
        let old = Connection::open(&path).unwrap();
        old.execute_batch(MIGRATIONS[0]).unwrap();
        old.execute_batch(
            "PRAGMA user_version = 1;
             INSERT INTO users VALUES ('u', 'alice', 'hash', NULL, 1);
             INSERT INTO stool_entries VALUES ('s', 'u', 5, 7, 3, 1, 'note', 6);",
        )
        .unwrap();
        drop(old);

        // Opening it twice also shows that a finished upgrade is not repeated.
        for _ in 0..2 {
            let db = Db::open(&path).unwrap();
            let row = db.run_blocking(|conn| {
                let sql = "SELECT occurred_at, bristol_type, bristol_type_2, urgency, had_blood,
                                  notes, created_at FROM stool_entries";
                Ok(conn.query_row(sql, [], |r| {
                    let second: Option<i64> = r.get(2)?;
                    let notes: String = r.get(5)?;
                    let numbers: [i64; 5] = [r.get(0)?, r.get(1)?, r.get(3)?, r.get(4)?, r.get(6)?];
                    Ok((numbers, second, notes))
                })?)
            });
            assert_eq!(row.unwrap(), ([5, 7, 3, 1, 6], None, "note".to_owned()));
        }
    }
}
