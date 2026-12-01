//! SQLite persistence for Phase 5.6 Watch & Download jobs (`schema v7`).

use rusqlite::{Connection, params};

use crate::db::SqliteStore;
use crate::error::StoreError;

pub const MAX_PERSISTED_DOWNLOAD_JOBS: usize = 500;

const DOWNLOAD_JOBS_SQL: &str = r#"
CREATE TABLE IF NOT EXISTS download_jobs (
    id INTEGER PRIMARY KEY,
    title TEXT NOT NULL,
    url TEXT NOT NULL,
    spec_json TEXT NOT NULL,
    state_json TEXT NOT NULL,
    created_at INTEGER NOT NULL,
    updated_at INTEGER NOT NULL
);
"#;

/// Raw persisted download job row (JSON-encoded spec and state for schema decouple).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DownloadJobRow {
    pub id: i64,
    pub title: String,
    pub url: String,
    pub spec_json: String,
    pub state_json: String,
    pub created_at: i64,
    pub updated_at: i64,
}

pub(crate) fn migrate_download_jobs_schema(conn: &Connection) -> Result<(), StoreError> {
    conn.execute_batch(DOWNLOAD_JOBS_SQL)?;
    Ok(())
}

impl SqliteStore {
    /// Insert or update a download job record (bounded to `MAX_PERSISTED_DOWNLOAD_JOBS`).
    pub fn save_download_job(&self, row: &DownloadJobRow) -> Result<(), StoreError> {
        self.with_conn(|conn| {
            conn.execute(
                "INSERT OR REPLACE INTO download_jobs
                    (id, title, url, spec_json, state_json, created_at, updated_at)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
                params![
                    row.id,
                    row.title,
                    row.url,
                    row.spec_json,
                    row.state_json,
                    row.created_at,
                    row.updated_at,
                ],
            )?;
            conn.execute(
                "DELETE FROM download_jobs WHERE id NOT IN (
                    SELECT id FROM download_jobs ORDER BY updated_at DESC LIMIT ?1
                 )",
                params![MAX_PERSISTED_DOWNLOAD_JOBS as i64],
            )?;
            Ok(())
        })
    }

    /// Load persisted download jobs ordered oldest-first by `id`.
    pub fn load_download_jobs(&self) -> Result<Vec<DownloadJobRow>, StoreError> {
        self.with_conn(|conn| {
            let mut stmt = conn.prepare_cached(
                "SELECT id, title, url, spec_json, state_json, created_at, updated_at
                 FROM download_jobs
                 ORDER BY id ASC
                 LIMIT ?1",
            )?;
            let rows = stmt.query_map(params![MAX_PERSISTED_DOWNLOAD_JOBS as i64], |r| {
                Ok(DownloadJobRow {
                    id: r.get(0)?,
                    title: r.get(1)?,
                    url: r.get(2)?,
                    spec_json: r.get(3)?,
                    state_json: r.get(4)?,
                    created_at: r.get(5)?,
                    updated_at: r.get(6)?,
                })
            })?;
            let mut out = Vec::new();
            for row in rows {
                out.push(row?);
            }
            Ok(out)
        })
    }

    /// Delete a single persisted download job by ID.
    pub fn delete_download_job(&self, id: i64) -> Result<(), StoreError> {
        self.with_conn(|conn| {
            conn.execute("DELETE FROM download_jobs WHERE id = ?1", params![id])?;
            Ok(())
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn download_jobs_round_trip_and_v6_to_v7_migration() {
        let dir = tempfile::TempDir::new().expect("tempdir");
        let db_path = dir.path().join("legacy6.sqlite");
        {
            let conn = Connection::open(&db_path).expect("open v6");
            conn.execute_batch(
                "PRAGMA user_version = 6;
                 CREATE TABLE local_favorites (path TEXT PRIMARY KEY, added_at INTEGER NOT NULL);
                 INSERT INTO local_favorites (path, added_at) VALUES ('/music/a.flac', 100);",
            )
            .expect("seed v6");
        }

        let store = SqliteStore::open(&db_path, None).expect("migrate v6 -> v7");
        assert_eq!(store.load_local_favorites().unwrap(), vec!["/music/a.flac"]);

        let row = DownloadJobRow {
            id: 1,
            title: "Clip".into(),
            url: "https://example.com/v".into(),
            spec_json: r#"{"url":"https://example.com/v"}"#.into(),
            state_json: r#"{"status":"queued"}"#.into(),
            created_at: 10,
            updated_at: 20,
        };
        store.save_download_job(&row).unwrap();
        assert_eq!(store.load_download_jobs().unwrap(), vec![row]);
        store.delete_download_job(1).unwrap();
        assert!(store.load_download_jobs().unwrap().is_empty());
        drop(store);

        let check = Connection::open(&db_path).expect("reopen");
        let ver: i64 = check
            .query_row("PRAGMA user_version;", [], |r| r.get(0))
            .unwrap();
        assert_eq!(ver, crate::offline_cache::LATEST_SCHEMA_VERSION);
        assert_eq!(ver, 7);
    }
}
