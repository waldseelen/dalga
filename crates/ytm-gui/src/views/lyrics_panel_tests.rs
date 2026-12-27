use super::*;
use crate::i18n::Key;
use crate::views::lyrics_panel_model::{
    LyricsUi, active_line_target_offset, active_row, detect_external_seek, interlude_text_and_tick,
    is_offline_error, ms_until_next_word, plain_copy_text, repaint_delay_ms, rows,
    scroll_anim_offset, seek_target_sec, source_key, sung_prefix_len,
};
use ytm_core::{LineKind, LyricsProvider, RichLine, RichLyrics, TimedWord};

fn rich(starts: &[u64]) -> LyricsPayload {
    LyricsPayload::Rich(RichLyrics {
        lines: starts
            .iter()
            .map(|s| RichLine::new(*s, s + 900, format!("line {s}")))
            .collect(),
        is_instrumental: false,
        source_provider: Some(LyricsProvider::Lrclib),
    })
}

#[test]
fn active_row_tracks_the_last_started_line_and_reports_the_wait_for_the_next() {
    let payload = rich(&[1_000, 4_000, 9_000]);
    let rows = rows(&payload);
    assert_eq!(active_row(&rows, 0), (None, Some(1_000)));
    assert_eq!(active_row(&rows, 1_000), (Some(0), Some(3_000)));
    assert_eq!(active_row(&rows, 5_500), (Some(1), Some(3_500)));
    assert_eq!(active_row(&rows, 60_000), (Some(2), None));
}

#[test]
fn manual_scroll_pauses_following_until_resume() {
    let mut ui = LyricsUi::default();
    assert!(ui.should_follow(Some(0)));
    ui.last_active = Some(0);
    assert!(!ui.should_follow(Some(0)), "same line: nothing to follow");
    assert!(ui.should_follow(Some(1)));

    ui.on_scroll(ScrollEvent::UserScrolled);
    assert!(!ui.should_follow(Some(2)), "user is reading elsewhere");

    ui.on_scroll(ScrollEvent::Resume);
    assert!(
        ui.should_follow(Some(1)),
        "resume snaps back to the active line"
    );
    assert!(!ui.should_follow(None));
}

#[test]
fn track_change_clears_requests_offset_and_scroll_pause() {
    let mut ui = LyricsUi {
        offset_ms: 300,
        account_free_requested: true,
        ytm_requested: true,
        scroll_paused: true,
        ..LyricsUi::default()
    };
    ui.reset_for(Some("next"));
    assert_eq!(ui.video_id.as_deref(), Some("next"));
    assert_eq!(ui.offset_ms, 0);
    assert!(!ui.account_free_requested && !ui.ytm_requested && !ui.scroll_paused);
}

#[test]
fn seek_target_undoes_the_offset_and_never_goes_negative() {
    assert!((seek_target_sec(10_000, 500) - 10.5).abs() < f64::EPSILON);
    assert!((seek_target_sec(10_000, -500) - 9.5).abs() < f64::EPSILON);
    assert!(seek_target_sec(200, -5_000).abs() < f64::EPSILON);
    let playback_ms = (seek_target_sec(42_000, -1_500) * 1000.0) as u64;
    assert_eq!(lyric_position_ms(playback_ms, -1_500), 42_000);
}

#[test]
fn source_badge_names_the_provider() {
    assert_eq!(source_key(LyricsProvider::Lrclib), Key::LyricsSourceLrclib);
    assert_eq!(
        source_key(LyricsProvider::LocalFile),
        Key::LyricsSourceLocal
    );
}

#[test]
fn automatic_choice_prefers_user_file_then_timing_quality_and_pin_overrides_it() {
    let mut ui = LyricsUi::default();
    ui.offer(
        LyricsProvider::YouTubeMusic,
        LyricsPayload::Plain("x".into()),
    );
    ui.offer(LyricsProvider::Lrclib, rich(&[0, 1_000]));
    assert_eq!(ui.selected().map(|(p, _)| *p), Some(LyricsProvider::Lrclib));
    assert!(ui.can_cycle());

    ui.pin = Some(LyricsProvider::YouTubeMusic);
    assert_eq!(
        ui.selected().map(|(p, _)| *p),
        Some(LyricsProvider::YouTubeMusic)
    );
    ui.pin = Some(LyricsProvider::YouTubeCaptions);
    assert_eq!(
        ui.selected().map(|(p, _)| *p),
        Some(LyricsProvider::Lrclib),
        "a pinned source that never answered falls back to automatic"
    );

    ui.pin = None;
    ui.offer(
        LyricsProvider::LocalFile,
        LyricsPayload::Plain("mine".into()),
    );
    assert_eq!(
        ui.selected().map(|(p, _)| *p),
        Some(LyricsProvider::LocalFile)
    );
    ui.offer(
        LyricsProvider::LocalFile,
        LyricsPayload::Plain("mine 2".into()),
    );
    assert_eq!(ui.candidates.len(), 3, "one answer per source");
}

#[test]
fn cycler_walks_the_other_sources_and_returns_to_automatic() {
    let mut ui = LyricsUi::default();
    assert_eq!(ui.next_pin(), None, "nothing to cycle with one source");
    ui.offer(LyricsProvider::Lrclib, rich(&[0]));
    ui.offer(
        LyricsProvider::YouTubeMusic,
        LyricsPayload::Plain("x".into()),
    );
    ui.pin = ui.next_pin();
    assert_eq!(ui.pin, Some(LyricsProvider::YouTubeMusic));
    ui.pin = ui.next_pin();
    assert_eq!(ui.pin, None);
}

#[test]
fn word_sweep_splits_on_the_last_started_word_whatever_the_spacing() {
    let w = |start: u64, text: &str| TimedWord {
        start_ms: start,
        end_ms: start + 400,
        text: text.to_string(),
    };
    let text = "Şarkı söyle bana";
    let words = [w(1_000, "Şarkı "), w(2_000, "söyle"), w(3_000, " bana")];
    assert_eq!(sung_prefix_len(text, &words, 500), 0);
    assert_eq!(&text[..sung_prefix_len(text, &words, 1_000)], "Şarkı");
    assert_eq!(&text[..sung_prefix_len(text, &words, 2_500)], "Şarkı söyle");
    assert_eq!(sung_prefix_len(text, &words, 9_000), text.len());
    assert_eq!(ms_until_next_word(&words, 2_500), Some(500));
    assert_eq!(ms_until_next_word(&words, 9_000), None);
    assert_eq!(sung_prefix_len("abc", &[w(0, "zzz")], 10), 0);
}

#[test]
fn timed_repaints_stop_when_paused_or_when_the_window_is_inactive() {
    assert_eq!(repaint_delay_ms(Some(3_000), true, true), Some(500));
    assert_eq!(repaint_delay_ms(Some(120), true, true), Some(120));
    assert_eq!(repaint_delay_ms(Some(1), true, true), Some(16));
    assert_eq!(repaint_delay_ms(Some(120), false, true), None);
    assert_eq!(repaint_delay_ms(Some(120), true, false), None);
    assert_eq!(repaint_delay_ms(None, true, true), None);
}

#[test]
fn scroll_animation_respects_reduced_motion_and_anchor_places_line_at_third() {
    let target = active_line_target_offset(600.0, 300.0, 1_000.0);
    assert!((target - 500.0).abs() < 0.01);

    let (mid, running) = scroll_anim_offset(0.0, 100.0, 0.09, false);
    assert!(running && mid > 50.0 && mid < 100.0);

    let (done, running) = scroll_anim_offset(0.0, 100.0, 0.20, false);
    assert!(!running && (done - 100.0).abs() < f32::EPSILON);

    let (snapped, running) = scroll_anim_offset(0.0, 100.0, 0.01, true);
    assert!(!running && (snapped - 100.0).abs() < f32::EPSILON);
}

#[test]
fn external_seek_and_interlude_and_copy_helpers() {
    assert!(detect_external_seek(
        Some(1_000),
        Some(0.0),
        10_000,
        0.1,
        true
    ));
    assert!(!detect_external_seek(
        Some(1_000),
        Some(0.0),
        2_000,
        1.0,
        true
    ));
    assert!(!detect_external_seek(
        Some(1_000),
        Some(0.0),
        1_000,
        5.0,
        false
    ));
    assert!(detect_external_seek(
        Some(10_000),
        Some(5.0),
        4_000,
        5.1,
        false
    ));

    let (idle, tick) = interlude_text_and_tick(false, 0, Some(10_000), ResolvedLang::En);
    assert_eq!(idle, "· · ·");
    assert_eq!(tick, None);
    let (active_en, tick) = interlude_text_and_tick(true, 4_300, Some(10_000), ResolvedLang::En);
    assert_eq!(active_en, "· · ·  6 s");
    assert_eq!(tick, Some(700));
    let (active_tr, _) = interlude_text_and_tick(true, 4_300, Some(10_000), ResolvedLang::Tr);
    assert_eq!(active_tr, "· · ·  6 sn");

    let payload = LyricsPayload::Rich(RichLyrics {
        lines: vec![
            RichLine::new(0, 1_000, "First"),
            RichLine {
                start_ms: 1_000,
                end_ms: 8_000,
                text: String::new(),
                words: Vec::new(),
                kind: LineKind::Interlude,
            },
            RichLine::new(8_000, 9_000, "Second"),
        ],
        is_instrumental: false,
        source_provider: Some(LyricsProvider::Lrclib),
    });
    assert_eq!(plain_copy_text(&payload).as_deref(), Some("First\nSecond"));
    assert!(has_copy_text(&payload));
    assert!(!has_copy_text(&LyricsPayload::Plain("   ".into())));
    assert!(!has_copy_text(&LyricsPayload::Rich(
        RichLyrics::instrumental(LyricsProvider::Lrclib)
    )));
    assert!(is_offline_error("DNS failed to resolve host"));
    assert!(!is_offline_error("HTTP 404 Not Found"));
}
