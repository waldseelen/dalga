use std::path::Path;
use std::sync::{Arc, Mutex, mpsc};
use std::thread;
use std::time::{Duration, Instant};

use serde_json::{Value, json};

use super::{ActorCmd, MpvRuntime, run_mpv_actor_with};
use crate::auth_store::AudioQuality;
use crate::media_source::MediaSource;
use crate::player::{PlaybackErrorKind, PlayerSnapshot, PlayerState};

/// mpv that records every spawn and command it is given.
#[derive(Default, Clone)]
struct Recorder {
    alive: bool,
    ops: Arc<Mutex<Vec<Value>>>,
}

impl MpvRuntime for Recorder {
    fn is_alive(&mut self) -> bool {
        self.alive
    }

    fn spawn(
        &mut self,
        _vol: f64,
        _cookie_jar: Option<&Path>,
        _quality: AudioQuality,
        _video_mode: bool,
    ) -> Result<(), PlaybackErrorKind> {
        self.alive = true;
        self.ops.lock().unwrap().push(json!("spawn"));
        Ok(())
    }

    fn send(&mut self, value: &Value) -> bool {
        if self.alive {
            self.ops.lock().unwrap().push(value["command"].clone());
        }
        self.alive
    }

    fn shutdown(&mut self) {
        self.alive = false;
    }
}

fn playing() -> Arc<Mutex<PlayerSnapshot>> {
    Arc::new(Mutex::new(PlayerSnapshot {
        state: PlayerState::Playing {
            video_id: "V1".into(),
        },
        ..PlayerSnapshot::default()
    }))
}

/// Run the actor on its own thread while `drive` talks to it; returns what reached mpv.
fn run_live(
    snapshot: &Arc<Mutex<PlayerSnapshot>>,
    drive: impl FnOnce(&mpsc::Sender<ActorCmd>, &Arc<Mutex<Vec<Value>>>),
) -> Vec<Value> {
    let (tx, rx) = mpsc::channel();
    let mut runtime = Recorder {
        alive: true,
        ..Recorder::default()
    };
    let ops = Arc::clone(&runtime.ops);
    let actor_snap = Arc::clone(snapshot);
    let actor = thread::spawn(move || run_mpv_actor_with(rx, actor_snap, None, &mut runtime));
    drive(&tx, &ops);
    tx.send(ActorCmd::Shutdown).unwrap();
    actor.join().unwrap();
    let ops = ops.lock().unwrap();
    ops.clone()
}

fn wait_for(ops: &Arc<Mutex<Vec<Value>>>, wanted: &Value) -> bool {
    let deadline = Instant::now() + Duration::from_secs(2);
    while Instant::now() < deadline {
        if ops.lock().unwrap().contains(wanted) {
            return true;
        }
        thread::sleep(Duration::from_millis(5));
    }
    false
}

fn pause() -> Value {
    json!(["set_property", "pause", true])
}

#[test]
fn sleep_timer_pauses_playback_without_any_ui_frame() {
    let snapshot = playing();
    // Nothing but the actor runs here: no egui context, no frame, no poll.
    let ops = run_live(&snapshot, |tx, ops| {
        tx.send(ActorCmd::SetSleepTimer(Duration::from_millis(40)))
            .unwrap();
        assert!(wait_for(ops, &pause()), "expiry must pause mpv");
    });
    assert_eq!(ops, vec![pause()]);
    let snap = snapshot.lock().unwrap();
    assert!(matches!(snap.state, PlayerState::Paused { .. }));
    assert_eq!(snap.sleep_deadline, None, "the timer must show disarmed");
}

#[test]
fn cancelling_disarms_and_rearming_replaces_the_deadline() {
    let snapshot = playing();
    let ops = run_live(&snapshot, |tx, ops| {
        let arm = |ms| {
            tx.send(ActorCmd::SetSleepTimer(Duration::from_millis(ms)))
                .unwrap();
        };
        arm(300);
        tx.send(ActorCmd::CancelSleepTimer).unwrap();
        thread::sleep(Duration::from_millis(450));
        assert!(ops.lock().unwrap().is_empty(), "cancelled: no pause");
        arm(60_000);
        arm(40);
        assert!(wait_for(ops, &pause()), "the new deadline counts");
    });
    assert_eq!(ops, vec![pause()]);
}

#[test]
fn expiry_during_a_load_stops_it_instead_of_letting_it_start() {
    let snapshot = playing();
    snapshot.lock().unwrap().state = PlayerState::Retrying {
        video_id: "R".into(),
        attempt: 1,
    };
    snapshot.lock().unwrap().retry_at = Some(Instant::now() + Duration::from_secs(60));
    run_live(&snapshot, |tx, ops| {
        tx.send(ActorCmd::SetSleepTimer(Duration::from_millis(20)))
            .unwrap();
        assert!(wait_for(ops, &json!(["stop"])));
    });
    let snap = snapshot.lock().unwrap();
    assert_eq!(snap.state, PlayerState::Stopped);
    assert_eq!(snap.retry_at, None, "no reload after bedtime");
}

#[test]
fn every_spawned_mpv_gets_the_equalizer_and_speed_before_its_file() {
    let snapshot = playing();
    let mut runtime = Recorder::default();
    let ops = Arc::clone(&runtime.ops);
    let (tx, rx) = mpsc::channel();
    for cmd in [
        ActorCmd::SetAudioFilters("equalizer=f=60:g=6".into()),
        ActorCmd::SetPlaybackSpeed(1.25),
        ActorCmd::Play {
            source: MediaSource::YouTube {
                video_id: "V1".into(),
            },
        },
        ActorCmd::SetVideoMode(true),
        ActorCmd::Shutdown,
    ] {
        tx.send(cmd).unwrap();
    }
    run_mpv_actor_with(rx, Arc::clone(&snapshot), None, &mut runtime);

    let ops = ops.lock().unwrap();
    let spawns: Vec<usize> = (0..ops.len()).filter(|&i| ops[i] == "spawn").collect();
    assert_eq!(spawns.len(), 2, "first play and video switch: {ops:?}");
    for start in spawns {
        let before_file: Vec<&Value> = ops[start..]
            .iter()
            .take_while(|op| op[0] != "loadfile")
            .collect();
        for wanted in [
            json!(["af", "set", "equalizer=f=60:g=6"]),
            json!(["set_property", "speed", 1.25]),
        ] {
            assert!(before_file.contains(&&wanted), "missing {wanted}: {ops:?}");
        }
    }
}

#[test]
fn a_reload_checks_the_stream_host_again_like_a_play() {
    let _policy = crate::player_target::lan_policy_lock();
    let snapshot = playing();
    let station = MediaSource::Radio {
        stationuuid: "u".into(),
        url: "http://nas.local:8000/live".into(),
    };
    let loads = |ops: &[Value]| ops.iter().filter(|op| op[0] == "loadfile").count();
    let ops = run_live(&snapshot, |tx, ops| {
        // Frames drawn by other tests write the default (off) back, so ask until it loaded.
        for attempt in 0.. {
            assert!(attempt < 100, "the station never loaded");
            ytm_core::set_allow_lan_streams(true);
            tx.send(ActorCmd::Play {
                source: station.clone(),
            })
            .unwrap();
            tx.send(ActorCmd::Ipc(json!({ "command": ["played", attempt] })))
                .unwrap();
            assert!(wait_for(ops, &json!(["played", attempt])));
            if loads(&ops.lock().unwrap()) > 0 {
                break;
            }
        }
        ytm_core::set_allow_lan_streams(false);
        tx.send(ActorCmd::Reload).unwrap();
        tx.send(ActorCmd::Ipc(json!({ "command": ["after"] })))
            .unwrap();
        assert!(wait_for(ops, &json!(["after"])));
    });
    assert_eq!(loads(&ops), 1, "{ops:?}");
    assert!(matches!(
        snapshot.lock().unwrap().state,
        PlayerState::Error(_)
    ));
}
