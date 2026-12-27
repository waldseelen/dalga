//! Read-only 88×88 mosaic playlist cover (up to 4 cached track covers, zero new network work).

use std::io::{Cursor, Write};

use eframe::egui::{self, Color32, CornerRadius, Pos2, Rect, Stroke, TextureId, Vec2};
use ytm_core::{Playlist, Track};

use crate::artwork::ArtworkCache;
use crate::icons::Icon;
use crate::theme::Palette;
use crate::tokens;

pub(super) const COVER_SIZE: f32 = 88.0;
/// Cap how many leading tracks are inspected per frame so large playlists stay O(1).
const MOSAIC_SCAN_LIMIT: usize = 32;

fn track_thumb_url<'a>(track: &'a Track, buf: &'a mut [u8; 128]) -> Option<&'a str> {
    if let Some(url) = track
        .thumbnail_url
        .as_deref()
        .filter(|u| !u.trim().is_empty())
    {
        return Some(url);
    }
    if track.video_id.is_empty() {
        return None;
    }
    let mut cursor = Cursor::new(&mut buf[..]);
    write!(
        cursor,
        "https://i.ytimg.com/vi/{}/mqdefault.jpg",
        track.video_id
    )
    .ok()?;
    let len = cursor.position() as usize;
    std::str::from_utf8(&buf[..len]).ok()
}

/// Paint an 88×88 rounded cover mosaic using up to 4 already-cached track covers.
/// Strictly read-only: never queues disk or network fetches beyond what rows load.
pub(super) fn paint_mosaic_cover(
    ui: &mut egui::Ui,
    pl: &Playlist,
    artwork: &ArtworkCache,
    pal: &Palette,
) {
    let (rect, _) = ui.allocate_exact_size(Vec2::splat(COVER_SIZE), egui::Sense::hover());
    let radius = CornerRadius::same(tokens::RADIUS_ART);
    ui.painter().rect_filled(rect, radius, pal.bg_elevated);

    let mut tex_ids: [Option<TextureId>; 4] = [None; 4];
    let mut tex_count = 0usize;
    let mut url_buf = [0u8; 128];
    for track in pl.tracks.iter().take(MOSAIC_SCAN_LIMIT) {
        if let Some(url) = track_thumb_url(track, &mut url_buf)
            && let Some(tex) = artwork.cached_texture_for(url)
        {
            let id = tex.id();
            if !tex_ids[..tex_count].contains(&Some(id)) {
                tex_ids[tex_count] = Some(id);
                tex_count += 1;
                if tex_count == 4 {
                    break;
                }
            }
        }
    }
    let tex_ids = &tex_ids[..tex_count];

    match tex_ids.len() {
        0 => {
            ui.painter().rect_stroke(
                rect,
                radius,
                Stroke::new(1.0_f32, pal.border_subtle),
                egui::StrokeKind::Inside,
            );
            let ic = Rect::from_center_size(rect.center(), Vec2::splat(28.0));
            Icon::ListMusic
                .image(28.0, pal.text_subtle)
                .paint_at(ui, ic);
        }
        1 => {
            if let Some(tid) = tex_ids[0] {
                egui::Image::new(egui::load::SizedTexture::new(tid, rect.size()))
                    .corner_radius(radius)
                    .tint(Color32::WHITE)
                    .paint_at(ui, rect);
            }
        }
        _ => {
            let half = COVER_SIZE * 0.5;
            let corners = [
                (
                    Rect::from_min_size(rect.min, Vec2::splat(half)),
                    CornerRadius {
                        nw: tokens::RADIUS_ART,
                        ..CornerRadius::ZERO
                    },
                ),
                (
                    Rect::from_min_size(
                        Pos2::new(rect.left() + half, rect.top()),
                        Vec2::splat(half),
                    ),
                    CornerRadius {
                        ne: tokens::RADIUS_ART,
                        ..CornerRadius::ZERO
                    },
                ),
                (
                    Rect::from_min_size(
                        Pos2::new(rect.left(), rect.top() + half),
                        Vec2::splat(half),
                    ),
                    CornerRadius {
                        sw: tokens::RADIUS_ART,
                        ..CornerRadius::ZERO
                    },
                ),
                (
                    Rect::from_min_size(
                        Pos2::new(rect.left() + half, rect.top() + half),
                        Vec2::splat(half),
                    ),
                    CornerRadius {
                        se: tokens::RADIUS_ART,
                        ..CornerRadius::ZERO
                    },
                ),
            ];
            for (i, (tile, cr)) in corners.into_iter().enumerate() {
                if let Some(&Some(tid)) = tex_ids.get(i) {
                    egui::Image::new(egui::load::SizedTexture::new(tid, tile.size()))
                        .corner_radius(cr)
                        .tint(Color32::WHITE)
                        .paint_at(ui, tile);
                } else {
                    ui.painter().rect_filled(tile, cr, pal.bg_hover);
                }
            }
        }
    }
}
