use ytm_store::browser_stage::StageError;
use ytm_store::cookie_stage::ChromiumAuthEncryption;

use super::*;
use crate::cookie_errors::stage_failure;

const fn enc(app_bound: usize, legacy: usize, plain: usize) -> ChromiumAuthEncryption {
    ChromiumAuthEncryption {
        app_bound,
        legacy,
        plain,
    }
}

#[test]
fn app_bound_profile_is_rejected_up_front_with_a_message_naming_the_working_path() {
    let err = judge_staged("Brave", "Default", Some(enc(2, 0, 0))).unwrap_err();
    assert_eq!(err.code, BrowserImportCode::AppBoundEncryption);
    assert_eq!(err.code.as_str(), "app_bound_encryption");
    let msg = err.to_string();
    assert!(
        msg.contains("Brave (Default)") && msg.contains("app-bound"),
        "{msg}"
    );
    assert!(
        msg.contains("paste") && msg.contains("cookies.txt"),
        "{msg}"
    );
    assert!(!msg.contains("holding its cookie database"), "{msg}");
}

#[test]
fn signed_out_profile_asks_to_sign_in() {
    let err = judge_staged("Edge", "Profile 1", Some(enc(0, 0, 0))).unwrap_err();
    assert_eq!(err.code, BrowserImportCode::NotSignedIn);
    assert!(err.to_string().contains("Sign in"), "{err}");
}

#[test]
fn readable_and_unclassified_profiles_proceed() {
    assert!(judge_staged("Brave", "Default", Some(enc(1, 1, 0))).is_ok());
    assert!(judge_staged("Chrome", "Default", Some(enc(0, 2, 0))).is_ok());
    assert!(judge_staged("Firefox", "x.default-release", None).is_ok());
}

#[test]
fn stage_failures_map_to_distinct_codes_and_unsupported_falls_through() {
    let locked = stage_failure(
        "Brave",
        &StageError::CopyFailed {
            profile: "Default".into(),
            kind: std::io::ErrorKind::PermissionDenied,
        },
    )
    .expect("locked");
    assert_eq!(locked.code, BrowserImportCode::DatabaseLocked);
    assert!(locked.to_string().contains("Fully quit"), "{locked}");

    let missing = stage_failure(
        "Chrome",
        &StageError::NoProfile {
            searched: std::path::PathBuf::from("C:/nope/User Data"),
        },
    )
    .expect("missing");
    assert_eq!(missing.code, BrowserImportCode::ProfileNotFound);
    assert!(stage_failure("Chrome", &StageError::Unsupported).is_none());
}

#[test]
fn spec_label_never_carries_the_staged_path() {
    assert_eq!(
        spec_label("brave:C:/Users/x/Temp/stage/User Data/Default"),
        "brave"
    );
    assert_eq!(spec_label("firefox"), "firefox");
}

#[test]
fn error_chain_exposes_the_cause_without_changing_the_message() {
    use std::error::Error;
    let e = crate::cookie_errors::BrowserImportError::new(
        BrowserImportCode::ToolMissing,
        "msg".to_string(),
    )
    .with_cause(std::io::Error::other("spawn failed"));
    assert_eq!(e.to_string(), "msg");
    assert!(
        e.source()
            .is_some_and(|s| s.to_string().contains("spawn failed"))
    );
}

/// A tree that outlives every deadline and writes the PID that must die with it to `pid_file`.
/// On Windows that is a grandchild, standing in for the second process of the one-file `yt-dlp.exe`.
fn sleeping_tree(pid_file: &std::path::Path) -> tokio::process::Command {
    #[cfg(windows)]
    {
        let script = format!(
            "$p = Start-Process ping -ArgumentList '-n','30','127.0.0.1' -NoNewWindow -PassThru; \
             Set-Content -LiteralPath '{}' -Value $p.Id; Start-Sleep 30",
            pid_file.display()
        );
        let mut cmd = crate::process_util::silent_tokio_command("powershell");
        cmd.args(["-NoProfile", "-Command", &script]);
        cmd
    }
    #[cfg(not(windows))]
    {
        let mut cmd = crate::process_util::silent_tokio_command("sh");
        cmd.args(["-c", "echo $$ > \"$1\"; exec sleep 30", "sh"])
            .arg(pid_file);
        cmd
    }
}

fn is_alive(pid: u32) -> bool {
    #[cfg(windows)]
    {
        let out = crate::process_util::silent_std_command("tasklist")
            .args(["/FI", &format!("PID eq {pid}"), "/FO", "CSV", "/NH"])
            .output()
            .expect("tasklist");
        String::from_utf8_lossy(&out.stdout).contains(&format!("\"{pid}\""))
    }
    #[cfg(not(windows))]
    {
        crate::process_util::silent_std_command("kill")
            .args(["-0", &pid.to_string()])
            .output()
            .expect("kill -0")
            .status
            .success()
    }
}

async fn read_pid(pid_file: &std::path::Path) -> u32 {
    for _ in 0..200 {
        if let Ok(text) = std::fs::read_to_string(pid_file)
            && let Ok(pid) = text.trim().parse()
        {
            return pid;
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    panic!("the stand-in process never reported its PID");
}

async fn assert_gone(pid: u32) {
    for _ in 0..30 {
        if !is_alive(pid) {
            return;
        }
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    panic!("process {pid} survived");
}

#[tokio::test]
async fn a_run_past_the_deadline_times_out_and_leaves_no_process() {
    let dir = tempfile::tempdir().expect("tempdir");
    let pid_file = dir.path().join("pid");
    let started = std::time::Instant::now();
    let res = run_tree_bounded(sleeping_tree(&pid_file), Duration::from_secs(8)).await;
    assert!(matches!(res, Err(TreeRunError::TimedOut)), "{res:?}");
    assert!(started.elapsed() < Duration::from_secs(20));
    assert_gone(read_pid(&pid_file).await).await;
}

#[tokio::test]
async fn aborting_the_task_kills_the_process_tree() {
    let dir = tempfile::tempdir().expect("tempdir");
    let pid_file = dir.path().join("pid");
    let task = tokio::spawn(run_tree_bounded(
        sleeping_tree(&pid_file),
        Duration::from_secs(60),
    ));
    let pid = read_pid(&pid_file).await;
    assert!(
        is_alive(pid),
        "stand-in {pid} should be running before the abort"
    );
    task.abort();
    assert!(task.await.is_err_and(|e| e.is_cancelled()));
    assert_gone(pid).await;
}
