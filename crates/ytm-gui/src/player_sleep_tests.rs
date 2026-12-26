//! The sleep timer against the end of a track, a person's click and a dropped station: the real
//! actor, event parser and UI advance, with a fake mpv.

use std::path::Path;
use std::sync::{Arc, Mutex, mpsc};
use std::thread;
use std::time::{Duration, Instant};

use serde_json::{Value, json};

use super::actor::{MpvRuntime, run_mpv_actor_with};
use super::{PlaybackErrorKind, PlayerController, PlayerSnapshot, PlayerState};
use crate::app::YtmGuiApp;
use crate::auth_store::AudioQuality;
use crate::media_source::PlayableItem;
use crate::playback_ops::{poll_track_end_advance, start_playing_item};
use crate::transport::play_pause;

type Ops = Arc<Mutex<Vec<Value>>>;

struct FakeMpv(Ops);

impl MpvRuntime for FakeMpv {
    fn is_alive(&mut self) -> bool {
        true
    }

    fn spawn(
        &mut self,
        _vol: f64,
        _cookie_jar: Option<&Path>,
        _quality: AudioQuality,
        _video_mode: bool,
    ) -> Result<(), PlaybackErrorKind> {
        Ok(())
    }

    fn send(&mut self, value: &Value) -> bool {
        self.0.lock().unwrap().push(value["command"].clone());
        true
    }

    fn shutdown(&mut self) {}
}

fn wait_until(what: &str, ready: impl Fn() -> bool) {
    let deadline = Instant::now() + Duration::from_secs(2);
    while !ready() {
        assert!(Instant::now() < deadline, "timed out waiting for {what}");
        thread::sleep(Duration::from_millis(5));
    }
}

fn loads(ops: &Ops) -> Vec<String> {
    let ops = ops.lock().unwrap();
    ops.iter()
        .filter(|op| op[0] == "loadfile")
        .map(|op| op[1].as_str().unwrap_or_default().to_string())
        .collect()
}

fn paused_by_timer(ops: &Ops) -> bool {
    let pause = json!(["set_property", "pause", true]);
    ops.lock().unwrap().contains(&pause)
}

/// What mpv's event reader does with one line.
fn mpv_says(app: &YtmGuiApp, event: Value) {
    crate::player_ipc::apply_ipc_event_throttled(
        &event,
        &app.player.snapshot,
        &mut None,
        Instant::now(),
        None,
    );
}

/// The first of two local files is playing.
fn playing_first_of_two() -> (YtmGuiApp, Ops) {
    let (cmd_tx, _worker) = mpsc::channel();
    let (_events, evt_rx) = mpsc::channel();
    let mut app = YtmGuiApp::init_with_channels(cmd_tx, evt_rx, "./backups".to_string(), None);
    let ops = Ops::default();
    let snapshot = Arc::new(Mutex::new(PlayerSnapshot::default()));
    let (tx, rx) = mpsc::channel();
    let (actor_snap, mut runtime) = (Arc::clone(&snapshot), FakeMpv(Arc::clone(&ops)));
    thread::spawn(move || run_mpv_actor_with(rx, actor_snap, None, &mut runtime));
    app.player = PlayerController {
        snapshot,
        cmd_tx: tx,
    };
    let items: Vec<PlayableItem> = ["a.mp3", "b.mp3"]
        .iter()
        .map(|name| PlayableItem::from_local_path(Path::new(name)))
        .collect();
    app.play_queue.start_with_items(items.clone(), 0, 1);
    start_playing_item(&items[0], &mut app);
    wait_until("the first file", || loads(&ops).len() == 1);
    mpv_says(&app, json!({ "event": "file-loaded" }));
    (app, ops)
}

fn fire_sleep_timer(app: &YtmGuiApp, ops: &Ops) {
    app.player.set_sleep_timer(Duration::from_millis(20));
    wait_until("the timer", || paused_by_timer(ops));
}

fn track_ends(app: &YtmGuiApp) {
    mpv_says(app, json!({ "event": "end-file", "reason": "eof" }));
}

#[test]
fn a_track_that_ended_before_the_timer_fired_starts_nothing_and_play_goes_on() {
    let (mut app, ops) = playing_first_of_two();
    track_ends(&app);
    fire_sleep_timer(&app, &ops); // no frame was drawn in between
    poll_track_end_advance(&mut app);
    assert_eq!(app.player.snapshot().state, PlayerState::Stopped);
    thread::sleep(Duration::from_millis(30));
    assert_eq!(loads(&ops).len(), 1, "nothing starts by itself");

    play_pause(&mut app);
    wait_until("the next file", || loads(&ops).len() == 2);
    assert!(loads(&ops)[1].ends_with("b.mp3"), "{:?}", loads(&ops));
}

#[test]
fn an_end_reported_after_the_timer_paused_starts_nothing() {
    let (mut app, ops) = playing_first_of_two();
    fire_sleep_timer(&app, &ops);
    track_ends(&app);
    poll_track_end_advance(&mut app);
    thread::sleep(Duration::from_millis(30));
    assert_eq!(loads(&ops).len(), 1);
}

#[test]
fn pausing_and_resuming_keeps_the_automatic_next_track() {
    let (mut app, ops) = playing_first_of_two();
    play_pause(&mut app); // a person's pause
    mpv_says(
        &app,
        json!({ "event": "property-change", "name": "pause", "data": true }),
    );
    play_pause(&mut app);
    track_ends(&app);
    poll_track_end_advance(&mut app);
    wait_until("the next file", || loads(&ops).len() == 2);

    // The same after the timer, once the person pressed play again.
    let (mut app, ops) = playing_first_of_two();
    fire_sleep_timer(&app, &ops);
    play_pause(&mut app);
    track_ends(&app);
    poll_track_end_advance(&mut app);
    wait_until("the next file", || loads(&ops).len() == 2);
}

#[test]
fn a_click_after_the_deadline_is_not_undone_by_the_overdue_timer() {
    let (mut app, ops) = playing_first_of_two();
    // Run out, but the actor has not looked yet.
    app.player.snapshot.lock().unwrap().sleep_deadline = Some(Instant::now());
    let next = app.play_queue.advance().cloned().expect("second file");
    start_playing_item(&next, &mut app);
    wait_until("the clicked file", || loads(&ops).len() == 2);
    thread::sleep(Duration::from_millis(50));
    let state = app.player.snapshot().state;
    assert!(matches!(state, PlayerState::Loading { .. }), "{state:?}");
    assert!(!ops.lock().unwrap().contains(&json!(["stop"])));
}

#[test]
fn a_station_that_drops_after_the_timer_is_not_reconnected() {
    let (app, ops) = playing_first_of_two();
    app.player.snapshot.lock().unwrap().is_live = true;
    fire_sleep_timer(&app, &ops);
    track_ends(&app);
    let snap = app.player.snapshot();
    assert_eq!(snap.retry_at, None, "a reload would start it again");
    assert_eq!(snap.state, PlayerState::Stopped);
}
