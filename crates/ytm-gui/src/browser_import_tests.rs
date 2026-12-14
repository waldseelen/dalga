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
