//! `dalga-cli auth import`: input decoding, failure messages, and "a failed import never clobbers".

use anyhow::Result;
use async_trait::async_trait;
use tempfile::tempdir;
use ytm_cli::{AppConfig, SessionVerifier, import_and_verify_auth, read_auth_input};
use ytm_core::{AuthCredentials, ClientConfig, SessionStatus};
use ytm_store::AppPaths;

const COOKIE: &str = "SID=fake_sid; __Secure-3PAPISID=fake3p; SAPISID=fakesap";

struct AcceptingVerifier;

#[async_trait]
impl SessionVerifier for AcceptingVerifier {
    async fn verify_credentials(
        &self,
        _credentials: &AuthCredentials,
        _config: &ClientConfig,
    ) -> Result<SessionStatus> {
        Ok(SessionStatus {
            authenticated: true,
            account_name: Some("Mock User".to_string()),
            channel_handle: None,
            auth_user: "0".to_string(),
            brand_page_id: None,
        })
    }
}

struct RejectingVerifier;

#[async_trait]
impl SessionVerifier for RejectingVerifier {
    async fn verify_credentials(
        &self,
        _credentials: &AuthCredentials,
        _config: &ClientConfig,
    ) -> Result<SessionStatus> {
        Ok(SessionStatus {
            authenticated: false,
            account_name: None,
            channel_handle: None,
            auth_user: "0".to_string(),
            brand_page_id: None,
        })
    }
}

#[test]
fn utf16_stdin_from_a_powershell_pipe_is_decoded() {
    let mut bytes = vec![0xFF, 0xFE];
    bytes.extend(
        format!("Cookie: {COOKIE}\r\n")
            .encode_utf16()
            .flat_map(u16::to_le_bytes),
    );
    let text = read_auth_input(None, &mut bytes.as_slice()).expect("decode");
    assert!(text.contains("__Secure-3PAPISID=fake3p"), "{text}");
}

#[test]
fn empty_stdin_gets_an_actionable_message() {
    let err = read_auth_input(None, &mut std::io::empty())
        .unwrap_err()
        .to_string();
    assert!(err.contains("stdin") && err.contains("empty"), "{err}");
}

#[test]
fn utf16_file_and_oversized_file_are_handled() {
    let dir = tempdir().expect("tmp");
    let file = dir.path().join("h.txt");
    let mut bytes = vec![0xFF, 0xFE];
    bytes.extend(
        format!("Cookie: {COOKIE}")
            .encode_utf16()
            .flat_map(u16::to_le_bytes),
    );
    std::fs::write(&file, bytes).expect("write");
    let text = read_auth_input(Some(&file), &mut std::io::empty()).expect("file");
    assert!(text.contains("fake3p"));

    let big = dir.path().join("big.txt");
    std::fs::write(&big, vec![b'a'; 1024 * 1024 + 1]).expect("write");
    let err = read_auth_input(Some(&big), &mut std::io::empty())
        .unwrap_err()
        .to_string();
    assert!(err.contains("1 MiB"), "{err}");
}

#[tokio::test]
async fn failed_imports_leave_an_existing_session_untouched() {
    let dir = tempdir().expect("tmp");
    let paths = AppPaths::from_root(dir.path());
    paths.ensure_dirs().expect("dirs");
    let config = AppConfig::default();

    import_and_verify_auth(
        &format!("Cookie: {COOKIE}"),
        &AcceptingVerifier,
        &paths,
        &config,
    )
    .await
    .expect("first import");
    let before = std::fs::read(paths.auth_file()).expect("auth.json");

    // Unparseable input, missing cookie, and a server-side rejection must all leave auth.json alone.
    for (raw, verifier_rejects) in [
        ("garbage without any cookie", false),
        ("Cookie: SID=only_sid", false),
        ("Cookie: SID=a; SAPISID=other_account", true),
    ] {
        let res = if verifier_rejects {
            import_and_verify_auth(raw, &RejectingVerifier, &paths, &config).await
        } else {
            import_and_verify_auth(raw, &AcceptingVerifier, &paths, &config).await
        };
        assert!(res.is_err(), "{raw}");
        assert_eq!(
            std::fs::read(paths.auth_file()).expect("auth.json"),
            before,
            "{raw}"
        );
    }
}

#[tokio::test]
async fn missing_cookie_error_names_cookies_without_values() {
    let dir = tempdir().expect("tmp");
    let paths = AppPaths::from_root(dir.path());
    paths.ensure_dirs().expect("dirs");
    let err = import_and_verify_auth(
        "Cookie: SID=topsecret1; HSID=topsecret2",
        &AcceptingVerifier,
        &paths,
        &AppConfig::default(),
    )
    .await
    .unwrap_err();
    let full = format!("{err:#}");
    assert!(full.contains("SAPISID") && full.contains("HSID"), "{full}");
    assert!(!full.contains("topsecret"), "{full}");
}
