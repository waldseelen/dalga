use std::sync::mpsc;

use super::*;
use crate::state::WorkerEvent;

fn app() -> YtmGuiApp {
    let (cmd_tx, _cmd_rx) = mpsc::channel();
    let (_evt_tx, evt_rx) = mpsc::channel();
    YtmGuiApp::init_with_channels(cmd_tx, evt_rx, "./backups".to_string(), None)
}

fn level_of(app: &YtmGuiApp, area: Key) -> Level {
    collect(app)
        .into_iter()
        .find(|l| l.area == area)
        .expect("every area has a line")
        .level
}

#[test]
fn nothing_that_was_never_checked_is_reported_as_fine() {
    let mut app = app();
    app.apply_event(WorkerEvent::YtStartupSkipped);
    for line in collect(&app) {
        assert_eq!(line.level, Level::Quiet, "{line:?}");
        assert!(!line.text.is_empty());
    }
    assert!(activity(&app).is_none());
}

#[test]
fn failures_and_running_work_are_named() {
    let mut app = app();
    app.offline_mode = true;
    assert_eq!(level_of(&app, Key::StatusYouTube), Level::Warn);
    app.library = AsyncState::Failed("HTTP 500".into());
    assert_eq!(level_of(&app, Key::StatusLibrary), Level::Error);
    app.local_lib.scanning = true;
    assert_eq!(level_of(&app, Key::StatusLocal), Level::Busy);
    app.apply_event(WorkerEvent::LocalScanFinished(Err(
        "Local scan failed: disk".into(),
    )));
    assert!(!app.local_lib.scanning, "a failed scan must not spin on");
}

#[test]
fn templates_take_their_values_in_order() {
    assert_eq!(fill("{} run, {} wait", &[2, 5]), "2 run, 5 wait");
}
