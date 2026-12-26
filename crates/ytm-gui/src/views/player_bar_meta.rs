//! Clock slots, live radio badge, and metadata link composition for player bar and mini player.

use eframe::egui::{self, Color32, Pos2, Rect, Vec2};

use crate::i18n::{ResolvedLang, tr};
use crate::media_source::PlayableItem;
use crate::play_intent::{StatusLabel, status_label};
use crate::playback_ops::PlayAction;
use crate::player::PlayerState;
use crate::reveal::MetadataLinkTarget;
use crate::theme::Palette;
use crate::tokens;
use crate::views::clock_label::clock_slot;
use crate::views::inspect_helpers::format_elapsed_hms;
use crate::views::metadata_links::{LinkStyle, artist_links_at, metadata_link_at};

/// Render a fixed-width jitter-free clock label tinted with `color`, reusing `views::clock_label`.
pub(crate) fn tinted_clock_slot(
    ui: &mut egui::Ui,
    text: &str,
    shape: &str,
    align: egui::Align,
    color: Color32,
) {
    ui.scope(|ui| {
        ui.visuals_mut().override_text_color = Some(color);
        clock_slot(ui, text, shape, align);
    });
}

/// Live radio elapsed clock + `LIVE` badge (H-D3 / V1: uses `pal.playing_accent`, no seek line).
pub(crate) fn live_badge(
    ui: &mut egui::Ui,
    pal: &Palette,
    lang: ResolvedLang,
    state: &PlayerState,
    position_sec: f64,
) {
    let label = status_label(state);
    if let Some(key) = label.key() {
        ui.label(
            egui::RichText::new(tr(lang, key))
                .size(tokens::FONT_CAPTION)
                .color(pal.text_subtle),
        );
        return;
    }
    if label != StatusLabel::Live && !matches!(state, PlayerState::Paused { .. }) {
        return;
    }
    let elapsed = format_elapsed_hms(position_sec);
    let accent = pal.playing_accent;
    let dot_size = 6.0;
    let (dot_rect, _) = ui.allocate_exact_size(Vec2::splat(dot_size), egui::Sense::hover());
    ui.painter()
        .circle_filled(dot_rect.center(), dot_size * 0.5, accent);
    ui.label(
        egui::RichText::new("LIVE")
            .size(tokens::FONT_CAPTION)
            .color(accent),
    );
    tinted_clock_slot(ui, &elapsed, &elapsed, egui::Align::Min, pal.text_subtle);
}

/// Layout options for [`player_track_metadata`].
pub(crate) struct MetaOpts {
    pub show_album: bool,
    pub max_width: f32,
    pub id_salt: egui::Id,
}

/// Render title link (reveal in list), separate artist links, and optional album link.
/// Returns `true` if any metadata link was activated this frame.
pub(crate) fn player_track_metadata(
    ui: &mut egui::Ui,
    pal: &Palette,
    track: &PlayableItem,
    opts: MetaOpts,
    actions: &mut Vec<PlayAction>,
) -> bool {
    let MetaOpts {
        show_album,
        max_width,
        id_salt,
    } = opts;
    let mut activated = false;
    let w = max_width.max(40.0);
    let title_style = LinkStyle::title(ui, pal);
    let sub_style = LinkStyle::secondary(ui, pal);
    let title_h = ui.fonts(|f| f.row_height(&title_style.font_id));
    let sub_h = ui.fonts(|f| f.row_height(&sub_style.font_id));

    let (title_rect, _) = ui.allocate_exact_size(Vec2::new(w, title_h), egui::Sense::hover());
    let title_res = metadata_link_at(
        ui,
        title_rect,
        id_salt.with("title"),
        &track.title,
        &title_style,
    );
    if title_res.activated {
        actions.push(PlayAction::RevealCurrent);
        activated = true;
    }

    let artist_names: Vec<&str> = track
        .artists
        .iter()
        .map(|a| a.name.as_str())
        .filter(|s| !s.is_empty())
        .collect();
    let album_name = track
        .album
        .as_ref()
        .map(|a| a.name.as_str())
        .filter(|s| !s.is_empty() && show_album);

    if artist_names.is_empty() && album_name.is_none() {
        return activated;
    }

    let (sub_rect, _) = ui.allocate_exact_size(Vec2::new(w, sub_h), egui::Sense::hover());
    let mut x = sub_rect.left();
    // Only give room to the album link after every artist fits with comfortable breathing room.
    let total_artists_w = measure_full_artists_width(ui, &artist_names, &sub_style.font_id);
    let sep = if artist_names.is_empty() { "" } else { " · " };
    let sep_w = if album_name.is_some() && !sep.is_empty() {
        ui.fonts(|f| {
            f.layout_no_wrap(sep.to_owned(), sub_style.font_id.clone(), sub_style.color)
                .size()
                .x
        })
    } else {
        0.0
    };
    let show_album_here = album_name.is_some() && (w - total_artists_w - sep_w) >= 48.0;
    let artist_budget = if show_album_here {
        total_artists_w.min(w)
    } else {
        w
    };

    if !artist_names.is_empty() {
        let artists_rect = Rect::from_min_max(
            Pos2::new(x, sub_rect.top()),
            Pos2::new((x + artist_budget).min(sub_rect.right()), sub_rect.bottom()),
        );
        if let Some(idx) = artist_links_at(
            ui,
            artists_rect,
            id_salt.with("artists"),
            &artist_names,
            &sub_style,
        ) {
            actions.push(PlayAction::OpenTrackLink {
                item: track.clone(),
                target: MetadataLinkTarget::Artist(idx),
            });
            activated = true;
        }
        x = (x + total_artists_w).min(sub_rect.right());
    }

    if show_album_here && let Some(al_name) = album_name {
        if !sep.is_empty() {
            ui.painter().text(
                Pos2::new(x, sub_rect.center().y),
                egui::Align2::LEFT_CENTER,
                sep,
                sub_style.font_id.clone(),
                pal.text_subtle,
            );
            x += sep_w;
        }
        let album_rect = Rect::from_min_max(
            Pos2::new(x, sub_rect.top()),
            Pos2::new(sub_rect.right(), sub_rect.bottom()),
        );
        let album_res =
            metadata_link_at(ui, album_rect, id_salt.with("album"), al_name, &sub_style);
        if album_res.activated {
            actions.push(PlayAction::OpenTrackLink {
                item: track.clone(),
                target: MetadataLinkTarget::Album,
            });
            activated = true;
        }
    }

    activated
}

fn measure_full_artists_width(ui: &egui::Ui, artists: &[&str], font_id: &egui::FontId) -> f32 {
    if artists.is_empty() {
        return 0.0;
    }
    ui.fonts(|f| {
        let sep_w = f
            .layout_no_wrap(", ".to_owned(), font_id.clone(), Color32::WHITE)
            .size()
            .x;
        let mut total = 0.0_f32;
        for (i, name) in artists.iter().enumerate() {
            if i > 0 {
                total += sep_w;
            }
            total += f
                .layout_no_wrap((*name).to_owned(), font_id.clone(), Color32::WHITE)
                .size()
                .x;
        }
        total
    })
}
