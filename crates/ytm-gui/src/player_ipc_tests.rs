use serde_json::json;

use super::*;
use crate::player::should_defer_configure;

fn apply_ipc_event(event: &Value, snapshot: &Arc<Mutex<PlayerSnapshot>>) -> bool {
    let mut last = None;
    apply_ipc_event_throttled(event, snapshot, &mut last, Instant::now(), None)
}

#[test]
fn ipc_events_update_position_pause_codec_bitrate_and_eof() {
    let snap = Arc::new(Mutex::new(PlayerSnapshot {
        state: PlayerState::Loading {
            video_id: "vid1".into(),
            title: "Song".into(),
        },
        ..PlayerSnapshot::default()
    }));
    let prop =
        |name: &str, data: Value| json!({ "event": "property-change", "name": name, "data": data });
    let t0 = Instant::now();
    let mut last = None;

    assert!(apply_ipc_event(
        &json!({ "event": "playback-restart" }),
        &snap
    ));
    assert!(apply_ipc_event_throttled(
        &prop("time-pos", json!(12.0)),
        &snap,
        &mut last,
        t0,
        None
    ));
    assert!(!apply_ipc_event_throttled(
        &prop("time-pos", json!(12.1)),
        &snap,
        &mut last,
        t0 + Duration::from_millis(50),
        None
    ));
    assert!(apply_ipc_event_throttled(
        &prop("time-pos", json!(12.3)),
        &snap,
        &mut last,
        t0 + Duration::from_millis(250),
        None
    ));
    assert!(apply_ipc_event(
        &prop("audio-codec-name", json!("opus")),
        &snap
    ));
    assert!(apply_ipc_event(
        &prop("audio-bitrate", json!(160_400.0)),
        &snap
    ));
    assert!(apply_ipc_event(&prop("pause", json!(true)), &snap));
    assert!((snap.lock().expect("lock").position_sec - 12.3).abs() < f64::EPSILON);

    assert!(apply_ipc_event(
        &json!({ "event": "end-file", "reason": "eof" }),
        &snap
    ));

    let locked = snap.lock().expect("lock");
    assert!(matches!(locked.state, PlayerState::Paused { .. }));
    assert_eq!(locked.codec_name.as_deref(), Some("opus"));
    assert_eq!(locked.bitrate_kbps, Some(160));
    assert_eq!(locked.ended_counter, 1);
    assert!(locked.position_sec.abs() < f64::EPSILON);
}

#[test]
fn classify_mpv_log_error_and_defer_policy() {
    assert!(!should_defer_configure(&PlayerState::Stopped));
    for s in [
        PlayerState::Playing {
            video_id: "v".into(),
        },
        PlayerState::Paused {
            video_id: "v".into(),
        },
    ] {
        assert!(should_defer_configure(&s));
    }
    for (line, kind) in [
        (
            "Sign in to confirm you're not a bot",
            PlaybackErrorKind::CookieExpired,
        ),
        ("geo-restricted", PlaybackErrorKind::GeoBlocked),
        ("age-restricted", PlaybackErrorKind::AgeRestricted),
        ("yt-dlp: not found", PlaybackErrorKind::MissingYtdlp),
        ("could not resolve host", PlaybackErrorKind::Network),
        ("unknown failure", PlaybackErrorKind::Other("f".into())),
    ] {
        assert_eq!(classify_mpv_log_error(line, "f"), kind);
    }
}

#[test]
fn playback_restart_after_pause_preserves_paused_state() {
    let snap = Arc::new(Mutex::new(PlayerSnapshot {
        state: PlayerState::Loading {
            video_id: "vid1".into(),
            title: "Song".into(),
        },
        ..PlayerSnapshot::default()
    }));
    let pause_evt = json!({ "event": "property-change", "name": "pause", "data": true });
    let resume_evt = json!({ "event": "property-change", "name": "pause", "data": false });
    let restart_evt = json!({ "event": "playback-restart" });

    assert!(apply_ipc_event(&pause_evt, &snap));
    assert_eq!(
        snap.lock().expect("lock").state,
        PlayerState::Paused {
            video_id: "vid1".into()
        }
    );

    assert!(!apply_ipc_event(&restart_evt, &snap));
    assert_eq!(
        snap.lock().expect("lock").state,
        PlayerState::Paused {
            video_id: "vid1".into()
        }
    );

    assert!(apply_ipc_event(&resume_evt, &snap));
    assert_eq!(
        snap.lock().expect("lock").state,
        PlayerState::Playing {
            video_id: "vid1".into()
        }
    );
}

#[test]
fn live_snapshot_ignores_duration_property() {
    let snap = Arc::new(Mutex::new(PlayerSnapshot {
        is_live: true,
        ..PlayerSnapshot::default()
    }));
    let prop = json!({ "event": "property-change", "name": "duration", "data": 35.0 });
    // Live sources never adopt mpv's growing duration and never request a repaint for it.
    assert!(!apply_ipc_event(&prop, &snap));
    assert!(snap.lock().expect("lock").duration_sec.abs() < f64::EPSILON);
}

#[test]
fn time_pos_throttles_slower_when_window_is_inactive() {
    let snap = Arc::new(Mutex::new(PlayerSnapshot {
        window_active: false,
        ..PlayerSnapshot::default()
    }));
    let prop = |sec: f64| json!({ "event": "property-change", "name": "time-pos", "data": sec });
    let t0 = Instant::now();
    let mut last = None;

    assert!(apply_ipc_event_throttled(
        &prop(1.0),
        &snap,
        &mut last,
        t0,
        None
    ));
    assert!(!apply_ipc_event_throttled(
        &prop(1.5),
        &snap,
        &mut last,
        t0 + Duration::from_millis(500),
        None
    ));
    assert!(apply_ipc_event_throttled(
        &prop(2.6),
        &snap,
        &mut last,
        t0 + Duration::from_millis(1600),
        None
    ));
}

#[test]
fn core_idle_transitions_playing_to_buffering_and_back() {
    let snap = Arc::new(Mutex::new(PlayerSnapshot {
        state: PlayerState::Playing {
            video_id: "vid1".into(),
        },
        ..PlayerSnapshot::default()
    }));
    let idle_on = json!({ "event": "property-change", "name": "core-idle", "data": true });
    let idle_off = json!({ "event": "property-change", "name": "core-idle", "data": false });

    assert!(apply_ipc_event(&idle_on, &snap));
    assert_eq!(
        snap.lock().unwrap().state,
        PlayerState::Buffering {
            video_id: "vid1".into()
        }
    );
    assert!(apply_ipc_event(&idle_off, &snap));
    assert_eq!(
        snap.lock().unwrap().state,
        PlayerState::Playing {
            video_id: "vid1".into()
        }
    );
}

#[test]
fn youtube_transient_error_retries_twice_before_terminal_error() {
    let snap = Arc::new(Mutex::new(PlayerSnapshot {
        state: PlayerState::Loading {
            video_id: "yt1".into(),
            title: "Track".into(),
        },
        current_source: Some(MediaSource::YouTube {
            video_id: "yt1".into(),
        }),
        ..PlayerSnapshot::default()
    }));
    let err_evt = json!({ "event": "end-file", "reason": "error", "file_error": "timed out" });

    assert!(apply_ipc_event(&err_evt, &snap));
    assert!(matches!(
        snap.lock().unwrap().state,
        PlayerState::Retrying { attempt: 1, .. }
    ));
    assert!(apply_ipc_event(&err_evt, &snap));
    assert!(matches!(
        snap.lock().unwrap().state,
        PlayerState::Retrying { attempt: 2, .. }
    ));
    assert!(apply_ipc_event(&err_evt, &snap));
    assert!(matches!(snap.lock().unwrap().state, PlayerState::Error(_)));
}

#[test]
fn unpause_report_while_connecting_is_not_playback() {
    let unpaused = json!({ "event": "property-change", "name": "pause", "data": false });
    let connecting = [
        PlayerState::Loading {
            video_id: "vid1".into(),
            title: "Song".into(),
        },
        PlayerState::Retrying {
            video_id: "vid1".into(),
            attempt: 1,
        },
    ];
    for state in connecting {
        let snap = Arc::new(Mutex::new(PlayerSnapshot {
            state: state.clone(),
            ..PlayerSnapshot::default()
        }));
        assert!(!apply_ipc_event(&unpaused, &snap));
        assert_eq!(snap.lock().expect("lock").state, state);
    }
}

#[test]
fn previous_item_events_cannot_start_an_item_whose_loadfile_is_not_sent() {
    let loading = PlayerState::Loading {
        video_id: String::new(),
        title: "Station B".into(),
    };
    let snap = Arc::new(Mutex::new(PlayerSnapshot {
        state: loading.clone(),
        awaiting_loadfile: true,
        ..PlayerSnapshot::default()
    }));
    for event in [
        json!({ "event": "file-loaded" }),
        json!({ "event": "playback-restart" }),
        json!({ "event": "end-file", "reason": "eof" }),
        json!({ "event": "end-file", "reason": "error" }),
    ] {
        assert!(!apply_ipc_event(&event, &snap), "{event}");
        let held = snap.lock().expect("lock");
        assert_eq!(held.state, loading, "{event}");
        assert_eq!(held.ended_counter, 0, "{event}");
    }

    snap.lock().expect("lock").awaiting_loadfile = false;
    assert!(apply_ipc_event(&json!({ "event": "file-loaded" }), &snap));
}

fn live_snapshot() -> Arc<Mutex<PlayerSnapshot>> {
    Arc::new(Mutex::new(PlayerSnapshot {
        state: PlayerState::Loading {
            video_id: String::new(),
            title: "Station".into(),
        },
        is_live: true,
        current_source: Some(MediaSource::Radio {
            stationuuid: "u1".into(),
            url: "https://radio.example/live".into(),
        }),
        ..PlayerSnapshot::default()
    }))
}

#[test]
fn a_station_that_keeps_closing_the_stream_is_retried_then_goes_offline() {
    let snap = live_snapshot();
    let loaded = json!({ "event": "file-loaded" });
    let eof = json!({ "event": "end-file", "reason": "eof" });
    for attempt in 1..=2 {
        assert!(apply_ipc_event(&loaded, &snap));
        assert!(apply_ipc_event(&eof, &snap));
        let s = snap.lock().expect("lock");
        assert_eq!(
            s.state,
            PlayerState::Retrying {
                video_id: String::new(),
                attempt
            }
        );
        assert!(s.retry_at.is_some());
        assert_eq!(s.ended_counter, 0, "radio never advances the queue");
    }
    apply_ipc_event(&loaded, &snap);
    apply_ipc_event(&eof, &snap);
    let s = snap.lock().expect("lock");
    assert_eq!(s.state, PlayerState::Offline);
    assert!(s.retry_at.is_none());
}

#[test]
fn a_station_that_played_for_a_while_gets_a_fresh_retry_budget() {
    let snap = live_snapshot();
    let t0 = Instant::now();
    let mut last = None;
    let mut at = |event: Value, secs: u64| {
        let now = t0 + Duration::from_secs(secs);
        apply_ipc_event_throttled(&event, &snap, &mut last, now, None)
    };
    let eof = json!({ "event": "end-file", "reason": "eof" });
    at(json!({ "event": "file-loaded" }), 0);
    at(eof.clone(), 1);
    at(json!({ "event": "file-loaded" }), 3);
    at(
        json!({ "event": "property-change", "name": "time-pos", "data": 15.0 }),
        18,
    );
    at(eof, 19);
    assert_eq!(
        snap.lock().expect("lock").state,
        PlayerState::Retrying {
            video_id: String::new(),
            attempt: 1
        }
    );
}

#[test]
fn only_an_open_audio_output_asks_for_the_mixer_icon() {
    let event =
        |name: &str, data: Value| json!({"event": "property-change", "name": name, "data": data});
    let params = json!({"samplerate": 48000, "format": "float"});
    assert!(opened_audio_output(&event(
        "audio-out-params",
        params.clone()
    )));
    assert!(!opened_audio_output(&event(
        "audio-out-params",
        Value::Null
    )));
    assert!(!opened_audio_output(&event("audio-params", params)));
    assert!(!opened_audio_output(
        &json!({"event": "property-change", "name": "audio-out-params"})
    ));
}
