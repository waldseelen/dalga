use std::sync::mpsc;

use super::*;
use crate::state::WorkerEvent;

type Session = AsyncState<SessionStatus, SessionError>;

fn status() -> SessionStatus {
    SessionStatus {
        authenticated: true,
        account_name: Some("Tester".to_string()),
        channel_handle: None,
        auth_user: "0".to_string(),
        brand_page_id: None,
    }
}

fn expired() -> Session {
    AsyncState::Failed(SessionError::Expired("401".to_string()))
}

#[test]
fn each_session_state_maps_to_one_view_and_action() {
    let failed = |e: SessionError| -> Session { AsyncState::Failed(e) };
    let cases = [
        (
            expired(),
            false,
            AccountView::Expired,
            Some(AccountAction::Reconnect),
        ),
        (
            failed(SessionError::Unreachable("dns".to_string())),
            false,
            AccountView::Unreachable,
            Some(AccountAction::TryAgain),
        ),
        (
            failed(SessionError::Other("shape".to_string())),
            false,
            AccountView::CheckFailed,
            Some(AccountAction::TryAgain),
        ),
        (
            AsyncState::Idle,
            true,
            AccountView::NotConnected,
            Some(AccountAction::Connect),
        ),
        (AsyncState::Idle, false, AccountView::Unknown, None),
        (
            AsyncState::Loading(String::new()),
            false,
            AccountView::Checking,
            None,
        ),
        (
            AsyncState::Ready(status()),
            false,
            AccountView::Connected,
            None,
        ),
    ];
    for (session, no_account, view, action) in cases {
        let got = account_view(&session, no_account, false, None);
        assert_eq!(got, view);
        assert_eq!(got.action(), action, "{got:?}");
        assert_eq!(got.needs_strip(), action.is_some(), "{got:?}");
    }
}

#[test]
fn offline_browsing_keeps_an_indicator_but_never_hides_an_expired_sign_in() {
    let ready: Session = AsyncState::Ready(status());
    let offline = account_view(&ready, false, true, None);
    assert_eq!(offline, AccountView::Offline);
    assert_eq!(offline.action(), Some(AccountAction::TryAgain));
    assert_eq!(
        account_view(&expired(), false, true, None),
        AccountView::Expired
    );
}

#[test]
fn a_running_connect_outranks_the_session_and_only_a_browser_wait_can_be_cancelled() {
    for (stage, cancel) in [
        (ConnectStage::Listening, true),
        (ConnectStage::WaitingForBrowser, true),
        (ConnectStage::NoExtensionAnswer, true),
        (ConnectStage::ExtensionSeen, true),
        (ConnectStage::WaitingForSignIn, true),
        (ConnectStage::Received, false),
        (ConnectStage::Verifying, false),
    ] {
        let view = account_view(&expired(), false, false, Some(stage));
        assert_eq!(view, AccountView::Connecting(stage));
        assert!(view.needs_strip());
        assert_eq!(view.action(), cancel.then_some(AccountAction::Cancel));
    }
    for stage in [
        ConnectStage::Done,
        ConnectStage::Cancelled,
        ConnectStage::TimedOut,
        ConnectStage::Failed(crate::account_state::ConnectFailure::Browser),
    ] {
        assert_eq!(
            account_view(&expired(), false, false, Some(stage)),
            AccountView::Expired
        );
    }
}

#[test]
fn an_unreachable_youtube_never_asks_to_sign_in_again() {
    for view in [
        AccountView::Unreachable,
        AccountView::CheckFailed,
        AccountView::Offline,
    ] {
        assert_eq!(view.action(), Some(AccountAction::TryAgain));
    }
}

fn app() -> (
    YtmGuiApp,
    mpsc::Receiver<WorkerCmd>,
    mpsc::Sender<WorkerEvent>,
) {
    let (cmd_tx, cmd_rx) = mpsc::channel();
    let (evt_tx, evt_rx) = mpsc::channel();
    let app = YtmGuiApp::init_with_channels(cmd_tx, evt_rx, "./backups".to_string(), None);
    while cmd_rx.try_recv().is_ok() {}
    (app, cmd_rx, evt_tx)
}

fn connects(cmd_rx: &mpsc::Receiver<WorkerCmd>) -> usize {
    cmd_rx
        .try_iter()
        .filter(|c| matches!(c, WorkerCmd::ConnectWithExtension))
        .count()
}

fn has_error(app: &YtmGuiApp) -> bool {
    let now = app.now_ms();
    app.status_bus.current(now).is_some_and(|m| m.is_error)
}

fn fail_connect(app: &mut YtmGuiApp, evt_tx: &mpsc::Sender<WorkerEvent>) {
    let failed = ConnectStage::Failed(crate::account_state::ConnectFailure::Browser);
    evt_tx
        .send(WorkerEvent::ConnectProgress(failed))
        .expect("send");
    evt_tx
        .send(WorkerEvent::AuthNotice {
            ok: false,
            message: "Could not open the browser.".to_string(),
        })
        .expect("send");
    app.drain_events();
}

#[test]
fn a_second_connect_press_is_ignored_and_a_new_attempt_drops_old_errors() {
    let (mut app, cmd_rx, evt_tx) = app();
    app.run_account_action(AccountAction::Connect);
    app.run_account_action(AccountAction::Reconnect);
    assert_eq!(connects(&cmd_rx), 1);

    fail_connect(&mut app, &evt_tx);
    assert!(has_error(&app));
    app.run_account_action(AccountAction::Connect);
    assert_eq!(connects(&cmd_rx), 1, "a failed attempt can be retried");
    assert!(!has_error(&app), "the old error left with the new attempt");
}

#[test]
fn a_verified_import_announces_first_sign_in_and_reconnection() {
    for (previous, expected) in [
        (AsyncState::Idle, "Session imported: Tester"),
        (expired(), "Reconnected: Tester"),
        (AsyncState::Ready(status()), "Reconnected: Tester"),
    ] {
        let (mut app, _cmd_rx, evt_tx) = app();
        app.gui_config.ui_lang = crate::contracts::UiLang::En;
        app.session = previous;
        app.on_connect_progress(ConnectStage::Verifying);
        assert!(
            app.status_bus
                .current(app.now_ms())
                .is_none_or(|notice| notice.category != StatusCategory::Auth)
        );
        evt_tx
            .send(WorkerEvent::AuthImported(status()))
            .expect("send");
        app.drain_events();
        assert_eq!(app.account_view(), AccountView::Connected);
        assert_eq!(app.connect_stage, Some(ConnectStage::Done));
        let notice = app
            .status_bus
            .current(app.now_ms())
            .expect("success notice");
        assert!(!notice.is_error);
        assert_eq!(notice.text, expected);
    }
}

#[test]
fn a_connect_error_expires_and_never_outlives_a_success() {
    let (mut app, _cmd_rx, evt_tx) = app();
    fail_connect(&mut app, &evt_tx);
    let later = app.now_ms() + crate::status_bus::PASSING_ERROR_TTL_MS;
    assert!(app.status_bus.current(later).is_none(), "not sticky");

    evt_tx
        .send(WorkerEvent::SessionLoaded(Ok(status())))
        .expect("send");
    app.drain_events();
    assert!(!has_error(&app));
}

#[test]
fn a_browser_report_that_raced_a_cancel_does_not_restart_the_connect() {
    let (mut app, _cmd_rx, _evt_tx) = app();
    app.start_connect();
    app.on_connect_progress(ConnectStage::ExtensionSeen);
    assert_eq!(app.connect_stage, Some(ConnectStage::ExtensionSeen));
    app.on_connect_progress(ConnectStage::Cancelled);
    app.on_connect_progress(ConnectStage::WaitingForSignIn);
    assert_eq!(app.connect_stage, Some(ConnectStage::Cancelled));
}

#[test]
fn try_again_rechecks_and_cancel_asks_the_worker_to_stop() {
    let (mut app, cmd_rx, _evt_tx) = app();
    app.run_account_action(AccountAction::TryAgain);
    assert!(app.session.is_loading());
    app.run_account_action(AccountAction::Cancel);
    let sent: Vec<WorkerCmd> = cmd_rx.try_iter().collect();
    assert!(matches!(
        sent.as_slice(),
        [WorkerCmd::RecheckSession, WorkerCmd::CancelConnect]
    ));
}
