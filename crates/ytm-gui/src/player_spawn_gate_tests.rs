use std::path::Path;
use std::sync::{Arc, Mutex, mpsc};

use serde_json::Value;

use super::{ActorCmd, MpvRuntime, run_mpv_actor_with};
use crate::auth_store::AudioQuality;
use crate::media_source::MediaSource;
use crate::player::{PlaybackErrorKind, PlayerSnapshot, PlayerState};

/// mpv that never starts (missing binary): counts how often the actor tried.
struct NeverStarts {
    spawns: u32,
}

impl MpvRuntime for NeverStarts {
    fn is_alive(&mut self) -> bool {
        false
    }

    fn spawn(
        &mut self,
        _vol: f64,
        _cookie_jar: Option<&Path>,
        _quality: AudioQuality,
        _video_mode: bool,
    ) -> Result<(), PlaybackErrorKind> {
        self.spawns += 1;
        Err(PlaybackErrorKind::Other("mpv not found".into()))
    }

    fn send(&mut self, _value: &Value) -> bool {
        false
    }

    fn shutdown(&mut self) {}
}

fn play(id: &str) -> ActorCmd {
    ActorCmd::Play {
        source: MediaSource::YouTube {
            video_id: id.into(),
        },
    }
}

#[test]
fn repeated_play_requests_do_not_relaunch_a_missing_mpv_in_a_tight_loop() {
    let snapshot = Arc::new(Mutex::new(PlayerSnapshot::default()));
    let mut runtime = NeverStarts { spawns: 0 };
    let (tx, rx) = mpsc::channel();
    for id in ["a", "b", "c", "d", "e"] {
        tx.send(play(id)).unwrap();
    }
    tx.send(ActorCmd::Shutdown).unwrap();
    run_mpv_actor_with(rx, Arc::clone(&snapshot), None, &mut runtime);

    // Before the gate every request spawned (5); now only the first one does.
    assert_eq!(runtime.spawns, 1);
    let snap = snapshot.lock().unwrap();
    match &snap.state {
        PlayerState::Error(message) => {
            assert!(message.contains("mpv failed to start"), "{message}");
        }
        other => panic!("expected an error state, got {other:?}"),
    }
}

#[test]
fn only_the_marked_source_ends_the_wait_for_its_loadfile() {
    let snapshot = Arc::new(Mutex::new(PlayerSnapshot {
        current_source: Some(MediaSource::YouTube {
            video_id: "b".into(),
        }),
        awaiting_loadfile: true,
        ..PlayerSnapshot::default()
    }));
    let waiting_after = |id: &str| {
        let (tx, rx) = mpsc::channel();
        tx.send(play(id)).unwrap();
        tx.send(ActorCmd::Shutdown).unwrap();
        run_mpv_actor_with(rx, Arc::clone(&snapshot), None, &mut Accepts);
        snapshot.lock().unwrap().awaiting_loadfile
    };
    assert!(waiting_after("a"), "an older request is still ahead of `b`");
    assert!(!waiting_after("b"));
}

/// mpv that is already running and takes every command.
struct Accepts;

impl MpvRuntime for Accepts {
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

    fn send(&mut self, _value: &Value) -> bool {
        true
    }

    fn shutdown(&mut self) {}
}
