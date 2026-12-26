use std::sync::mpsc;

use super::*;
use crate::media_source::{MediaSource, PlayableItem};
use crate::state::WorkerCmd;

fn radio_item() -> PlayableItem {
    let mut item = PlayableItem::from_local_path(std::path::Path::new("x"));
    item.source = MediaSource::Radio {
        stationuuid: "u1".into(),
        url: "https://radio.example/live".into(),
    };
    item
}

fn app_with_station() -> (YtmGuiApp, mpsc::Receiver<WorkerCmd>) {
    let (cmd_tx, cmd_rx) = mpsc::channel();
    let (_evt_tx, evt_rx) = mpsc::channel();
    let mut app = YtmGuiApp::init_with_channels(cmd_tx, evt_rx, "./backups".to_string(), None);
    app.play_queue.start_with_items(vec![radio_item()], 0, 1);
    (app, cmd_rx)
}

fn vetted_urls(rx: &mpsc::Receiver<WorkerCmd>) -> usize {
    rx.try_iter()
        .filter(|c| matches!(c, WorkerCmd::VetRadioStream { .. }))
        .count()
}

#[test]
fn play_starts_the_restored_queue_item_when_nothing_is_loaded() {
    let (mut app, rx) = app_with_station();
    assert_eq!(app.player.snapshot().state, PlayerState::Stopped);
    play_pause(&mut app);
    assert!(app.player.snapshot().state.is_connecting());
    assert_eq!(vetted_urls(&rx), 1);
}

#[test]
fn retrying_a_failed_station_shows_loading_and_checks_its_host_again() {
    let (mut app, rx) = app_with_station();
    app.player.mark_loading(&radio_item());
    app.player.fail_loading("blocked".into());
    play_pause(&mut app);
    assert!(app.player.snapshot().state.is_connecting());
    assert_eq!(vetted_urls(&rx), 1);
}

#[test]
fn dedicated_media_keys_do_not_act_as_a_toggle() {
    let playing = PlayerState::Playing {
        video_id: String::new(),
    };
    let paused = PlayerState::Paused {
        video_id: String::new(),
    };
    assert!(!media_key_toggles(MediaKeyEvent::Play, &playing));
    assert!(media_key_toggles(MediaKeyEvent::Play, &paused));
    assert!(media_key_toggles(MediaKeyEvent::Pause, &playing));
    assert!(!media_key_toggles(MediaKeyEvent::Pause, &paused));
    assert!(media_key_toggles(MediaKeyEvent::TogglePause, &playing));
}
