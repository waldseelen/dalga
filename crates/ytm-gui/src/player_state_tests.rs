use super::*;

#[test]
fn seek_absolute_is_ignored_for_live_streams() {
    let (cmd_tx, cmd_rx) = mpsc::channel();
    let snapshot = Arc::new(Mutex::new(PlayerSnapshot {
        is_live: true,
        position_sec: 42.0,
        ..PlayerSnapshot::default()
    }));
    let ctrl = PlayerController {
        snapshot: Arc::clone(&snapshot),
        cmd_tx,
    };
    ctrl.seek_absolute(120.0);
    assert_eq!(snapshot.lock().unwrap().position_sec, 42.0);
    assert!(cmd_rx.try_recv().is_err(), "live stream must not emit seek");
}

#[test]
fn stop_cancels_a_pending_stream_reload() {
    let (cmd_tx, _cmd_rx) = mpsc::channel();
    let snapshot = Arc::new(Mutex::new(PlayerSnapshot {
        is_live: true,
        retry_at: Some(Instant::now()),
        ..PlayerSnapshot::default()
    }));
    let ctrl = PlayerController {
        snapshot: Arc::clone(&snapshot),
        cmd_tx,
    };
    ctrl.stop();
    assert!(snapshot.lock().unwrap().retry_at.is_none());
}

impl super::PlayerController {
    pub(crate) fn pause_for_test(&self) {
        if let Ok(mut snap) = self.snapshot.lock() {
            let video_id = snap.state.video_id().unwrap_or_default().to_string();
            snap.state = super::PlayerState::Paused { video_id };
        }
    }

    /// As if mpv had reported the loaded file.
    pub(crate) fn play_for_test(&self) {
        if let Ok(mut snap) = self.snapshot.lock() {
            let video_id = snap.state.video_id().unwrap_or_default().to_string();
            snap.state = super::PlayerState::Playing { video_id };
        }
    }
}
