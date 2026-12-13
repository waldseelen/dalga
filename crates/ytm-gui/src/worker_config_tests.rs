use ytm_store::AppPaths;

use super::*;

fn paths_in(dir: &tempfile::TempDir) -> AppPaths {
    let paths = AppPaths::from_root(dir.path());
    paths.ensure_dirs().expect("dirs");
    paths
}

#[test]
fn corrupt_config_is_quarantined_not_overwritten() {
    let dir = tempfile::tempdir().expect("tmp");
    let paths = paths_in(&dir);
    std::fs::write(paths.config_file(), "close_action = [not toml").expect("write bad");

    let loaded = load_config_checked(&paths);
    let notice = loaded.notice.expect("user must be told");
    assert!(notice.contains("config.toml"), "{notice}");
    assert!(!paths.config_file().exists(), "bad file must be moved away");
    let backup = paths.config_file().with_extension("toml.bad");
    assert_eq!(
        std::fs::read_to_string(backup).expect("backup kept"),
        "close_action = [not toml"
    );
    assert!(
        !save_blocked(&paths.config_file()),
        "quarantined: saving is safe"
    );

    // A second corrupt file must not clobber the first backup.
    std::fs::write(paths.config_file(), "also = [bad").expect("write bad 2");
    assert!(load_config_checked(&paths).notice.is_some());
    assert!(paths.config_file().with_extension("toml.bad.1").exists());
}

#[test]
fn backups_are_never_overwritten_even_past_ninety_nine() {
    let dir = tempfile::tempdir().expect("tmp");
    let paths = paths_in(&dir);
    let cfg = paths.config_file();
    std::fs::write(cfg.with_extension("toml.bad"), "keep0").expect("seed");
    for n in 1..=120u32 {
        std::fs::write(
            cfg.with_extension(format!("toml.bad.{n}")),
            format!("keep{n}"),
        )
        .expect("seed");
    }
    std::fs::write(&cfg, "x = [bad").expect("bad");
    assert!(load_config_checked(&paths).notice.is_some());
    assert_eq!(
        std::fs::read_to_string(cfg.with_extension("toml.bad.99")).expect("read"),
        "keep99"
    );
    assert_eq!(
        std::fs::read_to_string(cfg.with_extension("toml.bad.121")).expect("new backup"),
        "x = [bad"
    );
}

#[test]
fn failed_quarantine_keeps_the_file_and_blocks_saving() {
    let dir = tempfile::tempdir().expect("tmp");
    let paths = paths_in(&dir);
    let cfg = paths.config_file();
    std::fs::write(&cfg, "oops = [").expect("bad");
    let notice = quarantine_with(&cfg, "parse error", |_, _| {
        Err(io::Error::new(io::ErrorKind::PermissionDenied, "locked"))
    });
    assert!(notice.contains("could not be backed up"), "{notice}");
    assert!(save_blocked(&cfg));
    let err = crate::auth_store::save_gui_config(&paths, &GuiAppConfig::default())
        .expect_err("save must be refused");
    assert!(err.to_string().contains("kept as is"), "{err}");
    assert_eq!(std::fs::read_to_string(&cfg).expect("read"), "oops = [");
}

#[test]
fn unreadable_config_is_not_treated_as_corruption() {
    let dir = tempfile::tempdir().expect("tmp");
    let paths = paths_in(&dir);
    // A directory named config.toml makes read_to_string fail with a non-NotFound I/O error.
    std::fs::create_dir(paths.config_file()).expect("mkdir");
    let loaded = load_config_checked(&paths);
    let notice = loaded.notice.expect("told");
    assert!(notice.contains("will not be saved"), "{notice}");
    assert!(paths.config_file().is_dir(), "must not be renamed away");
    assert!(!paths.config_file().with_extension("toml.bad").exists());
    assert!(save_blocked(&paths.config_file()));
}

#[test]
fn valid_or_missing_config_reports_no_notice_and_saves() {
    let dir = tempfile::tempdir().expect("tmp");
    let paths = paths_in(&dir);
    assert!(load_config_checked(&paths).notice.is_none());
    crate::auth_store::save_gui_config(&paths, &GuiAppConfig::default()).expect("save");
    assert!(paths.config_file().exists());
    assert!(load_config_checked(&paths).notice.is_none());
}

#[test]
fn save_failure_reaches_the_status_ribbon() {
    let dir = tempfile::tempdir().expect("tmp");
    let paths = paths_in(&dir);
    block_saves(&paths.config_file());
    let (tx, rx) = std::sync::mpsc::channel();
    save_config(&paths, &GuiAppConfig::default(), &tx);
    match rx.try_recv().expect("toast") {
        WorkerEvent::StatusToast { ok, message } => {
            assert!(!ok);
            assert!(message.contains("could not be saved"), "{message}");
        }
        other => panic!("unexpected event {other:?}"),
    }
}
