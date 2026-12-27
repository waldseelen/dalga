//! Headless egui tests for lyrics scroll following, wheel/drag pause, seek, and repaints.

use std::sync::mpsc;
use std::time::Duration;

use eframe::egui::{self, Pos2, Rect, Vec2};
use ytm_core::{ArtistRef, LyricsPayload, LyricsProvider, RichLine, RichLyrics, Track};

use super::*;
use crate::media_source::PlayableItem;
use crate::state::AsyncState;

pub(super) fn setup_ctx(font_scale: f32) -> egui::Context {
    let ctx = egui::Context::default();
    egui_extras::install_image_loaders(&ctx);
    crate::fonts::install(&ctx);
    crate::theme::apply_theme(&ctx, true, font_scale);
    ctx
}

pub(super) fn app_with_track(vid: &str) -> YtmGuiApp {
    let (cmd_tx, _) = mpsc::channel();
    let (_, evt_rx) = mpsc::channel();
    let mut app = YtmGuiApp::init_with_channels(cmd_tx, evt_rx, "./backups".into(), None);
    let track = Track {
        video_id: vid.into(),
        title: "Test Song".into(),
        artists: vec![ArtistRef {
            name: "Test Artist".into(),
            browse_id: None,
        }],
        ..Track::from(&PlayableItem::from_local_path(std::path::Path::new(
            "a.mp3",
        )))
    };
    app.play_queue.start_with(vec![track], 0, 1);
    app
}

pub(super) fn seed_lines(app: &mut YtmGuiApp, vid: &str, count: usize) {
    let lines: Vec<RichLine> = (0..count)
        .map(|i| {
            RichLine::new(
                (i as u64) * 3_000,
                (i as u64) * 3_000 + 2_500,
                format!("Line {i:02} lyric text"),
            )
        })
        .collect();
    let payload = LyricsPayload::Rich(RichLyrics {
        lines,
        is_instrumental: false,
        source_provider: Some(LyricsProvider::Lrclib),
    });
    app.lyrics_ui
        .seed_loaded(vid, LyricsProvider::Lrclib, payload.clone());
    app.lyrics_payload = AsyncState::Ready(Some(payload));
}

pub(super) fn collect_texts(shape: &egui::Shape, out: &mut Vec<(String, Rect)>) {
    match shape {
        egui::Shape::Text(t) => out.push((
            t.galley.text().to_string(),
            t.galley.rect.translate(t.pos.to_vec2()),
        )),
        egui::Shape::Vec(all) => all.iter().for_each(|s| collect_texts(s, out)),
        _ => {}
    }
}

pub(super) fn render_lyrics(
    ctx: &egui::Context,
    app: &mut YtmGuiApp,
    size: Vec2,
    raw: egui::RawInput,
) -> (Vec<(String, Rect)>, Duration) {
    let input = egui::RawInput {
        screen_rect: Some(Rect::from_min_size(Pos2::ZERO, size)),
        ..raw
    };
    let out = ctx.run(input, |ctx| {
        egui::CentralPanel::default().show(ctx, |ui| {
            show_lyrics_section(ui, app);
        });
    });
    let mut texts = Vec::new();
    for s in &out.shapes {
        collect_texts(&s.shape, &mut texts);
    }
    let delay = out.viewport_output[&egui::ViewportId::ROOT].repaint_delay;
    (texts, delay)
}

pub(super) fn click_at(pos: Pos2, time: f64) -> egui::RawInput {
    egui::RawInput {
        time: Some(time),
        events: vec![
            egui::Event::PointerMoved(pos),
            egui::Event::PointerButton {
                pos,
                button: egui::PointerButton::Primary,
                pressed: true,
                modifiers: egui::Modifiers::NONE,
            },
            egui::Event::PointerButton {
                pos,
                button: egui::PointerButton::Primary,
                pressed: false,
                modifiers: egui::Modifiers::NONE,
            },
        ],
        ..Default::default()
    }
}

#[test]
fn active_line_sits_near_one_third_and_reduced_motion_has_no_anim() {
    let ctx = setup_ctx(1.0);
    let mut app = app_with_track("vid1");
    seed_lines(&mut app, "vid1", 40);
    app.gui_config.reduced_motion = true;
    app.player.seek_absolute(60.0); // Line 20
    let size = Vec2::new(480.0, 500.0);

    let mut texts = Vec::new();
    for step in 0..4 {
        texts = render_lyrics(
            &ctx,
            &mut app,
            size,
            egui::RawInput {
                time: Some(step as f64 * 0.05),
                ..Default::default()
            },
        )
        .0;
    }
    assert!(!app.lyrics_ui.scroll.anim_active);
    let line_rect = texts
        .iter()
        .find(|(t, _)| t.contains("Line 20"))
        .expect("active line visible")
        .1;
    let ratio = line_rect.center().y / size.y;
    assert!(
        (0.20..=0.52).contains(&ratio),
        "active line should sit near 1/3 height, ratio={ratio:.2} rect={line_rect:?}"
    );
}

#[test]
fn wheel_and_drag_pause_follow_and_resume_restores_it() {
    let ctx = setup_ctx(1.0);
    let mut app = app_with_track("vid2");
    seed_lines(&mut app, "vid2", 40);
    app.gui_config.reduced_motion = true;
    app.player.seek_absolute(30.0);
    let size = Vec2::new(480.0, 500.0);
    let _ = render_lyrics(&ctx, &mut app, size, egui::RawInput::default());

    let wheel = egui::RawInput {
        time: Some(0.1),
        events: vec![
            egui::Event::PointerMoved(Pos2::new(240.0, 250.0)),
            egui::Event::MouseWheel {
                unit: egui::MouseWheelUnit::Point,
                delta: Vec2::new(0.0, -80.0),
                modifiers: egui::Modifiers::NONE,
            },
        ],
        ..Default::default()
    };
    let (_, delay) = render_lyrics(&ctx, &mut app, size, wheel);
    assert!(app.lyrics_ui.scroll_paused, "wheel pauses follow");
    assert_eq!(delay, Duration::ZERO, "repaints once to show Resume");

    let (texts, _) = render_lyrics(
        &ctx,
        &mut app,
        size,
        egui::RawInput {
            time: Some(0.2),
            ..Default::default()
        },
    );
    assert!(texts.iter().any(|(t, _)| t == "Resume"));
    let resume_pos = texts
        .iter()
        .find(|(t, _)| t == "Resume")
        .expect("resume button")
        .1
        .center();
    let _ = render_lyrics(&ctx, &mut app, size, click_at(resume_pos, 0.3));
    assert!(!app.lyrics_ui.scroll_paused, "resume clears pause");

    let _ = render_lyrics(
        &ctx,
        &mut app,
        size,
        egui::RawInput {
            time: Some(0.4),
            events: vec![
                egui::Event::PointerMoved(Pos2::new(240.0, 300.0)),
                egui::Event::PointerButton {
                    pos: Pos2::new(240.0, 300.0),
                    button: egui::PointerButton::Primary,
                    pressed: true,
                    modifiers: egui::Modifiers::NONE,
                },
            ],
            ..Default::default()
        },
    );
    let _ = render_lyrics(
        &ctx,
        &mut app,
        size,
        egui::RawInput {
            time: Some(0.5),
            events: vec![egui::Event::PointerMoved(Pos2::new(240.0, 180.0))],
            ..Default::default()
        },
    );
    assert!(app.lyrics_ui.scroll_paused, "drag pauses follow");
}

#[test]
fn clicking_a_line_seeks_with_offset_undone_and_resumes() {
    let ctx = setup_ctx(1.0);
    let mut app = app_with_track("vid3");
    seed_lines(&mut app, "vid3", 20);
    app.lyrics_ui.offset_ms = 500;
    app.lyrics_ui.scroll_paused = true;
    app.player.seek_absolute(0.0);
    let size = Vec2::new(480.0, 500.0);

    let (texts, _) = render_lyrics(&ctx, &mut app, size, egui::RawInput::default());
    let target = texts
        .iter()
        .find(|(t, _)| t.contains("Line 02"))
        .expect("line 02 visible")
        .1
        .center();
    let _ = render_lyrics(&ctx, &mut app, size, click_at(target, 0.1));
    let pos = app.player.snapshot().position_sec;
    assert!((pos - 6.5).abs() < 0.05, "expected ~6.5s, got {pos}");
    assert!(!app.lyrics_ui.scroll_paused, "clicking resumes follow");
}

#[test]
fn paused_lyrics_schedule_no_repaint() {
    let ctx = setup_ctx(1.0);
    let mut app = app_with_track("vid4");
    seed_lines(&mut app, "vid4", 30);
    app.gui_config.reduced_motion = true;
    app.player.pause_for_test();
    app.player.seek_absolute(15.0);
    let size = Vec2::new(480.0, 500.0);

    let mut delay = Duration::ZERO;
    for step in 0..4 {
        delay = render_lyrics(
            &ctx,
            &mut app,
            size,
            egui::RawInput {
                time: Some(step as f64 * 0.2),
                ..Default::default()
            },
        )
        .1;
    }
    assert!(
        delay > Duration::from_secs(3600),
        "paused lyrics must sleep, got delay={delay:?}"
    );
}

#[test]
fn lyric_lines_are_centred_in_the_panel() {
    let ctx = setup_ctx(1.0);
    let mut app = app_with_track("vid1");
    seed_lines(&mut app, "vid1", 40);
    for width in [280.0, 480.0, 1100.0] {
        let size = Vec2::new(width, 600.0);
        let (texts, _) = render_lyrics(&ctx, &mut app, size, egui::RawInput::default());
        let lines: Vec<_> = texts.iter().filter(|(t, _)| t.contains("lyric")).collect();
        assert!(!lines.is_empty());
        for (text, rect) in lines {
            assert!(
                (rect.center().x - width / 2.0).abs() < 2.0,
                "{text}: {rect:?}"
            );
        }
    }
}
