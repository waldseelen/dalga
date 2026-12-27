//! Draws the Mini Player panel without a screen: nothing may end outside its window.

use std::sync::mpsc;

use eframe::egui;
use ytm_core::{LyricsPayload, SearchPage, TimedLyricLine, Track};

use super::*;
use crate::contracts::{MiniPlayerGeometry, MiniPlayerMode};
use crate::media_source::PlayableItem;
use crate::state::AsyncState;

const LONG: &str = "An Extremely Long Track Title That Cannot Possibly Fit In The Mini Player";

fn track(title: &str) -> Track {
    Track {
        video_id: "vid".into(),
        title: title.into(),
        ..Track::from(&PlayableItem::from_local_path(std::path::Path::new(
            "song.mp3",
        )))
    }
}

fn app_with(mode: MiniPlayerMode, title: &str) -> YtmGuiApp {
    let (cmd_tx, _) = mpsc::channel();
    let (_, evt_rx) = mpsc::channel();
    let mut app = YtmGuiApp::init_with_channels(cmd_tx, evt_rx, "./backups".to_string(), None);
    let item = PlayableItem::from(&track(title));
    app.play_queue.start_with_items(vec![item], 0, 1);
    app.mini_player.open = true;
    app.mini_player.mode = mode;
    // An old saved window that is far too small.
    app.gui_config.mini_player_layouts.insert(
        "default".into(),
        MiniPlayerGeometry {
            x: 0.0,
            y: 0.0,
            width: MINI_MIN_WIDTH,
            height: MINI_MIN_HEIGHT,
            mode,
        },
    );
    if mode == MiniPlayerMode::Expanded {
        app.search_controller.live_page = Some(SearchPage {
            tracks: vec![track(LONG), track("Second"), track("Third")],
            cards: Vec::new(),
            continuation: None,
        });
    }
    app
}

/// Lyrics arrive after the track's first frame.
fn load_lyrics(app: &mut YtmGuiApp) {
    let line = |at: u64, text: &str| TimedLyricLine {
        start_ms: at,
        end_ms: at + 1000,
        text: text.into(),
    };
    app.lyrics_payload = AsyncState::Ready(Some(LyricsPayload::Synced(vec![
        line(0, "Here they come"),
        line(1000, "and there they go"),
    ])));
}

/// Visible texts and their rectangles.
fn texts(shape: &egui::Shape, out: &mut Vec<(String, egui::Rect)>) {
    match shape {
        egui::Shape::Text(t) => out.push((
            t.galley.text().to_string(),
            t.galley.rect.translate(t.pos.to_vec2()),
        )),
        egui::Shape::Vec(all) => all.iter().for_each(|s| texts(s, out)),
        _ => {}
    }
}

#[test]
fn everything_fits_whatever_was_saved() {
    for mode in [MiniPlayerMode::Compact, MiniPlayerMode::Expanded] {
        for lyrics in [false, true] {
            for font_scale in [1.0, 1.25] {
                let case = format!("{mode:?} lyrics={lyrics} font={font_scale}");
                let mut app = app_with(mode, LONG);
                let ctx = egui::Context::default();
                egui_extras::install_image_loaders(&ctx);
                crate::fonts::install(&ctx);
                crate::theme::apply_theme(&ctx, true, font_scale);
                let mut size = egui::Vec2::ZERO;
                let mut shapes = Vec::new();
                for frame in 0..5 {
                    if lyrics && frame == 1 {
                        load_lyrics(&mut app);
                    }
                    let saved = app.gui_config.mini_player_layouts.get("default").copied();
                    size = app.mini_player.desired_size(saved.as_ref());
                    let input = egui::RawInput {
                        screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, size)),
                        ..Default::default()
                    };
                    shapes = ctx.run(input, |ctx| mini_panel(ctx, ctx, &mut app)).shapes;
                }
                let mut seen = Vec::new();
                shapes.iter().for_each(|s| texts(&s.shape, &mut seen));
                let inside = egui::Rect::from_min_size(egui::Pos2::ZERO, size);
                for (text, rect) in &seen {
                    assert!(
                        inside.expand(0.5).contains_rect(*rect),
                        "{case}: {text:?} at {rect:?} outside {size:?}"
                    );
                }
                let needed = app.mini_player.content_height;
                assert!(
                    needed.is_some_and(|h| (h - size.y).abs() <= 1.0),
                    "{case}: window {size:?}, content {needed:?}"
                );
                assert!(seen.iter().any(|(t, _)| t == "00:00"), "{case}: no clock");
                if lyrics {
                    assert!(seen.iter().any(|(t, _)| t == "Here they come"), "{case}");
                }
            }
        }
    }
}

#[test]
fn compact_mini_player_stays_near_360x112_with_default_font() {
    let mut app = app_with(MiniPlayerMode::Compact, "Short Title");
    let ctx = egui::Context::default();
    egui_extras::install_image_loaders(&ctx);
    crate::fonts::install(&ctx);
    crate::theme::apply_theme(&ctx, false, 1.0);
    let mut size = egui::vec2(360.0, crate::mini_player::MINI_COMPACT_HEIGHT);
    for _ in 0..4 {
        let input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, size)),
            ..Default::default()
        };
        let _ = ctx.run(input, |ctx| mini_panel(ctx, ctx, &mut app));
        size = app.mini_player.desired_size(None);
    }
    assert!(
        (size.x - 360.0).abs() < 0.5,
        "default width should be 360, got {}",
        size.x
    );
    assert!(
        size.y >= 100.0 && size.y <= 128.0,
        "compact height should stay near 112, got {}",
        size.y
    );
}

#[test]
fn mini_player_radio_shows_live_badge_without_seek_duration() {
    let (cmd_tx, _) = mpsc::channel();
    let (_, evt_rx) = mpsc::channel();
    let mut app = YtmGuiApp::init_with_channels(cmd_tx, evt_rx, "./backups".to_string(), None);
    let radio = PlayableItem {
        title: "TRT FM".into(),
        artists: vec![ytm_core::ArtistRef {
            name: "TRT".into(),
            browse_id: None,
        }],
        album: None,
        duration_sec: None,
        artwork: None,
        set_video_id: None,
        source: crate::media_source::MediaSource::Radio {
            stationuuid: "st-1".into(),
            url: "https://example.com/live.mp3".into(),
        },
    };
    app.play_queue.start_with_items(vec![radio.clone()], 0, 1);
    app.player.mark_loading(&radio);
    app.player.play_for_test();
    app.mini_player.open = true;

    let ctx = egui::Context::default();
    egui_extras::install_image_loaders(&ctx);
    crate::fonts::install(&ctx);
    crate::theme::apply_theme(&ctx, true, 1.0);
    let mut shapes = Vec::new();
    for _ in 0..3 {
        let size = app.mini_player.desired_size(None);
        let input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, size)),
            ..Default::default()
        };
        shapes = ctx.run(input, |ctx| mini_panel(ctx, ctx, &mut app)).shapes;
    }
    let mut seen = Vec::new();
    shapes.iter().for_each(|s| texts(&s.shape, &mut seen));
    assert!(seen.iter().any(|(t, _)| t == "LIVE"), "{seen:?}");
}

#[test]
fn mini_player_lyrics_strip_respects_off_switch_and_keeps_height_stable() {
    let mut app = app_with(MiniPlayerMode::Compact, "Short Title");
    load_lyrics(&mut app);
    app.gui_config.mini_player_lyrics_strip = false;
    let ctx = egui::Context::default();
    egui_extras::install_image_loaders(&ctx);
    crate::fonts::install(&ctx);
    crate::theme::apply_theme(&ctx, true, 1.0);
    let mut shapes = Vec::new();
    for _ in 0..3 {
        let size = app.mini_player.desired_size(None);
        let input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, size)),
            ..Default::default()
        };
        shapes = ctx.run(input, |ctx| mini_panel(ctx, ctx, &mut app)).shapes;
    }
    let mut seen = Vec::new();
    shapes.iter().for_each(|s| texts(&s.shape, &mut seen));
    assert!(!seen.iter().any(|(t, _)| t == "Here they come"), "{seen:?}");

    app.gui_config.mini_player_lyrics_strip = true;
    let mut h1 = 0.0;
    for _ in 0..3 {
        let size = app.mini_player.desired_size(None);
        let input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, size)),
            ..Default::default()
        };
        let _ = ctx.run(input, |ctx| mini_panel(ctx, ctx, &mut app));
        h1 = app.mini_player.content_height.unwrap_or(0.0);
    }
    app.player.seek_absolute(1.5);
    let mut h2 = 0.0;
    for _ in 0..3 {
        let size = app.mini_player.desired_size(None);
        let input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, size)),
            ..Default::default()
        };
        let _ = ctx.run(input, |ctx| mini_panel(ctx, ctx, &mut app));
        h2 = app.mini_player.content_height.unwrap_or(0.0);
    }
    assert!(
        (h1 - h2).abs() < 0.5,
        "lyrics line change must not resize mini player: {h1} vs {h2}"
    );
}
