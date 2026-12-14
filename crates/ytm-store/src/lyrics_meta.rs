//! Per-track lyrics settings (`lyrics_meta`, `schema v8`) and the bounds enforced on
//! `lyrics_cache`: item cap, byte cap, per-payload cap and a TTL. Every write takes `now`
//! so tests never depend on the wall clock.

use rusqlite::{Connection, OptionalExtension, params};

use crate::db::SqliteStore;
use crate::error::StoreError;

/// Largest manual timing offset kept per track (ms, either direction).
pub const MAX_LYRICS_OFFSET_MS: i64 = 60_000;
/// `lyrics_cache` / `lyrics_meta` row caps (oldest `updated_at` evicted first).
pub const MAX_LYRICS_CACHE_ROWS: usize = 1_500;
pub const MAX_LYRICS_META_ROWS: usize = 5_000;
/// Total payload bytes kept in `lyrics_cache` and the largest single payload / translation.
pub const MAX_LYRICS_CACHE_BYTES: usize = 24 * 1024 * 1024;
pub const MAX_LYRICS_PAYLOAD_BYTES: usize = 256 * 1024;
/// Cached lyrics older than this are dropped on the next write (stale rows are still served
/// stale-while-revalidate until then).
pub const LYRICS_CACHE_TTL_SECS: i64 = 60 * 60 * 24 * 90;

const LYRICS_META_SQL: &str = r#"
CREATE TABLE IF NOT EXISTS lyrics_meta (
    video_id TEXT PRIMARY KEY,
    offset_ms INTEGER NOT NULL DEFAULT 0,
    pinned_provider TEXT,
    translation_lang TEXT,
    translated_json TEXT,
    updated_at INTEGER NOT NULL
);
"#;

/// Idempotent `v7 -> v8` step: creates `lyrics_meta` when missing and touches nothing else.
pub(crate) fn migrate_lyrics_meta_schema(conn: &Connection) -> Result<(), StoreError> {
    conn.execute_batch(LYRICS_META_SQL)?;
    Ok(())
}

/// Persisted per-track lyrics settings.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct LyricsMeta {
    pub offset_ms: i64,
    /// `LyricsProvider::id()` of the pinned source, `None` = automatic.
    pub pinned_provider: Option<String>,
    pub translation_lang: Option<String>,
    pub translated_json: Option<String>,
    pub updated_at: i64,
}

/// Clamp a user offset into `[-MAX_LYRICS_OFFSET_MS, MAX_LYRICS_OFFSET_MS]`.
#[must_use]
pub fn clamp_offset_ms(offset_ms: i64) -> i64 {
    offset_ms.clamp(-MAX_LYRICS_OFFSET_MS, MAX_LYRICS_OFFSET_MS)
}

fn too_large(what: &str, len: usize) -> StoreError {
    StoreError::Serialization(format!(
        "{what} is {len} bytes (limit {MAX_LYRICS_PAYLOAD_BYTES})"
    ))
}

impl SqliteStore {
    /// Settings for `video_id`, if any were ever saved.
    pub fn load_lyrics_meta(&self, video_id: &str) -> Result<Option<LyricsMeta>, StoreError> {
        self.with_conn(|conn| {
            Ok(conn
                .query_row(
                    "SELECT offset_ms, pinned_provider, translation_lang, translated_json, updated_at
                     FROM lyrics_meta WHERE video_id = ?1",
                    params![video_id],
                    |r| {
                        Ok(LyricsMeta {
                            offset_ms: r.get(0)?,
                            pinned_provider: r.get(1)?,
                            translation_lang: r.get(2)?,
                            translated_json: r.get(3)?,
                            updated_at: r.get(4)?,
                        })
                    },
                )
                .optional()?)
        })
    }

    /// Persist the per-track timing offset (clamped); other columns are preserved.
    pub fn set_lyrics_offset(
        &self,
        video_id: &str,
        offset_ms: i64,
        now: i64,
    ) -> Result<(), StoreError> {
        self.with_conn(|conn| {
            conn.execute(
                "INSERT INTO lyrics_meta (video_id, offset_ms, updated_at) VALUES (?1, ?2, ?3)
                 ON CONFLICT(video_id) DO UPDATE SET
                   offset_ms = excluded.offset_ms, updated_at = excluded.updated_at",
                params![video_id, clamp_offset_ms(offset_ms), now],
            )?;
            prune_meta(conn)
        })
    }

    /// Persist (`Some(id)`) or clear (`None`) the pinned provider; other columns are preserved.
    pub fn set_lyrics_pin(
        &self,
        video_id: &str,
        provider_id: Option<&str>,
        now: i64,
    ) -> Result<(), StoreError> {
        self.with_conn(|conn| {
            conn.execute(
                "INSERT INTO lyrics_meta (video_id, pinned_provider, updated_at) VALUES (?1, ?2, ?3)
                 ON CONFLICT(video_id) DO UPDATE SET
                   pinned_provider = excluded.pinned_provider, updated_at = excluded.updated_at",
                params![video_id, provider_id, now],
            )?;
            prune_meta(conn)
        })
    }

    /// Cache a translation / romanization result (`lang` is the target code or `"rom"`).
    pub fn save_lyrics_translation(
        &self,
        video_id: &str,
        lang: &str,
        translated_json: &str,
        now: i64,
    ) -> Result<(), StoreError> {
        if translated_json.len() > MAX_LYRICS_PAYLOAD_BYTES {
            return Err(too_large("translation", translated_json.len()));
        }
        self.with_conn(|conn| {
            conn.execute(
                "INSERT INTO lyrics_meta (video_id, translation_lang, translated_json, updated_at)
                 VALUES (?1, ?2, ?3, ?4)
                 ON CONFLICT(video_id) DO UPDATE SET
                   translation_lang = excluded.translation_lang,
                   translated_json = excluded.translated_json,
                   updated_at = excluded.updated_at",
                params![video_id, lang, translated_json, now],
            )?;
            prune_meta(conn)
        })
    }

    /// Insert or replace the cached payload and enforce row, byte and TTL bounds.
    pub fn save_cached_lyrics_at(
        &self,
        video_id: &str,
        browse_id: Option<&str>,
        json: &str,
        now: i64,
    ) -> Result<(), StoreError> {
        if json.len() > MAX_LYRICS_PAYLOAD_BYTES {
            return Err(too_large("lyrics payload", json.len()));
        }
        self.with_conn(|conn| {
            conn.execute(
                "INSERT INTO lyrics_cache (video_id, browse_id, payload_json, updated_at)
                 VALUES (?1, ?2, ?3, ?4)
                 ON CONFLICT(video_id) DO UPDATE SET
                   browse_id = excluded.browse_id,
                   payload_json = excluded.payload_json,
                   updated_at = excluded.updated_at",
                params![video_id, browse_id, json, now],
            )?;
            prune_cache(conn, now)
        })
    }

    /// Raw cached payload plus its age anchor; callers decide how to treat a parse failure.
    pub fn load_cached_lyrics_raw(
        &self,
        video_id: &str,
    ) -> Result<Option<(String, i64)>, StoreError> {
        self.with_conn(|conn| {
            Ok(conn
                .query_row(
                    "SELECT payload_json, updated_at FROM lyrics_cache WHERE video_id = ?1",
                    params![video_id],
                    |r| Ok((r.get(0)?, r.get(1)?)),
                )
                .optional()?)
        })
    }
}

fn prune_meta(conn: &Connection) -> Result<(), StoreError> {
    conn.execute(
        "DELETE FROM lyrics_meta WHERE video_id NOT IN
         (SELECT video_id FROM lyrics_meta ORDER BY updated_at DESC LIMIT ?1)",
        params![MAX_LYRICS_META_ROWS as i64],
    )?;
    Ok(())
}

fn prune_cache(conn: &Connection, now: i64) -> Result<(), StoreError> {
    conn.execute(
        "DELETE FROM lyrics_cache WHERE updated_at < ?1",
        params![now - LYRICS_CACHE_TTL_SECS],
    )?;
    let mut stmt = conn.prepare(
        "SELECT video_id, length(payload_json) FROM lyrics_cache ORDER BY updated_at DESC, video_id",
    )?;
    let rows = stmt.query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, i64>(1)?)))?;
    let mut kept = 0usize;
    let mut bytes = 0usize;
    let mut evict = Vec::new();
    for row in rows {
        let (id, len) = row?;
        let len = usize::try_from(len).unwrap_or(usize::MAX);
        if kept >= MAX_LYRICS_CACHE_ROWS || bytes.saturating_add(len) > MAX_LYRICS_CACHE_BYTES {
            evict.push(id);
        } else {
            kept += 1;
            bytes += len;
        }
    }
    drop(stmt);
    for id in evict {
        conn.execute("DELETE FROM lyrics_cache WHERE video_id = ?1", params![id])?;
    }
    Ok(())
}
