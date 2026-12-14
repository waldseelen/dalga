//! `schema v8`: `lyrics_meta` migration from every older on-disk version, legacy
//! `lyrics_cache` rows, per-track settings and the cache bounds.

use rusqlite::{Connection, params};
use tempfile::TempDir;
use ytm_core::LyricsPayload;
use ytm_store::SqliteStore;
use ytm_store::lyrics_meta::{
    LYRICS_CACHE_TTL_SECS, MAX_LYRICS_CACHE_ROWS, MAX_LYRICS_OFFSET_MS, MAX_LYRICS_PAYLOAD_BYTES,
};
use ytm_store::offline_cache::LATEST_SCHEMA_VERSION;

const LEGACY_PLAIN: &str = include_str!("../../../tests/fixtures/lyrics_cache_v4_plain.json");
const LEGACY_SYNCED: &str = include_str!("../../../tests/fixtures/lyrics_cache_v4_synced.json");

fn user_version(path: &std::path::Path) -> i64 {
    Connection::open(path)
        .expect("reopen")
        .query_row("PRAGMA user_version;", [], |r| r.get(0))
        .expect("user_version")
}

fn has_table(path: &std::path::Path, name: &str) -> bool {
    Connection::open(path)
        .expect("reopen")
        .query_row(
            "SELECT count(*) FROM sqlite_master WHERE type='table' AND name=?1",
            params![name],
            |r| r.get::<_, i64>(0),
        )
        .expect("count")
        > 0
}

#[test]
fn v5_v6_v7_databases_migrate_to_v8_and_keep_legacy_lyrics() {
    assert_eq!(LATEST_SCHEMA_VERSION, 8);
    for from in [5_i64, 6, 7] {
        let dir = TempDir::new().expect("tmp");
        let db = dir.path().join(format!("legacy{from}.sqlite"));
        {
            let conn = Connection::open(&db).expect("raw legacy db");
            conn.execute_batch(&format!(
                "PRAGMA user_version = {from};
                 CREATE TABLE lyrics_cache (video_id TEXT PRIMARY KEY, browse_id TEXT,
                    payload_json TEXT NOT NULL, updated_at INTEGER NOT NULL);"
            ))
            .expect("seed schema");
            conn.execute(
                "INSERT INTO lyrics_cache VALUES ('plain1', 'MPLYt_a', ?1, 100), ('sync1', 'MPLYt_b', ?2, 100)",
                params![LEGACY_PLAIN, LEGACY_SYNCED],
            )
            .expect("legacy rows");
        }
        assert!(!has_table(&db, "lyrics_meta"));
        let store = SqliteStore::open(&db, None).expect("migrates");
        assert!(matches!(
            store.load_cached_lyrics("plain1").expect("plain row"),
            Some(LyricsPayload::Plain(_))
        ));
        assert!(matches!(
            store.load_cached_lyrics("sync1").expect("synced row"),
            Some(LyricsPayload::Synced(l)) if l.len() == 3
        ));
        drop(store);
        assert_eq!(user_version(&db), 8, "from v{from}");
        assert!(has_table(&db, "lyrics_meta"));
        // Re-opening is idempotent.
        drop(SqliteStore::open(&db, None).expect("second open"));
        assert_eq!(user_version(&db), 8);
    }
}

#[test]
fn meta_updates_preserve_other_columns_and_clamp_the_offset() {
    let store = SqliteStore::open_in_memory(None).expect("store");
    assert!(store.load_lyrics_meta("v1").expect("load").is_none());
    store.set_lyrics_offset("v1", 500, 10).expect("offset");
    store.set_lyrics_pin("v1", Some("lrclib"), 11).expect("pin");
    store
        .save_lyrics_translation("v1", "en", r#"["a","b"]"#, 12)
        .expect("translation");
    let m = store.load_lyrics_meta("v1").expect("load").expect("row");
    assert_eq!(m.offset_ms, 500);
    assert_eq!(m.pinned_provider.as_deref(), Some("lrclib"));
    assert_eq!(m.translation_lang.as_deref(), Some("en"));
    assert_eq!(m.translated_json.as_deref(), Some(r#"["a","b"]"#));
    assert_eq!(m.updated_at, 12);

    store.set_lyrics_pin("v1", None, 13).expect("clear pin");
    store.set_lyrics_offset("v1", 10_000_000, 14).expect("huge");
    let m = store.load_lyrics_meta("v1").expect("load").expect("row");
    assert_eq!(m.pinned_provider, None);
    assert_eq!(m.offset_ms, MAX_LYRICS_OFFSET_MS);
    assert_eq!(m.translation_lang.as_deref(), Some("en"), "untouched");
    store.set_lyrics_offset("v1", -10_000_000, 15).expect("neg");
    assert_eq!(
        store
            .load_lyrics_meta("v1")
            .expect("l")
            .expect("r")
            .offset_ms,
        -MAX_LYRICS_OFFSET_MS
    );
}

#[test]
fn lyrics_cache_is_bounded_by_rows_ttl_and_payload_size() {
    let store = SqliteStore::open_in_memory(None).expect("store");
    let now = 10_000_000_i64;
    for i in 0..(MAX_LYRICS_CACHE_ROWS + 20) {
        store
            .save_cached_lyrics_at(&format!("v{i}"), None, LEGACY_PLAIN, now + i as i64)
            .expect("save");
    }
    assert!(
        store.load_cached_lyrics_raw("v0").expect("q").is_none(),
        "oldest evicted"
    );
    let newest = format!("v{}", MAX_LYRICS_CACHE_ROWS + 19);
    assert!(store.load_cached_lyrics_raw(&newest).expect("q").is_some());

    let old = now - LYRICS_CACHE_TTL_SECS - 1;
    store
        .save_cached_lyrics_at("ancient", None, LEGACY_PLAIN, old)
        .expect("save ancient");
    store
        .save_cached_lyrics_at("fresh", None, LEGACY_PLAIN, now + 99_999)
        .expect("save fresh");
    assert!(
        store
            .load_cached_lyrics_raw("ancient")
            .expect("q")
            .is_none(),
        "ttl"
    );

    let huge = "x".repeat(MAX_LYRICS_PAYLOAD_BYTES + 1);
    assert!(
        store
            .save_cached_lyrics_at("big", None, &huge, now)
            .is_err()
    );
    assert!(store.load_cached_lyrics_raw("big").expect("q").is_none());
}

#[test]
fn corrupt_cached_lyrics_surface_as_an_error_not_a_miss() {
    let store = SqliteStore::open_in_memory(None).expect("store");
    store
        .save_cached_lyrics_at("bad", None, "{not json", 1)
        .expect("raw save");
    assert!(store.load_cached_lyrics("bad").is_err());
    assert!(store.load_cached_lyrics_raw("bad").expect("raw").is_some());
}
