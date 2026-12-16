use ytm_core::CoreError;

use super::*;

fn http(message: &str) -> SessionError {
    classify(&CoreError::HttpError(message.to_string()))
}

fn api(code: &str) -> SessionError {
    classify(&CoreError::ApiError {
        code: code.to_string(),
        message: "x".to_string(),
    })
}

#[test]
fn auth_rejections_are_expired() {
    for err in [
        classify(&CoreError::AuthExpired),
        classify(&CoreError::MissingCookie),
        http("HTTP 401 on account/account_menu: {}"),
        http("HTTP 403 on account/account_menu: {}"),
        api("401"),
        signed_out(),
    ] {
        assert!(err.is_expired(), "{err:?}");
        assert_eq!(ConnectFailure::from(&err), ConnectFailure::Rejected);
    }
}

#[test]
fn transport_failures_and_server_errors_are_unreachable() {
    for err in [
        http("error sending request: connection refused"),
        http("operation timed out"),
        http("HTTP 500 on account/account_menu: 401 403"),
        http("HTTP 502 on account/account_menu: "),
        classify(&CoreError::RateLimited {
            status: 503,
            retry_after_ms: None,
        }),
        api("503"),
    ] {
        assert!(matches!(err, SessionError::Unreachable(_)), "{err:?}");
        assert_eq!(err.key(), Key::AuthUnreachable);
    }
}

#[test]
fn everything_else_is_other_and_the_http_body_is_never_searched() {
    for err in [
        http("HTTP 404 on account/account_menu: 401 Unauthorized"),
        api("GATED_FEATURE"),
        classify(&CoreError::ParseError {
            context: "c".to_string(),
            detail: "d".to_string(),
        }),
    ] {
        assert!(matches!(err, SessionError::Other(_)), "{err:?}");
    }
}

#[test]
fn import_errors_keep_their_type_through_anyhow_context() {
    let rejected = anyhow::Error::new(CoreError::AuthExpired).context("canary");
    assert!(classify_import(&rejected).is_expired());
    let offline = anyhow::Error::new(CoreError::HttpError("dns error".to_string()));
    assert!(matches!(
        classify_import(&offline),
        SessionError::Unreachable(_)
    ));
    assert!(matches!(
        classify_import(&anyhow::anyhow!("file is larger than 1 MiB")),
        SessionError::Other(_)
    ));
}
