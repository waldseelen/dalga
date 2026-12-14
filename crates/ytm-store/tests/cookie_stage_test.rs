//! Staged browser-cookie DB helpers, exercised on synthetic databases only.

use std::path::Path;

use rusqlite::Connection;
use ytm_store::cookie_stage::{checkpoint_staged_copy, chromium_auth_encryption};

fn chromium_db(path: &Path, rows: &[(&str, &str, &[u8], &str)]) {
    let conn = Connection::open(path).expect("open");
    conn.execute_batch(
        "CREATE TABLE cookies (host_key TEXT, name TEXT, value TEXT, encrypted_value BLOB);",
    )
    .expect("schema");
    for (host, name, enc, value) in rows {
        conn.execute(
            "INSERT INTO cookies (host_key, name, value, encrypted_value) VALUES (?1, ?2, ?3, ?4)",
            rusqlite::params![host, name, value, enc],
        )
        .expect("insert");
    }
}

#[test]
fn v20_only_auth_cookies_are_reported_as_app_bound() {
    let dir = tempfile::tempdir().expect("tmp");
    let db = dir.path().join("Cookies");
    chromium_db(
        &db,
        &[
            (".youtube.com", "SAPISID", b"v20\x01\x02\x03", ""),
            (".youtube.com", "__Secure-3PAPISID", b"v20\x09", ""),
            (".youtube.com", "PREF", b"v10\x01", ""),
        ],
    );
    let report = chromium_auth_encryption(&db).expect("report");
    assert_eq!(report.app_bound, 2);
    assert!(report.only_app_bound());
}

#[test]
fn v10_and_plain_auth_cookies_are_not_app_bound() {
    let dir = tempfile::tempdir().expect("tmp");
    let db = dir.path().join("Cookies");
    chromium_db(
        &db,
        &[
            (".youtube.com", "SAPISID", b"v10\x01\x02", ""),
            (".google.com", "__Secure-3PAPISID", b"v20\x01", ""),
            (".youtube.com", "APISID", b"", "plain"),
        ],
    );
    let report = chromium_auth_encryption(&db).expect("report");
    assert_eq!((report.app_bound, report.legacy), (1, 1));
    assert!(!report.only_app_bound());

    let empty = dir.path().join("Empty");
    chromium_db(&empty, &[(".example.com", "x", b"v20\x01", "")]);
    let none = chromium_auth_encryption(&empty).expect("report");
    assert_eq!(none.total(), 0);
    assert!(!none.only_app_bound());
}

#[test]
fn checkpoint_merges_a_staged_wal_into_the_main_file() {
    let dir = tempfile::tempdir().expect("tmp");
    let live = dir.path().join("live.sqlite");
    let conn = Connection::open(&live).expect("open");
    conn.pragma_update(None, "journal_mode", "WAL")
        .expect("wal");
    conn.pragma_update(None, "wal_autocheckpoint", 0)
        .expect("no autockpt");
    conn.execute_batch("CREATE TABLE t (v TEXT); INSERT INTO t VALUES ('recent');")
        .expect("write");
    let wal = dir.path().join("live.sqlite-wal");
    assert!(wal.exists() && std::fs::metadata(&wal).expect("meta").len() > 0);

    // A tool copying only the main file would miss the row; stage main + wal, then checkpoint.
    let stage = tempfile::tempdir().expect("stage");
    let copy = stage.path().join("cookies.sqlite");
    std::fs::copy(&live, &copy).expect("copy main");
    std::fs::copy(&wal, stage.path().join("cookies.sqlite-wal")).expect("copy wal");
    checkpoint_staged_copy(&copy).expect("checkpoint");

    let only_main = stage.path().join("only_main.sqlite");
    std::fs::copy(&copy, &only_main).expect("copy merged main");
    let check = Connection::open(&only_main).expect("open merged");
    let v: String = check
        .query_row("SELECT v FROM t", [], |r| r.get(0))
        .expect("row");
    assert_eq!(v, "recent");
}
