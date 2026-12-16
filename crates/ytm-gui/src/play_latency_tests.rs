use std::time::{Duration, Instant};

use super::{LatencySample, PlayLatency};
use crate::media_source::MediaSource;

fn radio(id: &str) -> MediaSource {
    MediaSource::Radio {
        stationuuid: id.into(),
        url: "http://stream.example.org/x".into(),
    }
}

#[test]
fn a_request_is_sampled_once_with_its_elapsed_time() {
    let start = Instant::now();
    let later = start + Duration::from_millis(820);
    let mut latency = PlayLatency::default();
    latency.begin(&radio("a"), start);
    latency.mark_spawned();
    assert_eq!(
        latency.on_playing(Some(&radio("a")), later),
        Some(LatencySample {
            kind: "radio",
            elapsed_ms: 820,
            spawned: true
        })
    );
    assert_eq!(latency.on_playing(Some(&radio("a")), later), None);
}

#[test]
fn a_different_item_clears_the_request() {
    let start = Instant::now();
    let mut latency = PlayLatency::default();
    latency.begin(&radio("a"), start);
    assert_eq!(latency.on_playing(Some(&radio("b")), start), None);
    assert_eq!(latency.on_playing(Some(&radio("a")), start), None);

    latency.begin(&radio("a"), start);
    latency.begin(&radio("b"), start + Duration::from_millis(100));
    let sample = latency
        .on_playing(Some(&radio("b")), start + Duration::from_millis(150))
        .expect("the newer request is the pending one");
    assert_eq!(sample.elapsed_ms, 50);
}

#[test]
fn automatic_advance_and_cleared_requests_are_not_timed() {
    let start = Instant::now();
    let mut latency = PlayLatency::default();
    latency.skip_next();
    latency.begin(&radio("a"), start);
    assert_eq!(latency.on_playing(Some(&radio("a")), start), None);

    latency.begin(&radio("a"), start);
    latency.clear();
    assert_eq!(latency.on_playing(Some(&radio("a")), start), None);

    latency.skip_next();
    latency.clear();
    latency.begin(&radio("a"), start);
    assert!(latency.on_playing(Some(&radio("a")), start).is_some());
}
