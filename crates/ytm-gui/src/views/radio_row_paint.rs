//! Avatar, badge, and metadata formatting helpers for [`super::radio_list`].

use eframe::egui::{self, Color32, CornerRadius, FontId, Rect, RichText, Vec2};
use ytm_core::{RadioStation, validate_public_http_url};

use crate::artwork::ArtworkCache;
use crate::i18n::{Key, ResolvedLang, tr};
use crate::icons::Icon;
use crate::play_intent::{StatusLabel, status_label};
use crate::player::PlayerState;
use crate::theme::Palette;
use crate::tokens;

pub(super) fn paint_active_stream_badge(
    ui: &mut egui::Ui,
    pal: &Palette,
    lang: ResolvedLang,
    state: &PlayerState,
) {
    let text = match (state, status_label(state)) {
        (PlayerState::Offline, _) => RichText::new(tr(lang, Key::RadioOfflineBadge))
            .font(FontId::proportional(tokens::FONT_CAPTION))
            .color(pal.status_err),
        (PlayerState::Retrying { attempt, .. }, _) => RichText::new(format!(
            "{} ({attempt}/2)",
            tr(lang, Key::RadioRetryingBadge)
        ))
        .font(FontId::proportional(tokens::FONT_CAPTION))
        .color(pal.status_warn),
        (_, StatusLabel::Live) => RichText::new("LIVE")
            .font(FontId::new(
                tokens::FONT_CAPTION,
                crate::fonts::semibold_family(),
            ))
            .color(pal.playing_accent),
        (_, label) => match label.key() {
            Some(key) => RichText::new(tr(lang, key))
                .font(FontId::proportional(tokens::FONT_CAPTION))
                .color(pal.text_muted),
            None => return,
        },
    };
    ui.add(egui::Label::new(text).selectable(false));
}

pub(super) fn paint_station_avatar(
    ui: &mut egui::Ui,
    pal: &Palette,
    rect: Rect,
    st: &RadioStation,
    artwork: &mut ArtworkCache,
    state: Option<&PlayerState>,
    row_hovered: bool,
) {
    let radius = CornerRadius::same(tokens::RADIUS_CONTROL);
    let favicon = st.favicon.trim();
    let texture = if !favicon.is_empty() && validate_public_http_url(favicon).is_ok() {
        artwork.texture_for(ui.ctx(), favicon)
    } else {
        None
    };

    if let Some(tex) = texture {
        egui::Image::from_texture(tex)
            .fit_to_exact_size(rect.size())
            .corner_radius(radius)
            .paint_at(ui, rect);
    } else {
        ui.painter().rect_filled(rect, radius, pal.bg_elevated);
        let initial = st
            .name
            .chars()
            .find(|c| c.is_alphanumeric())
            .map(|c| c.to_ascii_uppercase().to_string())
            .unwrap_or_else(|| "R".to_string());
        ui.painter().text(
            rect.center(),
            egui::Align2::CENTER_CENTER,
            initial,
            FontId::proportional(tokens::FONT_BODY),
            pal.text_muted,
        );
    }

    let (icon, tint) = match state {
        Some(s) if s.is_connecting() => return,
        Some(s) if s.is_active() && row_hovered => (Icon::Pause, Color32::WHITE),
        Some(s) if s.is_active() => (Icon::Wave, pal.playing_accent),
        _ if row_hovered => (Icon::Play, Color32::WHITE),
        _ => return,
    };
    ui.painter()
        .rect_filled(rect, radius, Color32::from_black_alpha(150));
    icon.image(tokens::ICON_MD, tint).paint_at(
        ui,
        Rect::from_center_size(rect.center(), Vec2::splat(tokens::ICON_MD)),
    );
}

pub(super) fn format_station_meta(st: &RadioStation) -> String {
    let mut parts = Vec::new();
    let country = if !st.country.trim().is_empty() {
        st.country.trim()
    } else {
        st.countrycode.trim()
    };
    if !country.is_empty() {
        parts.push(country.to_string());
    }
    let tags: Vec<&str> = st.tag_list().into_iter().take(3).collect();
    if !tags.is_empty() {
        parts.push(tags.join(", "));
    }
    if !st.codec.trim().is_empty() {
        parts.push(st.codec.trim().to_ascii_uppercase());
    }
    if st.bitrate > 0 {
        parts.push(format!("{} kbps", st.bitrate));
    }
    parts.join(" · ")
}
