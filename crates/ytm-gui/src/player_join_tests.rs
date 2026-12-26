//! A click against a running resolve: what mpv is told to load, and when.

use std::path::Path;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, mpsc};
use std::time::{Duration, Instant};

use serde_json::{Value, json};

use super::{ActorCmd, MpvRuntime, run_mpv_actor_resolving};
use crate::auth_store::AudioQuality;
use crate::media_source::MediaSource;
use crate::player::{PlaybackErrorKind, PlayerSnapshot, PlayerState};
use crate::player_ipc::apply_ipc_event_throttled;
use crate::player_preload::{PreloadCache, Urgency};

/// What reached mpv: `stop`, `pause`, or the target of a `loadfile`.
struct Recorder {
    sent: Arc<Mutex<Vec<String>>>,
    alive: bool,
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
        Ok(())
    }

    fn send(&mut self, value: &Value) -> bool {
        let command = &value["command"];
        let entry = match command[0].as_str() {
            Some("loadfile") => command[1].as_str().map(str::to_string),
            Some("stop") => Some("stop".to_string()),
            Some("set_property") if command[1] == "pause" && command[2] == true => {
                Some("pause".to_string())
            }
            _ => None,
        };
        self.sent.lock().expect("lock").extend(entry);
        true
    }

    fn shutdown(&mut self) {
        self.alive = false;
    }
}

struct Actor {
    tx: mpsc::Sender<ActorCmd>,
    snapshot: Arc<Mutex<PlayerSnapshot>>,
    sent: Arc<Mutex<Vec<String>>>,
    /// Video ids the resolver may answer; `bad...` ones fail.
    open: Arc<Mutex<Vec<String>>>,
    runs: Arc<AtomicUsize>,
    killed: Arc<AtomicUsize>,
    thread: Option<std::thread::JoinHandle<()>>,
}

fn page(id: &str) -> String {
    format!("https://www.youtube.com/watch?v={id}")
}

fn stream(id: &str) -> String {
    format!("https://cdn.example/{id}")
}

fn source(id: &str) -> MediaSource {
    MediaSource::YouTube {
        video_id: id.into(),
    }
}

fn wait_until(done: impl Fn() -> bool) {
    let deadline = Instant::now() + Duration::from_secs(5);
    while !done() {
        assert!(Instant::now() < deadline, "timed out");
        std::thread::sleep(Duration::from_millis(2));
    }
}

/// Long enough for the actor to have polled several times.
fn settle() {
    std::thread::sleep(Duration::from_millis(150));
}

fn actor(join_limit: Duration) -> Actor {
    let open = Arc::new(Mutex::new(Vec::<String>::new()));
    let runs = Arc::new(AtomicUsize::new(0));
    let killed = Arc::new(AtomicUsize::new(0));
    let (release, started, dead) = (Arc::clone(&open), Arc::clone(&runs), Arc::clone(&killed));
    let cache = PreloadCache::with_resolver(Arc::new(move |request, cancel| {
        started.fetch_add(1, Ordering::SeqCst);
        let id = request.video_id.clone();
        loop {
            if cancel.load(Ordering::Relaxed) {
                dead.fetch_add(1, Ordering::SeqCst);
                return None;
            }
            if release.lock().expect("lock").contains(&id) {
                return (!id.starts_with("bad")).then(|| stream(&id));
            }
            std::thread::sleep(Duration::from_millis(1));
        }
    }));
    let snapshot = Arc::new(Mutex::new(PlayerSnapshot::default()));
    let sent = Arc::new(Mutex::new(Vec::new()));
    let mut runtime = Recorder {
        sent: Arc::clone(&sent),
        alive: false,
    };
    let (tx, rx) = mpsc::channel();
    let snap = Arc::clone(&snapshot);
    let thread = std::thread::spawn(move || {
        run_mpv_actor_resolving(rx, snap, None, &mut runtime, cache, join_limit);
    });
    Actor {
        tx,
        snapshot,
        sent,
        open,
        runs,
        killed,
        thread: Some(thread),
    }
}

impl Drop for Actor {
    fn drop(&mut self) {
        let _ = self.tx.send(ActorCmd::Shutdown);
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

impl Actor {
    fn send(&self, cmd: ActorCmd) {
        self.tx.send(cmd).expect("actor runs");
    }

    fn intend(&self, id: &str) {
        let runs = self.runs.load(Ordering::SeqCst);
        self.send(ActorCmd::ResolveAhead {
            video_id: id.into(),
            urgency: Urgency::Click,
        });
        wait_until(|| self.runs.load(Ordering::SeqCst) > runs);
    }

    /// What `PlayerController::mark_loading` leaves behind.
    fn mark(&self, id: &str) {
        let mut snap = self.snapshot.lock().expect("lock");
        snap.state = PlayerState::Loading {
            video_id: id.into(),
            title: id.into(),
        };
        snap.current_source = Some(source(id));
        snap.awaiting_loadfile = true;
    }

    fn click(&self, id: &str) {
        self.mark(id);
        self.send(ActorCmd::Play { source: source(id) });
    }

    fn answer(&self, id: &str) {
        self.open.lock().expect("lock").push(id.into());
    }

    fn sent(&self) -> Vec<String> {
        self.sent.lock().expect("lock").clone()
    }

    fn waits_for(&self, expected: &[String]) {
        wait_until(|| self.sent().len() >= expected.len());
        assert_eq!(self.sent(), expected);
    }
}

const LONG: Duration = Duration::from_secs(30);

#[test]
fn a_click_joins_the_running_resolve_instead_of_starting_another() {
    let a = actor(LONG);
    a.intend("A");
    a.click("A");
    a.waits_for(&["stop".into()]);
    a.answer("A");
    a.waits_for(&["stop".into(), stream("A")]);
    assert_eq!(a.runs.load(Ordering::SeqCst), 1);
    let snap = a.snapshot.lock().expect("lock");
    assert!(snap.direct_stream && !snap.awaiting_loadfile);
}

#[test]
fn a_waiting_click_does_not_hold_up_the_player() {
    let a = actor(LONG);
    a.intend("A");
    a.click("A");
    a.waits_for(&["stop".into()]);
    // Another row is selected while A is still resolving: it must not take A's run.
    a.intend("C");
    a.click("B");
    a.waits_for(&["stop".into(), page("B")]);
    a.answer("A");
    settle();
    assert_eq!(a.sent(), ["stop".to_string(), page("B")]);
}

#[test]
fn a_late_answer_is_not_loaded_under_a_newer_item() {
    let a = actor(LONG);
    a.intend("A");
    a.click("A");
    a.waits_for(&["stop".into()]);
    // The UI has marked B; its `Play` has not reached the actor yet.
    a.mark("B");
    a.answer("A");
    settle();
    assert_eq!(a.sent(), ["stop"]);
}

#[test]
fn nothing_starts_after_stop_or_the_sleep_timer() {
    let a = actor(LONG);
    a.intend("A");
    a.click("A");
    a.waits_for(&["stop".into()]);
    a.snapshot.lock().expect("lock").halt();
    a.send(ActorCmd::Stop);
    a.answer("A");
    settle();
    assert_eq!(a.sent(), ["stop", "stop"]);

    let b = actor(LONG);
    b.intend("B");
    b.click("B");
    b.waits_for(&["stop".into()]);
    b.send(ActorCmd::SetSleepTimer(Duration::from_millis(30)));
    wait_until(|| b.snapshot.lock().expect("lock").state == PlayerState::Stopped);
    b.answer("B");
    settle();
    assert!(!b.sent().contains(&stream("B")), "{:?}", b.sent());
}

#[test]
fn a_pause_pressed_while_waiting_stays() {
    let a = actor(LONG);
    a.intend("A");
    a.click("A");
    a.waits_for(&["stop".into()]);
    a.snapshot.lock().expect("lock").state = PlayerState::Paused {
        video_id: "A".into(),
    };
    a.answer("A");
    a.waits_for(&["stop".into(), stream("A"), "pause".into()]);
}

#[test]
fn a_failed_or_slow_resolve_falls_back_to_the_watch_page() {
    let a = actor(LONG);
    a.intend("bad");
    a.click("bad");
    a.waits_for(&["stop".into()]);
    a.answer("bad");
    a.waits_for(&["stop".into(), page("bad")]);
    assert!(!a.snapshot.lock().expect("lock").direct_stream);

    let slow = actor(Duration::from_millis(60));
    slow.intend("A");
    slow.click("A");
    slow.waits_for(&["stop".into(), page("A")]);
    wait_until(|| slow.killed.load(Ordering::SeqCst) == 1);
}

#[test]
fn a_ready_url_that_fails_is_replaced_by_the_page_once() {
    let a = actor(LONG);
    a.intend("A");
    a.answer("A");
    settle();
    a.click("A");
    a.waits_for(&[stream("A")]);

    let refused = json!({ "event": "end-file", "reason": "error", "file_error": "403" });
    let mut last = None;
    apply_ipc_event_throttled(&refused, &a.snapshot, &mut last, Instant::now(), None);
    {
        let snap = a.snapshot.lock().expect("lock");
        assert!(snap.retry_at.is_some(), "the UI reloads it");
        assert!(snap.state.is_connecting(), "no error is shown yet");
    }
    a.send(ActorCmd::Reload);
    a.waits_for(&[stream("A"), page("A")]);
    assert!(!a.snapshot.lock().expect("lock").direct_stream);
    // The refused URL is not offered again.
    a.click("A");
    a.waits_for(&[stream("A"), page("A"), page("A")]);
}
