use eframe::egui::{self, Pos2, Rect, Vec2};
use ytm_core::{MusicVideoType, Playlist, PlaylistPrivacy, Track, TrackAvailability};

use super::*;
use crate::contracts::AccentPalette;
use crate::i18n::ResolvedLang;
use crate::state::ConfirmedMutation;
use crate::sync_queue::StagedOp;
use crate::theme::Palette;
use crate::views::tool_frame::stash_context;

fn setup_ctx(font_scale: f32, lang: ResolvedLang, pal: &Palette) -> egui::Context {
    let ctx = egui::Context::default();
    egui_extras::install_image_loaders(&ctx);
    crate::fonts::install(&ctx);
    crate::theme::apply_theme(&ctx, false, font_scale);
    stash_context(&ctx, lang, pal);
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

fn count_filled_primaries(shapes: &[egui::epaint::ClippedShape], pal: &Palette) -> usize {
    fn walk(shape: &egui::Shape, pal: &Palette, count: &mut usize) {
        match shape {
            egui::Shape::Rect(r) => {
                if r.fill == pal.primary_btn_bg
                    && (r.rect.height() - tokens::PRIMARY_BTN_H).abs() < 1.5
                {
                    *count += 1;
                }
            }
            egui::Shape::Vec(all) => all.iter().for_each(|s| walk(s, pal, count)),
            _ => {}
        }
    }
    let mut count = 0;
    for s in shapes {
        walk(&s.shape, pal, &mut count);
    }
    count
}

fn sample_playlist() -> Playlist {
    Playlist {
        id: "PL_SAMPLE".to_string(),
        title: "Örnek Liste".to_string(),
        description: None,
        privacy: PlaylistPrivacy::Private,
        owned: true,
        track_count: 1,
        tracks: vec![Track {
            video_id: "vid1".to_string(),
            set_video_id: Some("set1".to_string()),
            position: 0,
            title: "Test Track".to_string(),
            artists: Vec::new(),
            album: None,
            duration_sec: Some(180),
            release_year: None,
            music_video_type: MusicVideoType::AudioTrack,
            availability: TrackAvailability::Available,
            thumbnail_url: None,
        }],
    }
}

#[test]
fn apply_only_opens_confirmation_modal_and_never_executes() {
    let pal = Palette::ultra_dark(AccentPalette::Emerald);
    let ctx = setup_ctx(1.0, ResolvedLang::En, &pal);
    let pl = sample_playlist();
    let mut queue = SyncQueue::default();
    queue.push(StagedOp::AddTracks {
        playlist_id: pl.id.clone(),
        playlist_title: pl.title.clone(),
        tracks: pl.tracks.clone(),
        allow_duplicates: false,
    });
    let mut pending_modal = None;
    let mut toast = None;
    let size = Vec2::new(800.0, 600.0);

    let out = ctx.run(
        egui::RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, size)),
            ..Default::default()
        },
        |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| {
                show(
                    ui,
                    ResolvedLang::En,
                    &mut queue,
                    &mut pending_modal,
                    &mut toast,
                );
            });
        },
    );
    assert_eq!(count_filled_primaries(&out.shapes, &pal), 1);

    let mut texts = Vec::new();
    for s in &out.shapes {
        collect_texts(&s.shape, &mut texts);
    }
    let apply_pos = texts
        .iter()
        .find(|(t, _)| t == "Apply…")
        .expect("Apply button")
        .1
        .center();

    let click = egui::RawInput {
        screen_rect: Some(Rect::from_min_size(Pos2::ZERO, size)),
        events: vec![
            egui::Event::PointerMoved(apply_pos),
            egui::Event::PointerButton {
                pos: apply_pos,
                button: egui::PointerButton::Primary,
                pressed: true,
                modifiers: egui::Modifiers::NONE,
            },
            egui::Event::PointerButton {
                pos: apply_pos,
                button: egui::PointerButton::Primary,
                pressed: false,
                modifiers: egui::Modifiers::NONE,
            },
        ],
        ..Default::default()
    };
    let _ = ctx.run(click, |ctx| {
        egui::CentralPanel::default().show(ctx, |ui| {
            show(
                ui,
                ResolvedLang::En,
                &mut queue,
                &mut pending_modal,
                &mut toast,
            );
        });
    });

    assert!(
        matches!(
            &pending_modal,
            Some(PendingMutation {
                action: ConfirmedMutation::ExecuteSync { entries },
                ..
            }) if entries.len() == 1
        ),
        "Apply must open ExecuteSync confirmation modal"
    );
    assert_eq!(
        queue.entries().len(),
        1,
        "Apply must NOT remove or execute queued entries"
    );
}
