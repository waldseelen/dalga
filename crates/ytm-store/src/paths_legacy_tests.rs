use std::ffi::OsStr;
use std::path::Path;

use super::*;

#[test]
fn data_root_override_yields_no_legacy_profile_candidates() {
    assert!(legacy_db_candidates_for(Some(OsStr::new("/tmp/dalga-scratch"))).is_empty());
}

#[test]
fn empty_data_root_override_behaves_like_unset() {
    let empty = legacy_db_candidates_for(Some(OsStr::new("")));
    let unset = legacy_db_candidates_for(None);
    assert_eq!(empty, unset);
}

#[test]
fn from_root_never_migrates_out_of_real_profile() {
    let dir = tempfile::tempdir().expect("tmp");
    let paths = AppPaths::from_root(dir.path());
    assert!(paths.is_isolated());
    assert_eq!(paths.migrate_legacy_db(), None);
    assert!(!paths.db_file().exists());
}

#[test]
fn migrate_from_candidates_copies_first_existing_file_only_when_dest_missing() {
    let root = tempfile::tempdir().expect("root");
    let legacy = tempfile::tempdir().expect("legacy");
    let first = legacy.path().join("ytm.sqlite");
    let second = legacy.path().join("dalga.sqlite");
    fs::write(&first, b"legacy-1").expect("write first");
    fs::write(&second, b"legacy-2").expect("write second");

    let paths = AppPaths::from_root(root.path());
    let moved = paths.migrate_legacy_db_from(&[first.clone(), second]);
    assert_eq!(moved.as_deref(), Some(first.as_path()));
    assert_eq!(fs::read(paths.db_file()).expect("read dest"), b"legacy-1");

    // Existing destination is never overwritten.
    let other = legacy.path().join("other.sqlite");
    fs::write(&other, b"newer").expect("write other");
    assert_eq!(paths.migrate_legacy_db_from(&[other]), None);
    assert_eq!(fs::read(paths.db_file()).expect("read dest"), b"legacy-1");
}

#[test]
fn non_existing_candidates_return_none() {
    let root = tempfile::tempdir().expect("root");
    let paths = AppPaths::from_root(root.path());
    let missing = root.path().join("does-not-exist.sqlite");
    assert_eq!(
        paths.migrate_legacy_db_from(&[Path::new(&missing).to_path_buf()]),
        None
    );
}

fn leftover_temps(dir: &Path) -> Vec<String> {
    fs::read_dir(dir)
        .expect("read_dir")
        .flatten()
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .filter(|n| n.contains(".tmp."))
        .collect()
}

#[test]
fn failed_secret_write_removes_the_plaintext_temp_file() {
    let dir = tempfile::tempdir().expect("tmp");
    let dest = dir.path().join("auth.json");
    fs::create_dir(&dest).expect("mkdir");
    let err = write_secret_file(&dest, b"{\"cookie\":\"SAPISID=secret\"}");
    assert!(err.is_err(), "rename onto a directory must fail");
    assert_eq!(leftover_temps(dir.path()), Vec::<String>::new());
}

#[test]
fn sweep_removes_only_old_foreign_temp_files() {
    let dir = tempfile::tempdir().expect("tmp");
    let old = dir.path().join(".auth.json.tmp.99999.1");
    let fresh = dir.path().join(".auth.json.tmp.99999.2");
    let mine = dir
        .path()
        .join(format!(".auth.json.tmp.{}.3", std::process::id()));
    let unrelated = dir.path().join(".gitignore.tmp.notes");
    let real = dir.path().join("auth.json");
    for f in [&old, &fresh, &mine, &unrelated, &real] {
        fs::write(f, b"x").expect("write");
    }
    let long_ago = std::time::SystemTime::now() - std::time::Duration::from_secs(3600);
    fs::File::options()
        .write(true)
        .open(&old)
        .and_then(|f| f.set_modified(long_ago))
        .expect("age the stale temp");
    assert_eq!(sweep_stale_secret_temps(dir.path()), 1);
    assert!(!old.exists());
    for kept in [&fresh, &mine, &unrelated, &real] {
        assert!(kept.exists(), "{} must survive", kept.display());
    }
}

#[cfg(unix)]
#[test]
fn secret_temp_is_created_0600() {
    use std::os::unix::fs::PermissionsExt;
    let dir = tempfile::tempdir().expect("tmp");
    let tmp = dir.path().join(".t");
    create_temp(&tmp, true).expect("create");
    let mode = fs::metadata(&tmp).expect("meta").permissions().mode() & 0o777;
    assert_eq!(mode, 0o600);
}

#[cfg(windows)]
mod acl_tests {
    use super::*;
    use crate::win_acl::{current_user_sid_string, dacl_sddl};

    fn assert_private(sddl: &str) {
        assert!(sddl.starts_with("D:P"), "DACL must be protected: {sddl}");
        let sid = current_user_sid_string().expect("own sid");
        let user = if sid.ends_with("-500") { "LA" } else { &sid };
        assert!(
            sddl.contains(&format!("(A;;FA;;;{user})")),
            "current user ACE: {sddl}"
        );
        assert!(sddl.contains(";;;SY)"), "SYSTEM ACE: {sddl}");
        for broad in [";;;OW)", ";;;BU)", ";;;AU)", ";;;WD)", ";;;IU)", ";;;BA)"] {
            assert!(!sddl.contains(broad), "unexpected ACE {broad}: {sddl}");
        }
    }

    #[test]
    fn secret_file_gets_protected_current_user_dacl_and_rewrites_keep_it() {
        let dir = tempfile::tempdir().expect("tmp");
        let path = dir.path().join("auth.json");
        write_secret_file(&path, b"{}").expect("write");
        assert_private(&dacl_sddl(&path).expect("read dacl"));
        write_secret_file(&path, b"{\"a\":1}").expect("rewrite");
        assert_private(&dacl_sddl(&path).expect("read dacl"));
        assert_eq!(fs::read(&path).expect("read"), b"{\"a\":1}");
        assert_eq!(take_secret_protection_warning(), None);
    }

    #[test]
    fn temp_file_is_private_before_any_secret_byte_is_written() {
        let dir = tempfile::tempdir().expect("tmp");
        let tmp = dir.path().join(".auth.json.tmp.1.1");
        let f = create_temp(&tmp, true).expect("create");
        assert_eq!(fs::metadata(&tmp).expect("meta").len(), 0, "still empty");
        assert_private(&dacl_sddl(&tmp).expect("read dacl"));
        drop(f);
    }

    #[test]
    fn verbatim_paths_are_accepted() {
        let dir = tempfile::tempdir().expect("tmp");
        let path = dir.path().join("cookies.txt");
        write_secret_file(&path, b"x").expect("write");
        let verbatim = format!(r"\\?\{}", path.display());
        crate::win_acl::restrict_to_owner(Path::new(&verbatim)).expect("verbatim path");
        assert_private(&dacl_sddl(Path::new(&verbatim)).expect("read via verbatim"));
    }
}
