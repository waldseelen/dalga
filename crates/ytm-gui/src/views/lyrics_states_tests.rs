//! Headless egui tests for lyrics designed states, `…` menu, interlude, and TR 125 % layout.

use std::sync::mpsc;
use std::time::Duration;

use eframe::egui::{self, Pos2, Rect, Vec2};
use ytm_core::{LineKind, LyricsPayload, LyricsProvider, RichLine, RichLyrics};

use super::view_tests::{
    app_with_track, click_at, collect_texts, render_lyrics, seed_lines, setup_ctx,
};
use super::*;
use crate::gui_config::LyricsTextSize;
use crate::i18n::{Key, ResolvedLang, tr};
use crate::media_source::{MediaSource, PlayableItem};
use crate::state::AsyncState;

#[test]
fn all_designed_states_render_cleanly() {
    let ctx = setup_ctx(1.0);
    let size = Vec2::new(480.0, 480.0);

    let mut app = app_with_track("vid_load");
    app.lyrics_ui.seed_loaded(
        "vid_load",
        LyricsProvider::Lrclib,
        LyricsPayload::Plain(String::new()),
    );
    app.lyrics_payload = AsyncState::Loading(tr(ResolvedLang::En, Key::LyricsLoading).into());
    let (texts, _) = render_lyrics(&ctx, &mut app, size, egui::RawInput::default());
    assert!(texts.iter().any(|(t, _)| t.contains("Loading")));

    app.lyrics_payload = AsyncState::Ready(None);
    let (texts, _) = render_lyrics(&ctx, &mut app, size, egui::RawInput::default());
    let joined = texts
        .iter()
        .map(|(t, _)| t.as_str())
        .collect::<Vec<_>>()
        .join(" ");
    assert!(joined.contains("No lyrics found"));
    assert!(joined.contains("Tried"));
    assert!(joined.contains("vid_load.lrc"));
    assert!(joined.contains(tr(ResolvedLang::En, Key::LyricsReload)));

    app.lyrics_payload = AsyncState::Ready(Some(LyricsPayload::Rich(RichLyrics::instrumental(
        LyricsProvider::Lrclib,
    ))));
    let (texts, _) = render_lyrics(&ctx, &mut app, size, egui::RawInput::default());
    assert!(
        texts
            .iter()
            .any(|(t, _)| t == tr(ResolvedLang::En, Key::LyricsInstrumental))
    );

    app.offline_mode = true;
    app.lyrics_payload = AsyncState::Ready(None);
    let (texts, _) = render_lyrics(&ctx, &mut app, size, egui::RawInput::default());
    assert!(texts.iter().any(|(t, _)| t == "Offline"));

    let (tx, _) = mpsc::channel();
    let (_, rx) = mpsc::channel();
    let mut radio_app = YtmGuiApp::init_with_channels(tx, rx, "./backups".into(), None);
    let radio = PlayableItem {
        title: "FM".into(),
        artists: Vec::new(),
        album: None,
        duration_sec: None,
        artwork: None,
        set_video_id: None,
        source: MediaSource::Radio {
            stationuuid: "st-1".into(),
            url: "https://example.com/s.mp3".into(),
        },
    };
    radio_app.play_queue.start_with_items(vec![radio], 0, 1);
    let (texts, _) = render_lyrics(&ctx, &mut radio_app, size, egui::RawInput::default());
    assert!(
        texts
            .iter()
            .any(|(t, _)| t.contains("No lyrics for live radio"))
    );
}

#[test]
fn options_menu_holds_all_old_controls_and_no_translation() {
    let ctx = setup_ctx(1.0);
    let mut app = app_with_track("vid_menu");
    seed_lines(&mut app, "vid_menu", 10);
    app.lyrics_ui.offer(
        LyricsProvider::YouTubeMusic,
        LyricsPayload::Plain("alt".into()),
    );
    let size = Vec2::new(480.0, 500.0);

    let _ = render_lyrics(&ctx, &mut app, size, egui::RawInput::default());
    let menu_btn = Pos2::new(size.x - 24.0, 22.0);
    let _ = render_lyrics(&ctx, &mut app, size, click_at(menu_btn, 0.1));
    let (texts, _) = render_lyrics(
        &ctx,
        &mut app,
        size,
        egui::RawInput {
            time: Some(0.2),
            ..Default::default()
        },
    );
    let joined = texts
        .iter()
        .map(|(t, _)| t.as_str())
        .collect::<Vec<_>>()
        .join(" ");
    for expected in [
        "Source",
        "Timing",
        "Text size",
        "Copy lyrics",
        tr(ResolvedLang::En, Key::LyricsReload),
    ] {
        assert!(
            joined.contains(expected),
            "menu missing {expected:?}: {joined}"
        );
    }
    assert!(
        !joined.to_lowercase().contains("translate"),
        "no translation control allowed"
    );
    assert!(
        !joined.to_lowercase().contains("romaniz"),
        "no romanization control allowed"
    );

    app.gui_config.lyrics_text_size = LyricsTextSize::Large;
    assert_eq!(app.gui_config.lyrics_text_size, LyricsTextSize::Large);
}

#[test]
fn interlude_row_shows_countdown_and_turkish_125_in_560x480_has_no_overlap() {
    let ctx = setup_ctx(1.25);
    let mut app = app_with_track("vid_tr");
    app.gui_config.ui_lang = crate::contracts::UiLang::Tr;
    let payload = LyricsPayload::Rich(RichLyrics {
        lines: vec![
            RichLine {
                start_ms: 0,
                end_ms: 10_000,
                text: String::new(),
                words: Vec::new(),
                kind: LineKind::Interlude,
            },
            RichLine::new(10_000, 14_000, "Deneme şarkı sözü satırı burada"),
        ],
        is_instrumental: false,
        source_provider: Some(LyricsProvider::Lrclib),
    });
    app.lyrics_ui
        .seed_loaded("vid_tr", LyricsProvider::Lrclib, payload.clone());
    app.lyrics_payload = AsyncState::Ready(Some(payload));
    app.player.seek_absolute(4.3);
    let size = Vec2::new(560.0, 480.0);

    let out = ctx.run(
        egui::RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, size)),
            ..Default::default()
        },
        |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| {
                let _ = crate::views::queue_lyrics::show(ui, &mut app);
            });
        },
    );
    let mut texts = Vec::new();
    for s in &out.shapes {
        collect_texts(&s.shape, &mut texts);
    }
    texts.retain(|(t, _)| !t.trim().is_empty());
    for (t, r) in &texts {
        assert!(r.right() <= size.x + 2.0, "TR 125% overflow: {t:?} {r:?}");
    }
    for (i, (a, ra)) in texts.iter().enumerate() {
        for (b, rb) in &texts[i + 1..] {
            let hit = ra.intersect(*rb);
            assert!(
                hit.width() <= 2.0 || hit.height() <= 3.0,
                "TR 125% overlap: {a:?} {ra:?} vs {b:?} {rb:?}"
            );
        }
    }

    let (ltexts, _) = render_lyrics(&ctx, &mut app, size, egui::RawInput::default());
    assert!(ltexts.iter().any(|(t, _)| t.contains("6 sn")), "{ltexts:?}");
    for (i, (a, ra)) in ltexts.iter().enumerate() {
        for (b, rb) in &ltexts[i + 1..] {
            let hit = ra.intersect(*rb);
            assert!(
                hit.width() <= 2.0 || hit.height() <= 3.0,
                "Lyrics TR 125% overlap: {a:?} {ra:?} vs {b:?} {rb:?}"
            );
        }
    }
}

#[test]
fn radio_transition_clears_stale_lyrics_state_and_header() {
    let ctx = setup_ctx(1.0);
    let mut app = app_with_track("vid_prev");
    seed_lines(&mut app, "vid_prev", 8);
    app.lyrics_ui.offset_ms = 200;
    app.lyrics_ui.scroll_paused = true;

    let radio = PlayableItem {
        title: "Live Radio".into(),
        artists: Vec::new(),
        album: None,
        duration_sec: None,
        artwork: None,
        set_video_id: None,
        source: MediaSource::Radio {
            stationuuid: "st-2".into(),
            url: "https://example.com/live.mp3".into(),
        },
    };
    app.play_queue.start_with_items(vec![radio], 0, 1);
    let (texts, _) = render_lyrics(
        &ctx,
        &mut app,
        Vec2::new(480.0, 480.0),
        egui::RawInput::default(),
    );
    assert!(app.lyrics_ui.video_id.is_none());
    assert!(matches!(app.lyrics_payload, AsyncState::Idle));
    assert!(!texts.iter().any(|(t, _)| t == "Resume"));
    assert!(!texts.iter().any(|(t, _)| t.contains("LRCLIB")));
    assert!(
        texts
            .iter()
            .any(|(t, _)| t.contains("No lyrics for live radio"))
    );
}

#[test]
fn seek_before_first_line_returns_to_intro_and_paused_snaps_without_anim_repaint() {
    let ctx = setup_ctx(1.0);
    let mut app = app_with_track("vid_intro");
    let lines: Vec<RichLine> = (0..30)
        .map(|i| {
            RichLine::new(
                10_000 + (i as u64) * 3_000,
                12_500 + (i as u64) * 3_000,
                format!("Line {i:02}"),
            )
        })
        .collect();
    let payload = LyricsPayload::Rich(RichLyrics {
        lines,
        is_instrumental: false,
        source_provider: Some(LyricsProvider::Lrclib),
    });
    app.lyrics_ui
        .seed_loaded("vid_intro", LyricsProvider::Lrclib, payload.clone());
    app.lyrics_payload = AsyncState::Ready(Some(payload));
    app.player.pause_for_test();
    app.player.seek_absolute(60.0);
    let size = Vec2::new(480.0, 480.0);

    for step in 0..4 {
        let (_, delay) = render_lyrics(
            &ctx,
            &mut app,
            size,
            egui::RawInput {
                time: Some(step as f64 * 0.05),
                ..Default::default()
            },
        );
        assert!(
            !app.lyrics_ui.scroll.anim_active,
            "paused must snap, never animate"
        );
        if step == 3 {
            assert!(
                delay > Duration::from_secs(3600),
                "paused must not schedule repaint after settle, delay={delay:?}"
            );
        }
    }
    assert!(app.lyrics_ui.scroll.offset_y.unwrap_or(0.0) > 50.0);

    // Seek before line 0 (10 s) while paused.
    app.player.seek_absolute(0.0);
    for step in 3..6 {
        let _ = render_lyrics(
            &ctx,
            &mut app,
            size,
            egui::RawInput {
                time: Some(step as f64 * 0.05),
                ..Default::default()
            },
        );
    }
    assert_eq!(app.lyrics_ui.last_active, None);
    assert!(
        app.lyrics_ui.scroll.offset_y.unwrap_or(99.0) <= 1.0,
        "seeking before first line must return to intro, offset={:?}",
        app.lyrics_ui.scroll.offset_y
    );
}
