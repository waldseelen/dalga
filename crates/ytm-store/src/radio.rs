use rusqlite::{Connection, OptionalExtension, params};
use ytm_core::{RadioCountry, RadioStation};

use crate::db::SqliteStore;
use crate::error::StoreError;

pub const RADIO_COUNTRY_TTL_SECS: i64 = 24 * 60 * 60;
pub const RADIO_DIRECTORY_TTL_SECS: i64 = 7 * 24 * 60 * 60;
pub const RADIO_CLICK_COOLDOWN_SECS: i64 = 24 * 60 * 60;
pub const MAX_RADIO_FAVORITES: usize = 500;
pub const MAX_RADIO_RECENT: usize = 100;

const RADIO_SCHEMA_SQL: &str = r#"
CREATE TABLE IF NOT EXISTS radio_countries (
    code TEXT PRIMARY KEY,
    name TEXT NOT NULL,
    station_count INTEGER NOT NULL
);

CREATE TABLE IF NOT EXISTS radio_stations (
    stationuuid TEXT PRIMARY KEY,
    countrycode TEXT NOT NULL,
    name TEXT NOT NULL,
    url TEXT NOT NULL,
    url_resolved TEXT NOT NULL,
    homepage TEXT NOT NULL,
    favicon TEXT NOT NULL,
    country TEXT NOT NULL,
    tags TEXT NOT NULL,
    codec TEXT NOT NULL,
    bitrate INTEGER NOT NULL,
    votes INTEGER NOT NULL,
    clickcount INTEGER NOT NULL,
    hls INTEGER NOT NULL DEFAULT 0
);

CREATE INDEX IF NOT EXISTS idx_radio_stations_country
    ON radio_stations (countrycode, clickcount DESC);

CREATE TABLE IF NOT EXISTS radio_favorites (
    stationuuid TEXT PRIMARY KEY,
    payload_json TEXT NOT NULL,
    added_at INTEGER NOT NULL
);

CREATE TABLE IF NOT EXISTS radio_recent (
    stationuuid TEXT PRIMARY KEY,
    payload_json TEXT NOT NULL,
    played_at INTEGER NOT NULL
);

CREATE INDEX IF NOT EXISTS idx_radio_recent_played
    ON radio_recent (played_at DESC);

CREATE TABLE IF NOT EXISTS radio_cache_meta (
    cache_key TEXT PRIMARY KEY,
    updated_at INTEGER NOT NULL
);
"#;

pub(crate) fn migrate_radio_schema(conn: &Connection) -> Result<(), StoreError> {
    conn.execute_batch(RADIO_SCHEMA_SQL)?;
    Ok(())
}

/// Cache freshness state returned by TTL checks.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CacheFreshness {
    Missing,
    Fresh,
    Stale,
}

impl SqliteStore {
    /// Check TTL freshness of a radio cache key at `now_unix` against `ttl_secs`.
    pub fn radio_cache_freshness(
        &self,
        cache_key: &str,
        now_unix: i64,
        ttl_secs: i64,
    ) -> Result<CacheFreshness, StoreError> {
        self.with_conn(|conn| {
            let updated: Option<i64> = conn
                .query_row(
                    "SELECT updated_at FROM radio_cache_meta WHERE cache_key = ?1",
                    params![cache_key],
                    |r| r.get(0),
                )
                .optional()?;
            Ok(match updated {
                None => CacheFreshness::Missing,
                Some(ts) if now_unix.saturating_sub(ts) < ttl_secs => CacheFreshness::Fresh,
                Some(_) => CacheFreshness::Stale,
            })
        })
    }

    /// Atomically replace the cached country directory and record its timestamp.
    pub fn replace_radio_countries(
        &self,
        countries: &[RadioCountry],
        now_unix: i64,
    ) -> Result<(), StoreError> {
        self.with_conn(|conn| {
            let tx = conn.unchecked_transaction()?;
            tx.execute("DELETE FROM radio_countries", [])?;
            {
                let mut stmt = tx.prepare_cached(
                    "INSERT INTO radio_countries (code, name, station_count) VALUES (?1, ?2, ?3)",
                )?;
                for c in countries {
                    stmt.execute(params![
                        c.code.to_ascii_uppercase(),
                        c.name,
                        i64::from(c.station_count)
                    ])?;
                }
            }
            upsert_cache_meta(&tx, "countries", now_unix)?;
            tx.commit()?;
            Ok(())
        })
    }

    /// Load cached country directory ordered by station count descending.
    pub fn load_radio_countries(&self) -> Result<Vec<RadioCountry>, StoreError> {
        self.with_conn(|conn| {
            let mut stmt = conn.prepare_cached(
                "SELECT code, name, station_count FROM radio_countries ORDER BY station_count DESC, name ASC",
            )?;
            let rows = stmt.query_map([], |r| {
                Ok(RadioCountry {
                    code: r.get(0)?,
                    name: r.get(1)?,
                    station_count: u32::try_from(r.get::<_, i64>(2)?).unwrap_or(0),
                })
            })?;
            let mut out = Vec::new();
            for row in rows {
                out.push(row?);
            }
            Ok(out)
        })
    }

    /// Atomically replace all cached stations for `country_code` in one transaction.
    pub fn replace_radio_stations_for_country(
        &self,
        country_code: &str,
        stations: &[RadioStation],
        now_unix: i64,
    ) -> Result<(), StoreError> {
        let cc = country_code.trim().to_ascii_uppercase();
        self.with_conn(|conn| {
            let tx = conn.unchecked_transaction()?;
            tx.execute(
                "DELETE FROM radio_stations WHERE countrycode = ?1",
                params![cc],
            )?;
            {
                let mut stmt = tx.prepare_cached(
                    "INSERT OR REPLACE INTO radio_stations (
                        stationuuid, countrycode, name, url, url_resolved, homepage, favicon,
                        country, tags, codec, bitrate, votes, clickcount, hls
                     ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14)",
                )?;
                for s in stations {
                    stmt.execute(params![
                        s.stationuuid,
                        cc,
                        s.name,
                        s.url,
                        s.url_resolved,
                        s.homepage,
                        s.favicon,
                        s.country,
                        s.tags,
                        s.codec,
                        i64::from(s.bitrate),
                        s.votes,
                        s.clickcount,
                        i64::from(s.hls),
                    ])?;
                }
            }
            upsert_cache_meta(&tx, &format!("country:{cc}"), now_unix)?;
            tx.commit()?;
            Ok(())
        })
    }

    /// Load cached stations for a country ordered by clickcount descending.
    pub fn load_radio_stations_for_country(
        &self,
        country_code: &str,
    ) -> Result<Vec<RadioStation>, StoreError> {
        let cc = country_code.trim().to_ascii_uppercase();
        self.with_conn(|conn| {
            let mut stmt = conn.prepare_cached(
                "SELECT stationuuid, countrycode, name, url, url_resolved, homepage, favicon,
                        country, tags, codec, bitrate, votes, clickcount, hls
                 FROM radio_stations WHERE countrycode = ?1
                 ORDER BY clickcount DESC, votes DESC, name ASC",
            )?;
            let rows = stmt.query_map(params![cc], |r| {
                Ok(RadioStation {
                    stationuuid: r.get(0)?,
                    countrycode: r.get(1)?,
                    name: r.get(2)?,
                    url: r.get(3)?,
                    url_resolved: r.get(4)?,
                    homepage: r.get(5)?,
                    favicon: r.get(6)?,
                    country: r.get(7)?,
                    tags: r.get(8)?,
                    codec: r.get(9)?,
                    bitrate: u32::try_from(r.get::<_, i64>(10)?).unwrap_or(0),
                    votes: r.get(11)?,
                    clickcount: r.get(12)?,
                    hls: r.get::<_, i64>(13)? != 0,
                })
            })?;
            let mut out = Vec::new();
            for row in rows {
                out.push(row?);
            }
            Ok(out)
        })
    }

    /// Toggle a station in `radio_favorites` (bounded to `MAX_RADIO_FAVORITES`). Returns `true` if now favorite.
    pub fn toggle_radio_favorite(
        &self,
        station: &RadioStation,
        now_unix: i64,
    ) -> Result<bool, StoreError> {
        let json =
            serde_json::to_string(station).map_err(|e| StoreError::Serialization(e.to_string()))?;
        self.with_conn(|conn| {
            let exists: Option<i64> = conn
                .query_row(
                    "SELECT 1 FROM radio_favorites WHERE stationuuid = ?1",
                    params![station.stationuuid],
                    |r| r.get(0),
                )
                .optional()?;
            if exists.is_some() {
                conn.execute(
                    "DELETE FROM radio_favorites WHERE stationuuid = ?1",
                    params![station.stationuuid],
                )?;
                return Ok(false);
            }
            conn.execute(
                "INSERT OR REPLACE INTO radio_favorites (stationuuid, payload_json, added_at)
                 VALUES (?1, ?2, ?3)",
                params![station.stationuuid, json, now_unix],
            )?;
            conn.execute(
                "DELETE FROM radio_favorites WHERE stationuuid NOT IN (
                    SELECT stationuuid FROM radio_favorites ORDER BY added_at DESC LIMIT ?1
                 )",
                params![MAX_RADIO_FAVORITES as i64],
            )?;
            Ok(true)
        })
    }

    /// Load favorite radio stations, most recently added first.
    pub fn load_radio_favorites(&self) -> Result<Vec<RadioStation>, StoreError> {
        self.with_conn(|conn| {
            let mut stmt = conn.prepare_cached(
                "SELECT payload_json FROM radio_favorites ORDER BY added_at DESC LIMIT ?1",
            )?;
            let rows = stmt.query_map(params![MAX_RADIO_FAVORITES as i64], |r| {
                r.get::<_, String>(0)
            })?;
            let mut out = Vec::new();
            for row in rows {
                let raw = row?;
                if let Ok(st) = serde_json::from_str::<RadioStation>(&raw) {
                    out.push(st);
                }
            }
            Ok(out)
        })
    }

    /// Record a recently played radio station (bounded to `MAX_RADIO_RECENT`).
    pub fn record_radio_recent(
        &self,
        station: &RadioStation,
        now_unix: i64,
    ) -> Result<(), StoreError> {
        let json =
            serde_json::to_string(station).map_err(|e| StoreError::Serialization(e.to_string()))?;
        self.with_conn(|conn| {
            conn.execute(
                "INSERT OR REPLACE INTO radio_recent (stationuuid, payload_json, played_at)
                 VALUES (?1, ?2, ?3)",
                params![station.stationuuid, json, now_unix],
            )?;
            conn.execute(
                "DELETE FROM radio_recent WHERE stationuuid NOT IN (
                    SELECT stationuuid FROM radio_recent ORDER BY played_at DESC LIMIT ?1
                 )",
                params![MAX_RADIO_RECENT as i64],
            )?;
            Ok(())
        })
    }

    /// Load recently played radio stations, most recent first.
    pub fn load_radio_recent(&self) -> Result<Vec<RadioStation>, StoreError> {
        self.with_conn(|conn| {
            let mut stmt = conn.prepare_cached(
                "SELECT payload_json FROM radio_recent ORDER BY played_at DESC LIMIT ?1",
            )?;
            let rows =
                stmt.query_map(params![MAX_RADIO_RECENT as i64], |r| r.get::<_, String>(0))?;
            let mut out = Vec::new();
            for row in rows {
                let raw = row?;
                if let Ok(st) = serde_json::from_str::<RadioStation>(&raw) {
                    out.push(st);
                }
            }
            Ok(out)
        })
    }

    /// Returns `true` and records timestamp if station click has not been sent within 24 h (R7).
    pub fn claim_daily_radio_click(
        &self,
        stationuuid: &str,
        now_unix: i64,
    ) -> Result<bool, StoreError> {
        let key = format!("click:{stationuuid}");
        let freshness = self.radio_cache_freshness(&key, now_unix, RADIO_CLICK_COOLDOWN_SECS)?;
        if freshness == CacheFreshness::Fresh {
            return Ok(false);
        }
        self.with_conn(|conn| {
            upsert_cache_meta(conn, &key, now_unix)?;
            Ok(true)
        })
    }
}

fn upsert_cache_meta(conn: &Connection, key: &str, now_unix: i64) -> Result<(), StoreError> {
    conn.execute(
        "INSERT INTO radio_cache_meta (cache_key, updated_at)
         VALUES (?1, ?2)
         ON CONFLICT(cache_key) DO UPDATE SET updated_at = excluded.updated_at",
        params![key, now_unix],
    )?;
    Ok(())
}
