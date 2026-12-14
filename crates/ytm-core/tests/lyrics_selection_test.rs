//! Deterministic state-machine tests for the quiet-window arbiter, upgrade-only behaviour,
//! pinning and the source cycler. The reducer has no clock: the quiet window is an event.

use std::sync::Arc;

use ytm_core::lyrics::selection::{Candidate, payload_quality};
use ytm_core::{
    LyricsPayload, LyricsProvider as P, LyricsSelection, ProviderOutcome, RichLine, RichLyrics,
    SelectionState, TimedLyricLine, TimedWord, cycle_pin,
};

fn plain(t: &str) -> ProviderOutcome {
    ProviderOutcome::Found(Arc::new(LyricsPayload::Plain(t.into())))
}

fn synced(t: &str) -> ProviderOutcome {
    ProviderOutcome::Found(Arc::new(LyricsPayload::Synced(vec![TimedLyricLine {
        start_ms: 0,
        end_ms: 1000,
        text: t.into(),
    }])))
}

fn words(t: &str) -> ProviderOutcome {
    let mut line = RichLine::new(0, 2000, t);
    line.words = vec![TimedWord {
        start_ms: 0,
        end_ms: 1000,
        text: t.into(),
    }];
    ProviderOutcome::Found(Arc::new(LyricsPayload::Rich(RichLyrics {
        lines: vec![line],
        ..RichLyrics::default()
    })))
}

fn race(pin: Option<P>) -> LyricsSelection {
    LyricsSelection::new(vec![P::YouTubeMusic, P::Lrclib, P::YouTubeCaptions], pin)
}

fn shown(sel: &LyricsSelection) -> Option<P> {
    sel.displayed().map(|c: &Candidate| c.provider)
}

#[test]
fn faster_low_rank_provider_waits_for_the_quiet_window() {
    let mut sel = race(None);
    assert_eq!(sel.state(), SelectionState::Pending);
    sel.offer(P::YouTubeCaptions, plain("captions text"));
    assert_eq!(
        sel.state(),
        SelectionState::Pending,
        "must not flash a weak source"
    );
    assert!(sel.wants_quiet_window());
    sel.quiet_window_elapsed();
    assert_eq!(sel.state(), SelectionState::Displayable(P::YouTubeCaptions));
    assert!(!sel.wants_quiet_window());
}

#[test]
fn slow_top_rank_provider_upgrades_seamlessly_inside_and_after_the_window() {
    // Arrives inside the window: the weak answer is never displayed at all.
    let mut sel = race(None);
    sel.offer(P::Lrclib, synced("lrclib"));
    assert_eq!(sel.state(), SelectionState::Pending);
    sel.offer(P::YouTubeMusic, synced("ytm"));
    assert_eq!(sel.state(), SelectionState::Displayable(P::YouTubeMusic));
    assert_eq!(shown(&sel), Some(P::YouTubeMusic));

    // Arrives after the window: shown weak first, then replaced (upgrade only).
    let mut late = race(None);
    late.offer(P::Lrclib, synced("lrclib"));
    late.quiet_window_elapsed();
    assert_eq!(shown(&late), Some(P::Lrclib));
    late.offer(P::YouTubeMusic, synced("ytm"));
    assert_eq!(shown(&late), Some(P::YouTubeMusic));

    // A later, lower-ranked answer never downgrades what is on screen.
    late.offer(P::YouTubeCaptions, plain("caps"));
    assert_eq!(shown(&late), Some(P::YouTubeMusic));
}

#[test]
fn quality_beats_rank_so_plain_text_never_hides_synced_lyrics() {
    let mut sel = race(None);
    sel.offer(P::YouTubeMusic, plain("plain ytm"));
    sel.offer(P::Lrclib, synced("synced lrclib"));
    sel.quiet_window_elapsed();
    assert_eq!(shown(&sel), Some(P::Lrclib));
    assert!(payload_quality(&LyricsPayload::Plain("x".into())) < 2);
    // Word timing outranks line timing from a better-ranked provider.
    sel.offer(P::YouTubeCaptions, words("word synced"));
    assert_eq!(shown(&sel), Some(P::YouTubeCaptions));
}

#[test]
fn pinned_provider_is_displayed_the_moment_it_arrives_and_others_wait_for_it() {
    let mut sel = race(Some(P::Lrclib));
    sel.offer(P::YouTubeMusic, synced("ytm"));
    assert_eq!(
        sel.state(),
        SelectionState::Pending,
        "waits: the pinned source may still arrive"
    );
    sel.offer(P::Lrclib, plain("pinned plain"));
    assert_eq!(sel.state(), SelectionState::Displayable(P::Lrclib));
    assert_eq!(
        shown(&sel),
        Some(P::Lrclib),
        "pin outranks quality and rank"
    );

    // Pinned source fails: fall back to the best remaining after the window.
    let mut fb = race(Some(P::Lrclib));
    fb.offer(P::YouTubeMusic, synced("ytm"));
    fb.offer(P::Lrclib, ProviderOutcome::Empty);
    fb.quiet_window_elapsed();
    assert_eq!(shown(&fb), Some(P::YouTubeMusic));

    // A pin on a provider that is not in this race never stalls the others.
    let mut off = LyricsSelection::new(vec![P::Lrclib], Some(P::YouTubeMusic));
    off.offer(P::Lrclib, synced("l"));
    assert_eq!(off.state(), SelectionState::Displayable(P::Lrclib));

    // Changing the pin re-selects instantly from the kept answers.
    let mut sel2 = race(None);
    sel2.offer(P::YouTubeMusic, synced("ytm"));
    sel2.offer(P::Lrclib, synced("lrclib"));
    assert_eq!(shown(&sel2), Some(P::YouTubeMusic));
    sel2.set_pin(Some(P::Lrclib));
    assert_eq!(shown(&sel2), Some(P::Lrclib));
    sel2.set_pin(None);
    assert_eq!(shown(&sel2), Some(P::YouTubeMusic));
}

#[test]
fn rejected_only_when_every_provider_settled_without_lyrics() {
    let mut sel = race(None);
    sel.offer(P::YouTubeMusic, ProviderOutcome::Empty);
    sel.offer(P::Lrclib, plain("   "));
    assert_eq!(sel.state(), SelectionState::Pending);
    sel.offer(P::YouTubeCaptions, ProviderOutcome::Failed);
    assert_eq!(sel.state(), SelectionState::Rejected);
    assert!(sel.available().is_empty());
}

#[test]
fn instrumental_marker_is_displayable_but_loses_to_real_lyrics() {
    let inst = ProviderOutcome::Found(Arc::new(LyricsPayload::Rich(RichLyrics::instrumental(
        P::Lrclib,
    ))));
    let mut sel = race(None);
    sel.offer(P::Lrclib, inst);
    sel.quiet_window_elapsed();
    assert_eq!(shown(&sel), Some(P::Lrclib));
    sel.offer(P::YouTubeMusic, plain("actual words"));
    assert_eq!(shown(&sel), Some(P::YouTubeMusic));
}

#[test]
fn cached_seed_shows_immediately_and_is_evicted_by_an_authoritative_empty() {
    let mut sel = race(None);
    sel.seed_cached(
        P::YouTubeMusic,
        Arc::new(LyricsPayload::Plain("cached".into())),
    );
    assert_eq!(shown(&sel), Some(P::YouTubeMusic), "stale-while-revalidate");
    assert!(sel.displayed().expect("shown").from_cache);
    sel.offer(P::YouTubeMusic, ProviderOutcome::Failed);
    assert_eq!(
        shown(&sel),
        Some(P::YouTubeMusic),
        "offline keeps the cached copy"
    );
    sel.offer(P::YouTubeMusic, ProviderOutcome::Empty);
    assert_eq!(shown(&sel), None, "provider says there are no lyrics");
}

#[test]
fn source_cycler_walks_auto_then_alternatives_then_back_to_auto() {
    let avail = [P::YouTubeMusic, P::Lrclib, P::YouTubeCaptions];
    let mut pin = None;
    let mut seen = Vec::new();
    for _ in 0..4 {
        let displayed = pin.or(Some(avail[0]));
        pin = cycle_pin(pin, displayed, &avail);
        seen.push(pin);
    }
    assert_eq!(
        seen,
        vec![
            Some(P::Lrclib),
            Some(P::YouTubeCaptions),
            None,
            Some(P::Lrclib)
        ]
    );
    assert_eq!(
        cycle_pin(None, Some(P::Lrclib), &[P::Lrclib]),
        None,
        "single source: nothing to cycle"
    );
    assert_eq!(
        cycle_pin(Some(P::LocalFile), None, &avail),
        Some(P::Lrclib),
        "stale pin recovers"
    );
}
