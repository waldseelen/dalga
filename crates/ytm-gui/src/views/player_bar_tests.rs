//! Geometry, shedding order, and state rendering tests for the floating V2 player bar.

use std::sync::mpsc;
use std::time::Duration;

use eframe::egui::{self, Pos2, Rect, Vec2};
use ytm_core::{AlbumRef, ArtistRef};

use super::layout::{PlayerBarTier, compute_bar_rect, compute_layout};
use super::render_panel;
use crate::app::YtmGuiApp;
use crate::contracts::AccentPalette;
use crate::i18n::ResolvedLang;
use crate::media_source::{MediaSource, PlayableItem};
use crate::theme::Palette;
use crate::tokens;

pub(super) const TURKISH_LONG: &str =
    "Çok Uzun Bir Türkçe Şarkı Adı — İstanbul Geceleri (Canlı Kayıt)";

pub(super) fn multi_artist_item() -> PlayableItem {
    PlayableItem {
        title: TURKISH_LONG.into(),
        artists: vec![
            ArtistRef {
                name: "Sezen Aksu".into(),
                browse_id: Some("UC_SEZEN".into()),
            },
            ArtistRef {
                name: "Tarkan".into(),
                browse_id: Some("UC_TARKAN".into()),
            },
        ],
        album: Some(AlbumRef {
            name: "Gülümse".into(),
            browse_id: Some("MPRE_GULUMSE".into()),
        }),
        duration_sec: Some(265),
        artwork: None,
        set_video_id: None,
        source: MediaSource::YouTube {
            video_id: "VID_TR".into(),
        },
    }
}

pub(super) fn radio_item() -> PlayableItem {
    PlayableItem {
        title: "TRT FM".into(),
        artists: vec![ArtistRef {
            name: "TRT".into(),
            browse_id: None,
        }],
        album: None,
        duration_sec: None,
        artwork: None,
        set_video_id: None,
        source: MediaSource::Radio {
            stationuuid: "st-1".into(),
            url: "https://example.com/stream.mp3".into(),
        },
    }
}

pub(super) fn local_item() -> PlayableItem {
    PlayableItem::from_local_path(std::path::Path::new("Deneme_Parca.flac"))
}

pub(super) fn setup_ctx(dark: bool, font_scale: f32) -> egui::Context {
    let ctx = egui::Context::default();
    egui_extras::install_image_loaders(&ctx);
    crate::fonts::install(&ctx);
    let pal = if dark {
        Palette::ultra_dark(AccentPalette::Emerald)
    } else {
        Palette::light(AccentPalette::Emerald)
    };
    crate::theme::apply_palette(&ctx, &pal, false, font_scale);
    ctx
}

pub(super) fn test_app() -> YtmGuiApp {
    let (cmd_tx, _) = mpsc::channel();
    let (_, evt_rx) = mpsc::channel();
    YtmGuiApp::init_with_channels(cmd_tx, evt_rx, "./backups".into(), None)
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

pub(super) fn find_text(seen: &[(String, Rect)], needle: &str) -> Rect {
    seen.iter()
        .find(|(t, _)| t.contains(needle))
        .unwrap_or_else(|| panic!("missing {needle:?} in {seen:?}"))
        .1
}

#[test]
fn floating_bar_geometry_centers_caps_width_and_offsets_bottom() {
    for avail_w in [1440.0, 1280.0, 960.0, 760.0, 560.0, 448.0, 360.0] {
        let avail = Rect::from_min_size(Pos2::new(176.0, 48.0), Vec2::new(avail_w, 600.0));
        let layout = compute_layout(avail_w - 24.0, 1.0);
        let rect = compute_bar_rect(avail, layout.bar_height);

        assert!(rect.width() <= tokens::PLAYER_MAX_WIDTH + 0.01);
        assert!((rect.center().x - avail.center().x).abs() < 0.5);
        assert!((avail.bottom() - rect.bottom() - tokens::PLAYER_BOTTOM_OFFSET).abs() < 0.5);
        assert!(rect.left() >= avail.left());
        assert!(rect.right() <= avail.right());
    }
}

#[test]
fn progressive_shedding_follows_exact_order_on_bars_own_width() {
    let full = compute_layout(760.0, 1.0);
    assert_eq!(full.tier, PlayerBarTier::Full);
    assert!(full.show_album && full.show_like && full.show_volume_rail);
    assert!(full.show_shuffle_repeat_inline);
    assert!(!full.compact_two_row);
    assert_eq!(full.bar_height, tokens::PLAYER_HEIGHT);

    // First: like and album go; volume rail stays.
    let no_like = compute_layout(660.0, 1.0);
    assert_eq!(no_like.tier, PlayerBarTier::NoLikeAlbum);
    assert!(!no_like.show_album && !no_like.show_like);
    assert!(no_like.show_volume_rail);
    assert!(no_like.show_shuffle_repeat_inline);

    // Second: volume rail goes; shuffle and repeat still stay.
    let no_vol = compute_layout(600.0, 1.0);
    assert_eq!(no_vol.tier, PlayerBarTier::NoVolRail);
    assert!(!no_vol.show_volume_rail);
    assert!(no_vol.show_shuffle_repeat_inline);

    // Third: shuffle and repeat move into `…`.
    let min_single = compute_layout(540.0, 1.0);
    assert_eq!(min_single.tier, PlayerBarTier::SingleRowMinimal);
    assert!(!min_single.show_shuffle_repeat_inline);
    assert!(!min_single.compact_two_row);

    // Narrow / 560x480 @ 125% scale: two-row compact mode with 88 pt base height.
    let compact = compute_layout(448.0, 1.0);
    assert_eq!(compact.tier, PlayerBarTier::CompactTwoRow);
    assert!(compact.compact_two_row);
    assert!(!compact.show_shuffle_repeat_inline);
    assert_eq!(compact.bar_height, tokens::PLAYER_HEIGHT_NARROW);

    // Same 760 width at 125% font scale shrinks effective width to 608 -> sheds like, album & vol rail.
    let scaled = compute_layout(760.0, 1.25);
    assert_eq!(scaled.tier, PlayerBarTier::NoVolRail);
    assert!(!scaled.show_like && !scaled.show_album && !scaled.show_volume_rail);
}

#[test]
fn all_states_render_cleanly_in_both_themes_without_idle_repaint() {
    let cases = [
        ("empty", None, false, false, false, false),
        (
            "playing",
            Some(multi_artist_item()),
            false,
            false,
            false,
            false,
        ),
        (
            "loading",
            Some(multi_artist_item()),
            true,
            false,
            false,
            false,
        ),
        (
            "buffering",
            Some(multi_artist_item()),
            false,
            true,
            false,
            false,
        ),
        (
            "error",
            Some(multi_artist_item()),
            false,
            false,
            true,
            false,
        ),
        ("radio", Some(radio_item()), false, false, false, false),
        (
            "paused",
            Some(multi_artist_item()),
            false,
            false,
            false,
            false,
        ),
        ("local", Some(local_item()), false, false, false, false),
        (
            "sleep",
            Some(multi_artist_item()),
            false,
            false,
            false,
            true,
        ),
    ];

    for dark in [true, false] {
        for (name, item, loading, buffering, err, sleep) in &cases {
            let ctx = setup_ctx(dark, 1.0);
            let mut app = test_app();
            app.theme_state.palette = if dark {
                Palette::ultra_dark(AccentPalette::Emerald)
            } else {
                Palette::light(AccentPalette::Emerald)
            };
            if let Some(it) = item {
                app.play_queue.start_with_items(vec![it.clone()], 0, 1);
                if *loading {
                    app.player.mark_loading(it);
                } else if *name == "paused" {
                    app.player.mark_loading(it);
                    app.player.play_for_test();
                    app.player.pause_for_test();
                } else if *buffering {
                    app.player.mark_loading(it);
                    app.player.play_for_test();
                    // Buffering triggers spinner inside the 40x40 monochrome circle.
                    app.player.mark_loading(it);
                } else if *err {
                    app.player.mark_loading(it);
                    app.player.fail_loading("Network unreachable".into());
                } else if matches!(it.source, MediaSource::Radio { .. }) {
                    app.player.mark_loading(it);
                    app.player.play_for_test();
                }
            }
            if *sleep {
                app.player.set_sleep_timer(Duration::from_secs(900));
                std::thread::sleep(Duration::from_millis(10));
            }
            let mut seen = Vec::new();
            let mut out = ctx.run(
                egui::RawInput {
                    time: Some(0.0),
                    ..Default::default()
                },
                |_| {},
            );
            for step in 1..=10 {
                out = ctx.run(
                    egui::RawInput {
                        screen_rect: Some(Rect::from_min_size(
                            Pos2::ZERO,
                            Vec2::new(1280.0, 720.0),
                        )),
                        time: Some(f64::from(step) * 0.2),
                        ..Default::default()
                    },
                    |ctx| {
                        let _ = render_panel(&mut app, ctx, ResolvedLang::En, None);
                    },
                );
            }
            for c in &out.shapes {
                collect_texts(&c.shape, &mut seen);
            }
            let delay = out.viewport_output[&egui::ViewportId::ROOT].repaint_delay;
            match *name {
                "empty" => {
                    assert!(
                        seen.iter().any(|(t, _)| t == "Not playing"),
                        "dark={dark} missing 'Not playing' in {seen:?}"
                    );
                    assert!(
                        delay > Duration::from_secs(3600),
                        "idle empty player must not repaint, got {delay:?}"
                    );
                }
                "paused" => {
                    assert!(
                        delay > Duration::from_secs(3600),
                        "paused player must not repaint, got {delay:?}"
                    );
                }
                "error" => {
                    assert!(seen.iter().any(|(t, _)| t == "Retry"));
                }
                "radio" => {
                    assert!(seen.iter().any(|(t, _)| t == "LIVE"));
                }
                "local" => {
                    assert!(seen.iter().any(|(t, _)| t.contains("Deneme_Parca")));
                }
                _ => {}
            }
        }
    }
}

#[test]
fn narrow_560x480_at_125_scale_keeps_core_controls_inside_screen() {
    let ctx = setup_ctx(true, 1.25);
    let mut app = test_app();
    app.play_queue
        .start_with_items(vec![multi_artist_item()], 0, 1);
    app.player.play_for_test();
    let screen = Rect::from_min_size(Pos2::ZERO, Vec2::new(560.0, 480.0));
    let mut out = ctx.run(egui::RawInput::default(), |_| {});
    for _ in 0..3 {
        out = ctx.run(
            egui::RawInput {
                screen_rect: Some(screen),
                ..Default::default()
            },
            |ctx| {
                let _ = render_panel(&mut app, ctx, ResolvedLang::En, None);
            },
        );
    }
    let mut seen = Vec::new();
    for c in &out.shapes {
        collect_texts(&c.shape, &mut seen);
    }
    assert!(!seen.is_empty(), "narrow floating player drew no text");
    for (text, rect) in &seen {
        assert!(
            screen.expand(1.0).contains_rect(*rect),
            "{text:?} at {rect:?} escaped 560x480"
        );
    }
}
