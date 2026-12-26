use std::sync::mpsc;

use super::*;
use crate::gui_config::GuiAppConfig;
use crate::state::WorkerEvent;

fn app() -> (YtmGuiApp, mpsc::Receiver<WorkerCmd>) {
    let (cmd_tx, cmd_rx) = mpsc::channel();
    let (_evt_tx, evt_rx) = mpsc::channel();
    let app = YtmGuiApp::init_with_channels(cmd_tx, evt_rx, "./backups".to_string(), None);
    (app, cmd_rx)
}

fn saved(rx: &mpsc::Receiver<WorkerCmd>) -> Vec<String> {
    rx.try_iter()
        .filter_map(|cmd| match cmd {
            WorkerCmd::SaveLastView(view) => Some(view),
            _ => None,
        })
        .collect()
}

fn config(mode: AppMode, last_view: &str) -> GuiAppConfig {
    GuiAppConfig {
        app_mode: Some(mode),
        last_view: Some(last_view.to_string()),
        ..Default::default()
    }
}

#[test]
fn a_view_round_trips_through_config_toml() {
    for text in [
        "browse",
        "browse:history",
        "radio:favorites",
        "local:artists",
        "inspector:PL123",
        "dedupe:LM",
        "queue",
        "settings",
    ] {
        let (mut first, _rx) = app();
        open(&mut first, AppMode::Radio, Some(text));
        let written = View::of(&first).encode();
        assert_eq!(written, text);

        let toml = toml::to_string(&config(AppMode::Radio, &written)).expect("serialise");
        let back: GuiAppConfig = toml::from_str(&toml).expect("parse");
        assert_eq!(back.last_view.as_deref(), Some(text));
    }
}

#[test]
fn an_old_or_unknown_value_opens_the_mode_tab_and_keeps_the_other_settings() {
    let old: GuiAppConfig = toml::from_str("reduced_motion = true\n").expect("old file");
    assert_eq!(old.last_view, None);
    let newer: GuiAppConfig =
        toml::from_str("reduced_motion = true\nlast_view = \"hologram:42\"\n").expect("unknown");
    assert!(newer.reduced_motion);
    for text in ["hologram:42", "radio:hologram", "", ":"] {
        let (mut app, _rx) = app();
        open(&mut app, AppMode::LocalMusic, Some(text));
        let expected = if text.starts_with("radio") {
            GuiTab::Radio
        } else {
            GuiTab::LocalLibrary
        };
        assert_eq!(app.active_tab, expected, "{text:?}");
    }
}

#[test]
fn the_first_config_reopens_the_view_and_a_later_one_does_not() {
    let (mut app, rx) = app();
    let cfg = config(AppMode::Radio, "local:albums");
    app.apply_event(WorkerEvent::GuiConfigLoaded(cfg.clone()));
    assert_eq!(app.active_tab, GuiTab::LocalLibrary);
    assert_eq!(app.local_lib.sub_view, LocalSubView::Albums);
    app.active_tab = GuiTab::Radio;
    app.apply_event(WorkerEvent::GuiConfigLoaded(cfg));
    assert_eq!(app.active_tab, GuiTab::Radio);
    // Restoring is not a change worth writing.
    assert!(saved(&rx).is_empty());
}

#[test]
fn a_burst_of_clicks_is_written_once_and_closing_writes_at_once() {
    let (mut app, rx) = app();
    let t0 = Instant::now();
    app.active_tab = GuiTab::Radio;
    assert_eq!(tick(&mut app, t0, false), None, "no config yet");

    app.apply_event(WorkerEvent::GuiConfigLoaded(config(
        AppMode::Radio,
        "radio",
    )));
    for (at, tab) in [
        (0, GuiTab::Settings),
        (300, GuiTab::Watch),
        (600, GuiTab::Radio),
    ] {
        app.active_tab = tab;
        assert!(tick(&mut app, t0 + Duration::from_millis(at), false).is_some());
    }
    app.radio.sub_view = RadioSubView::Recent;
    tick(&mut app, t0 + Duration::from_millis(900), false);
    assert!(saved(&rx).is_empty());
    assert_eq!(tick(&mut app, t0 + Duration::from_secs(3), false), None);
    assert_eq!(saved(&rx), ["radio:recent"]);

    app.active_tab = GuiTab::Download;
    tick(&mut app, t0 + Duration::from_secs(4), true);
    assert_eq!(saved(&rx), ["download"]);
}

#[test]
fn a_restored_playlist_is_loaded_when_the_library_arrives_without_a_cached_copy() {
    let (mut app, rx) = app();
    app.apply_event(WorkerEvent::GuiConfigLoaded(config(
        AppMode::YouTubeMusic,
        "inspector:PL9",
    )));
    let summary = ytm_core::PlaylistSummary {
        id: "PL9".into(),
        title: "Nine".into(),
        track_count: None,
        owned: true,
        is_liked_music: false,
    };
    app.apply_event(WorkerEvent::LibraryLoaded(Ok(vec![summary])));
    let loads = rx
        .try_iter()
        .filter(|c| matches!(c, WorkerCmd::LoadPlaylist(id) if id == "PL9"))
        .count();
    assert_eq!(loads, 1);
}
