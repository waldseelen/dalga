use std::path::{Path, PathBuf};

use rusqlite::Connection;

use super::*;

fn cookies_db(path: &Path, rows: &[(&str, &str, &[u8])]) {
    std::fs::create_dir_all(path.parent().expect("parent")).expect("mkdir");
    let conn = Connection::open(path).expect("open");
    conn.execute_batch(
        "CREATE TABLE cookies (host_key TEXT, name TEXT, value TEXT, encrypted_value BLOB);",
    )
    .expect("schema");
    for (host, name, enc) in rows {
        conn.execute(
            "INSERT INTO cookies (host_key, name, value, encrypted_value) VALUES (?1, ?2, '', ?3)",
            rusqlite::params![host, name, enc],
        )
        .expect("insert");
    }
}

fn brave_user_data(root: &Path) -> PathBuf {
    root.join("BraveSoftware")
        .join("Brave-Browser")
        .join("User Data")
}

fn roots(local: &Path) -> StageRoots {
    StageRoots {
        local_app_data: Some(local.to_path_buf()),
        ..StageRoots::default()
    }
}

const AUTH_V10: &[(&str, &str, &[u8])] = &[(".youtube.com", "SAPISID", b"v10\x01\x02")];
const AUTH_V20: &[(&str, &str, &[u8])] = &[
    (".youtube.com", "SAPISID", b"v20\x01\x02"),
    (".youtube.com", "__Secure-3PAPISID", b"v20\x03"),
];

#[test]
fn picks_the_profile_that_is_signed_in_and_copies_sidecars_and_local_state() {
    let local = tempfile::tempdir().expect("local");
    let ud = brave_user_data(local.path());
    std::fs::create_dir_all(&ud).expect("ud");
    std::fs::write(
        ud.join("Local State"),
        br#"{"profile":{"last_used":"Default"}}"#,
    )
    .expect("ls");
    // Default has no YouTube login; "Profile 7" (non-default name) does. Distractors must be ignored.
    cookies_db(
        &ud.join("Default").join("Network").join("Cookies"),
        &[(".example.com", "x", b"")],
    );
    cookies_db(
        &ud.join("Profile 7").join("Network").join("Cookies"),
        AUTH_V10,
    );
    cookies_db(&ud.join("Guest Profile").join("Cookies"), AUTH_V10);

    let work = tempfile::tempdir().expect("work");
    let staged =
        stage_browser(StageTarget::Brave, &roots(local.path()), work.path()).expect("stage");
    assert_eq!(staged.profile_name, "Profile 7");
    assert!(
        staged
            .encryption
            .is_some_and(|e| e.legacy == 1 && !e.only_app_bound())
    );
    let user_data = staged.profile_path.parent().expect("User Data");
    assert!(user_data.join("Local State").is_file());
    assert!(
        staged
            .profile_path
            .join("Network")
            .join("Cookies")
            .is_file()
    );

    // Cleanup on drop: nothing is left behind in the workspace.
    let stage_root = user_data.parent().expect("stage root").to_path_buf();
    drop(staged);
    assert!(!stage_root.exists());
    assert_eq!(std::fs::read_dir(work.path()).expect("work").count(), 0);
}

#[test]
fn app_bound_profile_is_detected_before_any_decryption_attempt() {
    let local = tempfile::tempdir().expect("local");
    let ud = brave_user_data(local.path());
    cookies_db(
        &ud.join("Default").join("Network").join("Cookies"),
        AUTH_V20,
    );
    let work = tempfile::tempdir().expect("work");
    let staged =
        stage_browser(StageTarget::Brave, &roots(local.path()), work.path()).expect("stage");
    assert!(staged.encryption.expect("classified").only_app_bound());
}

#[test]
fn profile_without_a_youtube_login_is_staged_with_zero_auth_cookies() {
    let local = tempfile::tempdir().expect("local");
    let ud = local
        .path()
        .join("Microsoft")
        .join("Edge")
        .join("User Data");
    cookies_db(
        &ud.join("Default").join("Cookies"),
        &[(".example.com", "x", b"")],
    );
    let work = tempfile::tempdir().expect("work");
    let staged =
        stage_browser(StageTarget::Edge, &roots(local.path()), work.path()).expect("stage");
    assert_eq!(staged.encryption.expect("classified").total(), 0);
}

#[test]
fn missing_profile_and_unsupported_platform_are_distinct_errors() {
    let local = tempfile::tempdir().expect("local");
    let work = tempfile::tempdir().expect("work");
    let missing = stage_browser(StageTarget::Chrome, &roots(local.path()), work.path());
    assert!(matches!(missing, Err(StageError::NoProfile { .. })));
    let unsupported = stage_browser(StageTarget::Chrome, &StageRoots::default(), work.path());
    assert!(matches!(unsupported, Err(StageError::Unsupported)));
    assert_eq!(std::fs::read_dir(work.path()).expect("work").count(), 0);
}

#[test]
fn firefox_wal_is_merged_so_a_main_file_only_reader_sees_recent_cookies() {
    let app = tempfile::tempdir().expect("app");
    let profile = app
        .path()
        .join("Mozilla")
        .join("Firefox")
        .join("Profiles")
        .join("abc.default-release");
    std::fs::create_dir_all(&profile).expect("profile");
    let live = Connection::open(profile.join("cookies.sqlite")).expect("open");
    live.pragma_update(None, "journal_mode", "WAL")
        .expect("wal");
    live.pragma_update(None, "wal_autocheckpoint", 0)
        .expect("autockpt");
    live.execute_batch(
        "CREATE TABLE moz_cookies (name TEXT, value TEXT, host TEXT); \
         INSERT INTO moz_cookies VALUES ('SAPISID', 'recent_login', '.youtube.com');",
    )
    .expect("write");

    let work = tempfile::tempdir().expect("work");
    let roots = StageRoots {
        app_data: Some(app.path().to_path_buf()),
        ..StageRoots::default()
    };
    let staged = stage_browser(StageTarget::Firefox, &roots, work.path()).expect("stage");
    assert_eq!(staged.profile_name, "abc.default-release");

    let main_only = work.path().join("main_only.sqlite");
    std::fs::copy(staged.profile_path.join("cookies.sqlite"), &main_only).expect("copy");
    let check = Connection::open(&main_only).expect("open");
    let n: i64 = check
        .query_row(
            "SELECT count(*) FROM moz_cookies WHERE name = 'SAPISID'",
            [],
            |r| r.get(0),
        )
        .expect("count");
    assert_eq!(n, 1);
    drop(live);
}

#[test]
fn sidecars_are_copied_when_present_and_optional_when_absent() {
    let dir = tempfile::tempdir().expect("tmp");
    let src = dir.path().join("Cookies");
    std::fs::write(&src, b"main").expect("main");
    let bare = dir.path().join("out1").join("Cookies");
    copy_db_with_sidecars(&src, &bare).expect("no sidecars");
    assert!(!dir.path().join("out1").join("Cookies-wal").exists());

    std::fs::write(dir.path().join("Cookies-wal"), b"wal").expect("wal");
    std::fs::write(dir.path().join("Cookies-journal"), b"jrn").expect("journal");
    let full = dir.path().join("out2").join("Cookies");
    copy_db_with_sidecars(&src, &full).expect("with sidecars");
    assert_eq!(
        std::fs::read(dir.path().join("out2").join("Cookies-wal")).expect("wal"),
        b"wal"
    );
    assert_eq!(
        std::fs::read(dir.path().join("out2").join("Cookies-journal")).expect("jrn"),
        b"jrn"
    );
}
