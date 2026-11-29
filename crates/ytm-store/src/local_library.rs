use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;

use rusqlite::{Connection, params};
use serde::{Deserialize, Serialize};

use crate::db::SqliteStore;
use crate::error::StoreError;
use crate::local_scanner::{collect_media_paths, scan_audio_file};

const LOCAL_LIBRARY_SCHEMA_SQL: &str = r#"
CREATE TABLE IF NOT EXISTS local_tracks (
    path TEXT PRIMARY KEY,
    mtime INTEGER NOT NULL,
    title TEXT NOT NULL,
    artist TEXT NOT NULL,
    album TEXT NOT NULL,
    duration_sec INTEGER,
    track_number INTEGER,
    cover_path TEXT
);

CREATE INDEX IF NOT EXISTS idx_local_tracks_artist_album
    ON local_tracks (artist, album, track_number, title);

CREATE TABLE IF NOT EXISTS local_playlists (
    id TEXT PRIMARY KEY,
    name TEXT NOT NULL,
    updated_at INTEGER NOT NULL
);

CREATE TABLE IF NOT EXISTS local_playlist_items (
    playlist_id TEXT NOT NULL,
    position INTEGER NOT NULL,
    track_path TEXT NOT NULL,
    PRIMARY KEY (playlist_id, position)
);
"#;

pub(crate) fn migrate_local_library_schema(conn: &Connection) -> Result<(), StoreError> {
    conn.execute_batch(LOCAL_LIBRARY_SCHEMA_SQL)?;
    Ok(())
}

/// Indexed local audio file stored in SQLite (K4).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LocalTrack {
    pub path: String,
    pub mtime: i64,
    pub title: String,
    pub artist: String,
    pub album: String,
    pub duration_sec: Option<u32>,
    pub track_number: Option<u32>,
    pub cover_path: Option<String>,
}

/// Local-only playlist (never mixed with YouTube Music playlists, K4).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LocalPlaylist {
    pub id: String,
    pub name: String,
    pub track_paths: Vec<String>,
}

/// Outcome of an incremental local folder scan.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct LocalScanReport {
    pub scanned: usize,
    pub updated: usize,
    pub pruned: usize,
    pub errors: Vec<String>,
}

impl SqliteStore {
    /// Incrementally scan watched folders, updating modified files and pruning removed ones (Task 28.2).
    pub fn sync_local_folders(
        &self,
        folders: &[PathBuf],
        artwork_cache_dir: Option<&Path>,
    ) -> Result<LocalScanReport, StoreError> {
        let existing: HashMap<String, i64> = self.with_conn(|conn| {
            let mut stmt = conn.prepare_cached("SELECT path, mtime FROM local_tracks")?;
            let rows = stmt.query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, i64>(1)?)))?;
            let mut map = HashMap::new();
            for row in rows {
                let (p, m) = row?;
                map.insert(p, m);
            }
            Ok(map)
        })?;

        let mut discovered = Vec::new();
        let mut seen = HashSet::new();
        for folder in folders {
            collect_media_paths(folder, false, &mut seen, &mut discovered);
        }

        let mut report = LocalScanReport::default();
        let mut live_paths = HashSet::with_capacity(discovered.len());
        let mut to_upsert = Vec::new();

        for file in discovered {
            report.scanned += 1;
            let key = file.to_string_lossy().to_string();
            live_paths.insert(key.clone());

            let cur_mtime = fs::metadata(&file)
                .ok()
                .and_then(|m| m.modified().ok())
                .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
                .map_or(0, |d| d.as_secs() as i64);

            if existing.get(&key).copied() == Some(cur_mtime) {
                continue;
            }
            match scan_audio_file(&file, artwork_cache_dir) {
                Ok(track) => to_upsert.push(track),
                Err(err) => report.errors.push(err),
            }
        }

        let to_prune: Vec<String> = existing
            .keys()
            .filter(|p| !live_paths.contains(*p))
            .cloned()
            .collect();
        report.updated = to_upsert.len();
        report.pruned = to_prune.len();

        self.with_conn(|conn| {
            let tx = conn.unchecked_transaction()?;
            {
                let mut upsert = tx.prepare_cached(
                    "INSERT INTO local_tracks (path, mtime, title, artist, album, duration_sec, track_number, cover_path)
                     VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)
                     ON CONFLICT(path) DO UPDATE SET
                       mtime = excluded.mtime,
                       title = excluded.title,
                       artist = excluded.artist,
                       album = excluded.album,
                       duration_sec = excluded.duration_sec,
                       track_number = excluded.track_number,
                       cover_path = excluded.cover_path",
                )?;
                for t in &to_upsert {
                    upsert.execute(params![
                        t.path,
                        t.mtime,
                        t.title,
                        t.artist,
                        t.album,
                        t.duration_sec.map(i64::from),
                        t.track_number.map(i64::from),
                        t.cover_path,
                    ])?;
                }
            }
            {
                let mut del = tx.prepare_cached("DELETE FROM local_tracks WHERE path = ?1")?;
                for p in &to_prune {
                    del.execute(params![p])?;
                }
            }
            tx.commit()?;
            Ok(())
        })?;

        Ok(report)
    }

    /// Load all indexed local tracks ordered by artist, album, track number, title.
    pub fn load_local_tracks(&self) -> Result<Vec<LocalTrack>, StoreError> {
        self.with_conn(|conn| {
            let mut stmt = conn.prepare_cached(
                "SELECT path, mtime, title, artist, album, duration_sec, track_number, cover_path
                 FROM local_tracks
                 ORDER BY artist COLLATE NOCASE ASC, album COLLATE NOCASE ASC, track_number ASC, title COLLATE NOCASE ASC",
            )?;
            let rows = stmt.query_map([], map_local_track_row)?;
            let mut out = Vec::new();
            for r in rows {
                out.push(r?);
            }
            Ok(out)
        })
    }

    /// Search local tracks by title, artist, or album (zero network, Task 28.3).
    pub fn search_local_tracks(
        &self,
        query: &str,
        limit: usize,
    ) -> Result<Vec<LocalTrack>, StoreError> {
        let pattern = format!("%{}%", query.trim());
        self.with_conn(|conn| {
            let mut stmt = conn.prepare_cached(
                "SELECT path, mtime, title, artist, album, duration_sec, track_number, cover_path
                 FROM local_tracks
                 WHERE title LIKE ?1 OR artist LIKE ?1 OR album LIKE ?1
                 ORDER BY title COLLATE NOCASE ASC
                 LIMIT ?2",
            )?;
            let rows = stmt.query_map(params![pattern, limit as i64], map_local_track_row)?;
            let mut out = Vec::new();
            for r in rows {
                out.push(r?);
            }
            Ok(out)
        })
    }

    /// Save or update a local playlist in SQLite.
    pub fn save_local_playlist(&self, playlist: &LocalPlaylist) -> Result<(), StoreError> {
        let now = chrono::Utc::now().timestamp();
        self.with_conn(|conn| {
            let tx = conn.unchecked_transaction()?;
            tx.execute(
                "INSERT INTO local_playlists (id, name, updated_at) VALUES (?1, ?2, ?3)
                 ON CONFLICT(id) DO UPDATE SET name = excluded.name, updated_at = excluded.updated_at",
                params![playlist.id, playlist.name, now],
            )?;
            tx.execute(
                "DELETE FROM local_playlist_items WHERE playlist_id = ?1",
                params![playlist.id],
            )?;
            {
                let mut ins = tx.prepare_cached(
                    "INSERT INTO local_playlist_items (playlist_id, position, track_path) VALUES (?1, ?2, ?3)",
                )?;
                for (pos, path) in playlist.track_paths.iter().enumerate() {
                    ins.execute(params![playlist.id, pos as i64, path])?;
                }
            }
            tx.commit()?;
            Ok(())
        })
    }

    /// Load all local playlists.
    pub fn load_local_playlists(&self) -> Result<Vec<LocalPlaylist>, StoreError> {
        self.with_conn(|conn| {
            let mut stmt = conn.prepare_cached(
                "SELECT id, name FROM local_playlists ORDER BY updated_at DESC, name ASC",
            )?;
            let lists: Vec<(String, String)> = stmt
                .query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?
                .collect::<Result<Vec<_>, _>>()?;
            let mut item_stmt = conn.prepare_cached(
                "SELECT track_path FROM local_playlist_items WHERE playlist_id = ?1 ORDER BY position ASC",
            )?;
            let mut out = Vec::with_capacity(lists.len());
            for (id, name) in lists {
                let paths = item_stmt
                    .query_map(params![id], |r| r.get::<_, String>(0))?
                    .collect::<Result<Vec<_>, _>>()?;
                out.push(LocalPlaylist {
                    id,
                    name,
                    track_paths: paths,
                });
            }
            Ok(out)
        })
    }
}

fn map_local_track_row(r: &rusqlite::Row<'_>) -> rusqlite::Result<LocalTrack> {
    Ok(LocalTrack {
        path: r.get(0)?,
        mtime: r.get(1)?,
        title: r.get(2)?,
        artist: r.get(3)?,
        album: r.get(4)?,
        duration_sec: r
            .get::<_, Option<i64>>(5)?
            .and_then(|v| u32::try_from(v).ok()),
        track_number: r
            .get::<_, Option<i64>>(6)?
            .and_then(|v| u32::try_from(v).ok()),
        cover_path: r.get(7)?,
    })
}
