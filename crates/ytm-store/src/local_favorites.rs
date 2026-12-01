use rusqlite::{Connection, OptionalExtension, params};

use crate::db::SqliteStore;
use crate::error::StoreError;

/// Maximum number of favorited local file paths retained (H-D2).
pub const MAX_LOCAL_FAVORITES: usize = 5000;

const LOCAL_FAVORITES_SQL: &str = r#"
CREATE TABLE IF NOT EXISTS local_favorites (
    path TEXT PRIMARY KEY,
    added_at INTEGER NOT NULL
);
"#;

pub(crate) fn migrate_local_favorites_schema(conn: &Connection) -> Result<(), StoreError> {
    conn.execute_batch(LOCAL_FAVORITES_SQL)?;
    Ok(())
}

impl SqliteStore {
    /// Toggle a local file path in `local_favorites` (bounded to `MAX_LOCAL_FAVORITES`).
    ///
    /// Returns `true` if the path is now a favorite. `now` is injected for testability.
    pub fn toggle_local_favorite(&self, path: &str, now: i64) -> Result<bool, StoreError> {
        self.with_conn(|conn| {
            let exists: Option<i64> = conn
                .query_row(
                    "SELECT 1 FROM local_favorites WHERE path = ?1",
                    params![path],
                    |r| r.get(0),
                )
                .optional()?;
            if exists.is_some() {
                conn.execute("DELETE FROM local_favorites WHERE path = ?1", params![path])?;
                return Ok(false);
            }
            conn.execute(
                "INSERT OR REPLACE INTO local_favorites (path, added_at) VALUES (?1, ?2)",
                params![path, now],
            )?;
            conn.execute(
                "DELETE FROM local_favorites WHERE path NOT IN (
                    SELECT path FROM local_favorites ORDER BY added_at DESC LIMIT ?1
                 )",
                params![MAX_LOCAL_FAVORITES as i64],
            )?;
            Ok(true)
        })
    }

    /// Load favorited local file paths, most recently added first.
    pub fn load_local_favorites(&self) -> Result<Vec<String>, StoreError> {
        self.with_conn(|conn| {
            let mut stmt = conn.prepare_cached(
                "SELECT path FROM local_favorites ORDER BY added_at DESC LIMIT ?1",
            )?;
            let rows = stmt.query_map(params![MAX_LOCAL_FAVORITES as i64], |r| {
                r.get::<_, String>(0)
            })?;
            let mut out = Vec::new();
            for row in rows {
                out.push(row?);
            }
            Ok(out)
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn toggle_round_trips_on_and_off() {
        let store = SqliteStore::open_in_memory(None).expect("store");
        assert!(store.toggle_local_favorite("/music/a.flac", 100).unwrap());
        assert_eq!(
            store.load_local_favorites().unwrap(),
            vec!["/music/a.flac".to_string()]
        );
        assert!(!store.toggle_local_favorite("/music/a.flac", 200).unwrap());
        assert!(store.load_local_favorites().unwrap().is_empty());
    }

    #[test]
    fn favorites_are_capped_and_ordered_by_added_at_desc() {
        let store = SqliteStore::open_in_memory(None).expect("store");
        // Seed MAX rows directly (oldest first) to avoid an O(n^2) trim per toggle.
        store
            .with_conn(|conn| {
                let mut stmt = conn.prepare_cached(
                    "INSERT INTO local_favorites (path, added_at) VALUES (?1, ?2)",
                )?;
                for i in 0..MAX_LOCAL_FAVORITES {
                    stmt.execute(params![format!("/music/{i}.flac"), i as i64])?;
                }
                Ok(())
            })
            .unwrap();
        // Adding one more triggers the trim back down to MAX.
        assert!(
            store
                .toggle_local_favorite("/music/new.flac", 10_000)
                .unwrap()
        );
        let loaded = store.load_local_favorites().unwrap();
        assert_eq!(loaded.len(), MAX_LOCAL_FAVORITES);
        // Most recently added (highest `added_at`) is first; the oldest row was trimmed.
        assert_eq!(loaded[0], "/music/new.flac".to_string());
        assert!(!loaded.contains(&"/music/0.flac".to_string()));
    }

    #[test]
    fn v5_database_migrates_to_v6_without_data_loss() {
        let dir = tempfile::TempDir::new().expect("temp dir");
        let db_path = dir.path().join("legacy5.sqlite");
        {
            let conn = Connection::open(&db_path).expect("open raw legacy sqlite");
            conn.execute_batch(
                "PRAGMA user_version = 5;
                 CREATE TABLE local_tracks (
                    path TEXT PRIMARY KEY, mtime INTEGER NOT NULL, title TEXT NOT NULL,
                    artist TEXT NOT NULL, album TEXT NOT NULL, duration_sec INTEGER,
                    track_number INTEGER, cover_path TEXT
                 );
                 INSERT INTO local_tracks (path, mtime, title, artist, album)
                    VALUES ('/music/keep.flac', 1, 'Keep', 'Artist', 'Album');",
            )
            .expect("seed v5 schema");
        }

        let store = SqliteStore::open(&db_path, None).expect("migrate v5 store");
        assert_eq!(
            store.load_local_tracks().unwrap().len(),
            1,
            "existing rows preserved"
        );
        assert!(
            store.load_local_favorites().unwrap().is_empty(),
            "local_favorites table created by migration"
        );
        drop(store);

        let check = Connection::open(&db_path).expect("reopen to check user_version");
        let ver: i64 = check
            .query_row("PRAGMA user_version;", [], |r| r.get(0))
            .expect("read user_version");
        assert_eq!(ver, crate::offline_cache::LATEST_SCHEMA_VERSION);
    }
}
