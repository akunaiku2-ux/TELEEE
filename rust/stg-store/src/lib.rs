#![forbid(unsafe_code)]

//! Hybrid SQLite + SurrealKV storage foundation and G0 feasibility spike.
//!
//! SQLite holds non-secret relational metadata. SurrealKV holds bounded
//! versioned transfer state. Secret sessions and keys must be encrypted before
//! they cross either backend; this module does not log or persist plaintext
//! credentials.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

use rusqlite::{Connection, params};
use surrealkv::{Durability, Tree, TreeBuilder};

pub const SCHEMA_VERSION: u32 = 1;
pub const KV_VERSION_RETENTION_NS: u64 = 60_000_000_000;
static NEXT_TEMP_DIR: AtomicU64 = AtomicU64::new(0);

#[derive(Debug, thiserror::Error)]
pub enum StoreError {
    #[error("SQLite operation failed: {0}")]
    Sqlite(String),
    #[error("SurrealKV operation failed: {0}")]
    Kv(String),
    #[error("storage I/O operation failed: {0}")]
    Io(String),
    #[error("storage async runtime failed: {0}")]
    Runtime(String),
    #[error("storage integrity check failed")]
    Integrity,
    #[error("unsupported storage schema version")]
    UnsupportedSchemaVersion,
}

fn sqlite_error(error: rusqlite::Error) -> StoreError {
    StoreError::Sqlite(error.to_string())
}

fn kv_error(error: surrealkv::Error) -> StoreError {
    StoreError::Kv(error.to_string())
}

fn io_error(error: std::io::Error) -> StoreError {
    StoreError::Io(error.to_string())
}

/// Opens and migrates the non-secret relational schema.
pub fn open_sqlite(path: &Path) -> Result<Connection, StoreError> {
    let connection = Connection::open(path).map_err(sqlite_error)?;
    connection
        .execute_batch(
            "PRAGMA foreign_keys = ON;\n\
             PRAGMA journal_mode = WAL;\n\
             CREATE TABLE IF NOT EXISTS schema_meta (\n\
                 version INTEGER NOT NULL\n\
             );\n\
             CREATE TABLE IF NOT EXISTS accounts (\n\
                 account_id BLOB PRIMARY KEY,\n\
                 owner_kind INTEGER NOT NULL,\n\
                 owner_id INTEGER NOT NULL,\n\
                 dc_id INTEGER NOT NULL,\n\
                 environment INTEGER NOT NULL,\n\
                 safe_read_only INTEGER NOT NULL DEFAULT 0\n\
             );\n\
             CREATE TABLE IF NOT EXISTS catalog_items (\n\
                 account_id BLOB NOT NULL,\n\
                 item_id BLOB NOT NULL,\n\
                 parent_id BLOB,\n\
                 title TEXT NOT NULL,\n\
                 PRIMARY KEY (account_id, item_id)\n\
             );\n\
             CREATE VIRTUAL TABLE IF NOT EXISTS catalog_fts USING fts5(\n\
                 title, body, tokenize='trigram'\n\
             );",
        )
        .map_err(sqlite_error)?;
    let (count, min_version, max_version) = connection
        .query_row(
            "SELECT COUNT(*), COALESCE(MIN(version), 0), COALESCE(MAX(version), 0) FROM schema_meta",
            [],
            |row| {
                Ok((
                    row.get::<_, i64>(0)?,
                    row.get::<_, i64>(1)?,
                    row.get::<_, i64>(2)?,
                ))
            },
        )
        .map_err(sqlite_error)?;
    if count == 0 {
        connection
            .execute(
                "INSERT INTO schema_meta(version) VALUES (?1)",
                params![i64::from(SCHEMA_VERSION)],
            )
            .map_err(sqlite_error)?;
    } else if count != 1
        || min_version != i64::from(SCHEMA_VERSION)
        || max_version != i64::from(SCHEMA_VERSION)
    {
        return Err(StoreError::UnsupportedSchemaVersion);
    }
    Ok(connection)
}

/// Opens a SurrealKV tree with bounded version retention for this diagnostic.
/// Must be awaited inside a Tokio runtime.
pub async fn open_kv(path: &Path) -> Result<Tree, StoreError> {
    TreeBuilder::new()
        .with_path(path.to_path_buf())
        .with_versioning(true, KV_VERSION_RETENTION_NS)
        .build_async()
        .await
        .map_err(kv_error)
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct DiagnosticReport {
    pub schema_version: u32,
    pub sqlite_fts5_trigram: bool,
    pub surreal_kv_versioned_read: bool,
}

fn unique_temp_dir() -> Result<PathBuf, StoreError> {
    let nonce = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_err(|error| StoreError::Io(error.to_string()))?
        .as_nanos();
    let sequence = NEXT_TEMP_DIR.fetch_add(1, Ordering::Relaxed);
    let path = std::env::temp_dir().join(format!(
        "stg-store-g0-{}-{nonce}-{sequence}",
        std::process::id()
    ));
    std::fs::create_dir(&path).map_err(io_error)?;
    Ok(path)
}

fn sqlite_spike(root: &Path) -> Result<(), StoreError> {
    let connection = open_sqlite(&root.join("catalog.db"))?;
    connection
        .execute(
            "INSERT INTO catalog_items(account_id, item_id, parent_id, title) VALUES (?1, ?2, ?3, ?4)",
            params![vec![1_u8; 16], vec![2_u8; 16], Vec::<u8>::new(), "Telegram"],
        )
        .map_err(sqlite_error)?;
    connection
        .execute(
            "INSERT INTO catalog_fts(rowid, title, body) VALUES (?1, ?2, ?3)",
            params![1_i64, "Telegram", "protocol lab"],
        )
        .map_err(sqlite_error)?;
    let matches = connection
        .query_row(
            "SELECT COUNT(*) FROM catalog_fts WHERE catalog_fts MATCH ?1",
            params!["telegram"],
            |row| row.get::<_, i64>(0),
        )
        .map_err(sqlite_error)?;
    if matches != 1 {
        return Err(StoreError::Integrity);
    }
    Ok(())
}

async fn kv_spike(root: &Path) -> Result<(), StoreError> {
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_err(|error| StoreError::Io(error.to_string()))?
        .as_nanos();
    let now = u64::try_from(now).map_err(|_| StoreError::Integrity)?;
    let first_timestamp = now.checked_sub(2).ok_or(StoreError::Integrity)?;
    let second_timestamp = now.checked_sub(1).ok_or(StoreError::Integrity)?;
    let tree = open_kv(&root.join("kv")).await?;
    let operation = async {
        {
            let mut transaction = tree.begin().map_err(kv_error)?;
            transaction.set_durability(Durability::Immediate);
            transaction
                .set_at(b"transfer:part", b"v1", first_timestamp)
                .map_err(kv_error)?;
            transaction.commit().await.map_err(kv_error)?;
        }
        {
            let mut transaction = tree.begin().map_err(kv_error)?;
            transaction.set_durability(Durability::Immediate);
            transaction
                .set_at(b"transfer:part", b"v2", second_timestamp)
                .map_err(kv_error)?;
            transaction.commit().await.map_err(kv_error)?;
        }
        let transaction = tree.begin().map_err(kv_error)?;
        let first = transaction
            .get_at(b"transfer:part", first_timestamp)
            .map_err(kv_error)?;
        let second = transaction
            .get_at(b"transfer:part", second_timestamp)
            .map_err(kv_error)?;
        if first.as_deref() != Some(b"v1".as_slice()) || second.as_deref() != Some(b"v2".as_slice())
        {
            return Err(StoreError::Integrity);
        }
        Ok::<(), StoreError>(())
    }
    .await;
    let close_result = tree.close().await.map_err(kv_error);
    operation?;
    close_result
}

/// Runs the real storage spike synchronously for the FFI self-check boundary.
/// Callers on Android must invoke this blocking diagnostic off the UI thread.
pub fn diagnostic_self_check() -> Result<DiagnosticReport, StoreError> {
    let root = unique_temp_dir()?;
    // SQLite is blocking I/O and is deliberately kept off the async runtime.
    sqlite_spike(&root)?;
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .map_err(|error| StoreError::Runtime(error.to_string()))?;
    let result = runtime.block_on(kv_spike(&root));
    drop(runtime);
    if result.is_ok() {
        std::fs::remove_dir_all(&root).map_err(io_error)?;
    }
    // On failure the unique directory is deliberately retained for diagnosis.
    result.map(|()| DiagnosticReport {
        schema_version: SCHEMA_VERSION,
        sqlite_fts5_trigram: true,
        surreal_kv_versioned_read: true,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn storage_spike_passes() -> Result<(), StoreError> {
        let report = diagnostic_self_check()?;
        assert_eq!(report.schema_version, SCHEMA_VERSION);
        assert!(report.sqlite_fts5_trigram);
        assert!(report.surreal_kv_versioned_read);
        Ok(())
    }
}
