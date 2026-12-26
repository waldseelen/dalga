use std::sync::atomic::AtomicUsize;
use std::sync::mpsc;

use super::*;
use crate::player_resolve::build_preload_args;

/// A resolver that runs until told to answer, and records what was started and killed.
struct Gate {
    cache: PreloadCache,
    started: mpsc::Receiver<String>,
    open: Arc<Mutex<Vec<String>>>,
    killed: Arc<AtomicUsize>,
}

fn gate() -> Gate {
    let (tx, started) = mpsc::channel();
    let open = Arc::new(Mutex::new(Vec::<String>::new()));
    let killed = Arc::new(AtomicUsize::new(0));
    let (release, dead) = (Arc::clone(&open), Arc::clone(&killed));
    let cache = PreloadCache::with_resolver(Arc::new(move |request, cancel| {
        let id = request.video_id.clone();
        let _ = tx.send(id.clone());
        loop {
            if cancel.load(Ordering::Relaxed) {
                dead.fetch_add(1, Ordering::SeqCst);
                return None;
            }
            if release.lock().expect("lock").contains(&id) {
                return (!id.starts_with("bad")).then(|| format!("https://cdn.example/{id}"));
            }
            std::thread::sleep(Duration::from_millis(1));
        }
    }));
    Gate {
        cache,
        started,
        open,
        killed,
    }
}

fn request(video_id: &str) -> ResolveRequest {
    ResolveRequest {
        video_id: video_id.into(),
        cookie_jar: None,
        quality: AudioQuality::AutoPremium,
    }
}

impl Gate {
    fn next_start(&self) -> String {
        self.started
            .recv_timeout(Duration::from_secs(5))
            .expect("a resolve starts")
    }

    fn no_more_starts(&self) {
        let extra = self.started.recv_timeout(Duration::from_millis(100));
        assert!(extra.is_err(), "unexpected resolve: {extra:?}");
    }

    fn finish(&self, video_id: &str) {
        self.open.lock().expect("lock").push(video_id.into());
        wait_until(|| !matches!(self.cache.lookup(video_id), Resolution::Running(_)));
    }

    fn running(&self, video_id: &str) -> bool {
        matches!(self.cache.lookup(video_id), Resolution::Running(_))
    }
}

fn wait_until(done: impl Fn() -> bool) {
    let deadline = Instant::now() + Duration::from_secs(5);
    while !done() {
        assert!(Instant::now() < deadline, "timed out");
        std::thread::sleep(Duration::from_millis(1));
    }
}

#[test]
fn one_intent_resolve_runs_at_a_time_next_to_the_next_track() {
    let g = gate();
    g.cache.prefetch_next(request("next"));
    assert_eq!(g.next_start(), "next");
    g.cache.prefetch_intent(request("a"), Urgency::Dwell);
    assert_eq!(g.next_start(), "a");
    g.cache.prefetch_intent(request("b"), Urgency::Dwell);
    assert_eq!(g.next_start(), "b");
    wait_until(|| g.killed.load(Ordering::SeqCst) == 1);
    assert!(!g.running("a"));
    assert!(g.running("next"), "the next track is left alone");
}

#[test]
fn a_clicked_row_is_not_replaced_by_the_pointer_and_nothing_starts_twice() {
    let g = gate();
    g.cache.prefetch_intent(request("a"), Urgency::Click);
    assert_eq!(g.next_start(), "a");
    g.cache.prefetch_intent(request("b"), Urgency::Dwell);
    g.cache.prefetch_intent(request("a"), Urgency::Dwell);
    g.cache.prefetch_next(request("a"));
    g.no_more_starts();
    assert!(g.running("a"));
    g.cache.prefetch_intent(request("c"), Urgency::Click);
    assert_eq!(g.next_start(), "c");
    assert!(g.running("a"), "it moved to the next-track lane");
    g.finish("a");
    g.finish("c");
    g.cache.prefetch_intent(request("a"), Urgency::Click);
    g.no_more_starts();
    assert_eq!(
        g.cache.lookup("a"),
        Resolution::Ready("https://cdn.example/a".into())
    );
}

#[test]
fn a_failed_video_is_not_resolved_again_ahead_of_a_click() {
    let g = gate();
    g.cache.prefetch_intent(request("bad"), Urgency::Dwell);
    assert_eq!(g.next_start(), "bad");
    g.finish("bad");
    assert_eq!(g.cache.lookup("bad"), Resolution::Missing);
    g.cache.prefetch_intent(request("bad"), Urgency::Click);
    g.cache.prefetch_next(request("bad"));
    g.no_more_starts();
}

#[test]
fn a_cancelled_resolve_leaves_nothing_behind() {
    let g = gate();
    g.cache.prefetch_intent(request("a"), Urgency::Dwell);
    assert_eq!(g.next_start(), "a");
    g.cache.clear();
    wait_until(|| g.killed.load(Ordering::SeqCst) == 1);
    assert_eq!(g.cache.lookup("a"), Resolution::Missing);
    // A cancel is not a failure: the video can be tried again.
    g.cache.prefetch_intent(request("a"), Urgency::Dwell);
    assert_eq!(g.next_start(), "a");
}

#[test]
fn cache_returns_fresh_url_and_evicts_expired_and_overflow() {
    let cache = PreloadCache::default();
    let t0 = Instant::now();
    cache.insert_at(
        "vid1".into(),
        "https://cdn.example/1".into(),
        t0,
        Duration::from_secs(60),
    );
    assert_eq!(
        cache.lookup_at("vid1", t0 + Duration::from_secs(30)),
        Resolution::Ready("https://cdn.example/1".into())
    );
    assert_eq!(
        cache.lookup_at("vid1", t0 + Duration::from_secs(61)),
        Resolution::Missing
    );

    for i in 0..8 {
        cache.insert_at(
            format!("v{i}"),
            format!("https://cdn.example/{i}"),
            t0,
            Duration::from_secs(60 + i as u64),
        );
    }
    assert_eq!(cache.lookup_at("v0", t0), Resolution::Missing);
    assert!(matches!(cache.lookup_at("v7", t0), Resolution::Ready(_)));
}

#[test]
fn a_signed_in_resolve_asks_the_same_clients_as_mpv() {
    let jar = PathBuf::from("/tmp/cookies.txt");
    let args = build_preload_args("abc123", Some(&jar), AudioQuality::AutoPremium);
    assert!(args.iter().any(|a| a == "--no-playlist"));
    assert!(args.iter().any(|a| a == "-g"));
    assert!(args.iter().any(|a| a == "--cookies"));
    assert!(args.iter().any(|a| a.contains("abc123")));
    assert!(args.iter().any(|a| a == SIGNED_IN_CLIENTS));
    assert!(!args.iter().any(|a| a == ANON_AUDIO_CLIENTS));
    let anon = build_preload_args("abc123", None, AudioQuality::AutoPremium);
    assert!(anon.iter().any(|a| a == ANON_AUDIO_CLIENTS));
}
