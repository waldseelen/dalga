use std::time::Instant;

use eframe::egui;

use super::*;
use crate::contracts::{AccentPalette, ThemeMode};

const LONG_TR: &str = "Çok Uzun Bir Şarkı Adı — ğĞüÜşŞıİöÖçÇ İle Birlikte";

fn setup_ctx(font_scale: f32) -> egui::Context {
    let ctx = egui::Context::default();
    egui_extras::install_image_loaders(&ctx);
    crate::fonts::install(&ctx);
    crate::theme::apply_theme(&ctx, false, font_scale);
    ctx
}

fn collect_texts(shape: &egui::Shape, out: &mut Vec<(String, Rect)>) {
    match shape {
        egui::Shape::Text(t) => out.push((
            t.galley.text().to_string(),
            t.galley.rect.translate(t.pos.to_vec2()),
        )),
        egui::Shape::Vec(all) => all.iter().for_each(|s| collect_texts(s, out)),
        _ => {}
    }
}

fn click_at(pos: Pos2, modifiers: egui::Modifiers) -> egui::RawInput {
    egui::RawInput {
        modifiers,
        events: vec![
            egui::Event::PointerMoved(pos),
            egui::Event::PointerButton {
                pos,
                button: egui::PointerButton::Primary,
                pressed: true,
                modifiers,
            },
            egui::Event::PointerButton {
                pos,
                button: egui::PointerButton::Primary,
                pressed: false,
                modifiers,
            },
        ],
        ..Default::default()
    }
}

fn sample_input<'a>(
    id: &'static str,
    number: Option<usize>,
    fields: TrackRowFields,
) -> TrackRowInput<'a> {
    TrackRowInput {
        id: egui::Id::new(id),
        number,
        artwork: None,
        title: "Epitaph",
        artists: &["King Crimson", "Greg Lake"],
        album: Some("In the Court of the Crimson King"),
        duration: Some("8:47"),
        media_type: Some("Audio"),
        track_id: Some("vid_001"),
        play_state: RowPlayState::Idle,
        unavailable: false,
        selected: false,
        fields,
    }
}

fn run_row(
    ctx: &egui::Context,
    width: f32,
    input: egui::RawInput,
    row_in: &TrackRowInput<'_>,
) -> (TrackRowOutput, Vec<egui::epaint::ClippedShape>) {
    let pal = Palette::resolve(ThemeMode::Dark, true, AccentPalette::Emerald, None);
    let mut raw = input;
    raw.screen_rect = Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(width, 200.0)));
    let mut result = None;
    let out = ctx.run(raw, |ctx| {
        egui::CentralPanel::default().show(ctx, |ui| {
            result = Some(track_row(ui, &pal, ResolvedLang::En, row_in));
        });
    });
    (result.expect("row output"), out.shapes)
}

#[test]
fn geometry_does_not_shift_on_hover_or_focus() {
    let fields = TrackRowFields::default();
    let row = Rect::from_min_size(Pos2::ZERO, Vec2::new(800.0, fields.row_height()));
    let geom_num = compute_row_geometry(row, fields, true);
    assert!(geom_num.number.is_some());
    assert!(geom_num.cover.is_some());
    assert!(geom_num.album.is_some());
    assert!(!geom_num.narrow);

    let ctx = setup_ctx(1.0);
    let row_in = sample_input("geo_hover", Some(1), fields);
    let (idle, _) = run_row(&ctx, 800.0, egui::RawInput::default(), &row_in);
    let hover = egui::RawInput {
        events: vec![egui::Event::PointerMoved(idle.response.rect.center())],
        ..Default::default()
    };
    let (hovered, _) = run_row(&ctx, 800.0, hover, &row_in);
    assert_eq!(idle.response.rect, hovered.response.rect);

    // No hidden play/menu buttons registered while idle.
    assert!(ctx.read_response(row_in.id.with("play")).is_some());
    let (idle2, _) = run_row(&ctx, 800.0, egui::RawInput::default(), &row_in);
    assert!(idle2.action == TrackRowAction::None);
    let ctx_idle = setup_ctx(1.0);
    let fresh_in = sample_input("fresh_idle", Some(1), fields);
    let _ = run_row(&ctx_idle, 800.0, egui::RawInput::default(), &fresh_in);
    assert!(ctx_idle.read_response(fresh_in.id.with("play")).is_none());
    assert!(ctx_idle.read_response(fresh_in.id.with("menu")).is_none());
}

#[test]
fn artist_and_album_links_win_over_row_click() {
    let ctx = setup_ctx(1.0);
    let fields = TrackRowFields::default();
    let row_in = sample_input("links_win", Some(3), fields);
    let _ = run_row(&ctx, 820.0, egui::RawInput::default(), &row_in);

    let artist_pos = ctx
        .read_response(row_in.id.with(("artist", 0)))
        .expect("artist 0 rect")
        .rect
        .center();
    let (res_artist, _) = run_row(
        &ctx,
        820.0,
        click_at(artist_pos, egui::Modifiers::SHIFT),
        &row_in,
    );
    assert_eq!(res_artist.action, TrackRowAction::ArtistClicked(0));

    let album_pos = ctx
        .read_response(row_in.id.with("album"))
        .expect("album rect")
        .rect
        .center();
    let (res_album, _) = run_row(
        &ctx,
        820.0,
        click_at(album_pos, egui::Modifiers::NONE),
        &row_in,
    );
    assert_eq!(res_album.action, TrackRowAction::AlbumClicked);

    // Background click outside inner controls emits RowClicked with modifiers.
    let bg_pos = Pos2::new(
        res_album.response.rect.left() + 300.0,
        res_album.response.rect.top() + 8.0,
    );
    let (res_row, _) = run_row(
        &ctx,
        820.0,
        click_at(bg_pos, egui::Modifiers::CTRL),
        &row_in,
    );
    assert!(matches!(
        res_row.action,
        TrackRowAction::RowClicked { modifiers } if modifiers.ctrl
    ));
}

#[test]
fn hover_turns_number_or_cover_into_play_button_and_triggers_play_pause() {
    for number in [Some(1), None] {
        let ctx = setup_ctx(1.0);
        let fields = TrackRowFields::default();
        let row_in = sample_input(
            if number.is_some() {
                "num_play"
            } else {
                "cov_play"
            },
            number,
            fields,
        );
        let (idle, _) = run_row(&ctx, 800.0, egui::RawInput::default(), &row_in);
        let hover = egui::RawInput {
            events: vec![egui::Event::PointerMoved(idle.response.rect.center())],
            ..Default::default()
        };
        let _ = run_row(&ctx, 800.0, hover, &row_in);
        let play_resp = ctx
            .read_response(row_in.id.with("play"))
            .expect("play button visible on hover");
        let (clicked, _) = run_row(
            &ctx,
            800.0,
            click_at(play_resp.rect.center(), egui::Modifiers::NONE),
            &row_in,
        );
        assert_eq!(clicked.action, TrackRowAction::PlayPause);
    }
}

#[test]
fn keyboard_focus_reveals_controls_and_enter_activates_row() {
    let ctx = setup_ctx(1.0);
    let fields = TrackRowFields::default();
    let mut row_in = sample_input("kb_row", Some(2), fields);
    let _ = run_row(&ctx, 800.0, egui::RawInput::default(), &row_in);
    ctx.memory_mut(|m| m.request_focus(row_in.id));

    let _ = run_row(&ctx, 800.0, egui::RawInput::default(), &row_in);
    assert!(ctx.read_response(row_in.id.with("play")).is_some());
    assert!(ctx.read_response(row_in.id.with("menu")).is_some());

    let enter = egui::RawInput {
        events: vec![egui::Event::Key {
            key: egui::Key::Enter,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: egui::Modifiers::NONE,
        }],
        ..Default::default()
    };
    let (res_idle, _) = run_row(&ctx, 800.0, enter.clone(), &row_in);
    assert_eq!(res_idle.action, TrackRowAction::RowDoubleClicked);

    row_in.play_state = RowPlayState::Playing;
    let (res_playing, _) = run_row(&ctx, 800.0, enter, &row_in);
    assert_eq!(res_playing.action, TrackRowAction::PlayPause);
}

#[test]
fn narrow_layout_moves_album_beside_artist() {
    let fields = TrackRowFields::default();
    let narrow_rect = Rect::from_min_size(Pos2::ZERO, Vec2::new(560.0, fields.row_height()));
    let geom = compute_row_geometry(narrow_rect, fields, true);
    assert!(geom.narrow);
    assert!(geom.album.is_none());

    let ctx = setup_ctx(1.0);
    let row_in = sample_input("narrow_row", Some(1), fields);
    let _ = run_row(&ctx, 560.0, egui::RawInput::default(), &row_in);
    assert!(ctx.read_response(row_in.id.with("album")).is_none());
    assert!(ctx.read_response(row_in.id.with("album_inline")).is_some());
}

#[test]
fn long_turkish_text_stays_within_row_bounds_at_125_percent_scale() {
    for compact in [false, true] {
        for width in [560.0, 880.0] {
            let ctx = setup_ctx(1.25);
            let fields = TrackRowFields {
                compact,
                ..Default::default()
            };
            let row_in = TrackRowInput {
                title: LONG_TR,
                artists: &[LONG_TR, "Emre Aydın"],
                album: Some(LONG_TR),
                ..sample_input("tr_long", Some(7), fields)
            };
            let (out, shapes) = run_row(&ctx, width, egui::RawInput::default(), &row_in);
            let mut texts = Vec::new();
            shapes
                .iter()
                .for_each(|s| collect_texts(&s.shape, &mut texts));
            let bounds = out.response.rect.expand(1.5);
            for (text, rect) in texts {
                assert!(
                    bounds.contains_rect(rect),
                    "compact={compact} w={width}: {text:?} at {rect:?} outside {bounds:?}"
                );
            }
        }
    }
}

#[test]
fn duplicate_tracks_keep_stable_distinct_ids() {
    let ctx = setup_ctx(1.0);
    let pal = Palette::resolve(ThemeMode::Dark, true, AccentPalette::Emerald, None);
    let fields = TrackRowFields::default();
    let row_a = sample_input("dup_0", Some(1), fields);
    let row_b = sample_input("dup_1", Some(2), fields);
    let input = egui::RawInput {
        screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(800.0, 300.0))),
        ..Default::default()
    };
    let _ = ctx.run(input, |ctx| {
        egui::CentralPanel::default().show(ctx, |ui| {
            track_row_header(ui, &pal, ResolvedLang::Tr, fields, true);
            track_row(ui, &pal, ResolvedLang::Tr, &row_a);
            track_row(ui, &pal, ResolvedLang::Tr, &row_b);
        });
    });
    let ra = ctx.read_response(row_a.id).expect("row a").rect;
    let rb = ctx.read_response(row_b.id).expect("row b").rect;
    assert!(rb.top() >= ra.bottom() - 0.5);
    assert_eq!(ra.left(), rb.left());
    assert_eq!(ra.width(), rb.width());
}

#[test]
fn virtualized_700_track_rows_stay_fast() {
    let ctx = setup_ctx(1.0);
    let pal = Palette::resolve(ThemeMode::Dark, true, AccentPalette::Emerald, None);
    let fields = TrackRowFields::default();
    let rows_count = 700usize;
    let input = || egui::RawInput {
        screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(1000.0, 720.0))),
        ..Default::default()
    };
    let artists = ["King Crimson"];
    let render = || {
        let _ = ctx.run(input(), |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| {
                egui::ScrollArea::vertical()
                    .auto_shrink([false, false])
                    .show_rows(ui, fields.row_height(), rows_count, |ui, range| {
                        for idx in range {
                            let row_in = TrackRowInput {
                                id: egui::Id::new(("bench_row", idx)),
                                number: Some(idx + 1),
                                artwork: None,
                                title: "Epitaph",
                                artists: &artists,
                                album: Some("In the Court of the Crimson King"),
                                duration: Some("8:47"),
                                media_type: None,
                                track_id: None,
                                play_state: if idx == 2 {
                                    RowPlayState::Playing
                                } else {
                                    RowPlayState::Idle
                                },
                                unavailable: false,
                                selected: idx == 0,
                                fields,
                            };
                            let _ = track_row(ui, &pal, ResolvedLang::En, &row_in);
                        }
                    });
            });
        });
    };
    for _ in 0..5 {
        render();
    }
    let iters = 30;
    let start = Instant::now();
    for _ in 0..iters {
        render();
    }
    let ms_per_frame = start.elapsed().as_secs_f64() * 1000.0 / f64::from(iters);
    eprintln!("700 virtualized V4 track rows (debug): {ms_per_frame:.3} ms/frame");
    // Debug builds are slower than release; verify virtualization doesn't blow up catastrophically.
    assert!(
        ms_per_frame < 25.0,
        "debug 700-row frame took {ms_per_frame:.3} ms"
    );
}
