//! Plain clickable entity rows (albums, artists, playlists, radio) and section headings for Search.
//!
//! No Open or Play buttons on cards/rows (V6/V8); radio tunes on single click (V5).

use eframe::egui::{self, CornerRadius, FontId, Pos2, Rect, Vec2};
use ytm_core::{BrowseCard, BrowseCardKind, RadioStation};

use crate::artwork::ArtworkCache;
use crate::icons::{Icon, paint_icon};
use crate::playback_ops::PlayAction;
use crate::theme::Palette;
use crate::tokens;
use crate::views::context_menu::{ContextMenuEnv, ContextTarget, attach_context_menu_ex};
use crate::views::layout_helpers::paint_focus_ring;
use crate::views::search::rows::TrackRowEnv;

/// Plain clickable row for albums, artists, playlists, and radio stations (no Open/Play buttons).
pub(crate) fn render_plain_row(
    ui: &mut egui::Ui,
    _id: egui::Id,
    pal: &Palette,
    icon: Icon,
    art: Option<egui::TextureId>,
    title: &str,
    subtitle: &str,
) -> egui::Response {
    let h = tokens::ROW_HEIGHT;
    let w = ui.available_width().max(80.0);
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(w, h), egui::Sense::click());
    if !ui.is_rect_visible(rect) {
        return resp;
    }
    let hovered = resp.hovered();
    let focused = resp.has_focus();
    if hovered || focused {
        ui.painter().rect_filled(
            rect,
            CornerRadius::same(tokens::RADIUS_CONTROL),
            pal.bg_hover,
        );
        if hovered {
            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
        }
    }
    paint_focus_ring(ui, &resp, pal.focus_ring());

    let art_size = tokens::ROW_ART_SIZE;
    let art_rect = Rect::from_min_size(
        Pos2::new(
            rect.left() + tokens::ROW_PAD_X,
            rect.center().y - art_size * 0.5,
        ),
        Vec2::splat(art_size),
    );
    if let Some(tex) = art {
        egui::Image::new((tex, Vec2::splat(art_size)))
            .corner_radius(tokens::RADIUS_CONTROL)
            .paint_at(ui, art_rect);
    } else {
        ui.painter().rect_filled(
            art_rect,
            CornerRadius::same(tokens::RADIUS_CONTROL),
            pal.bg_elevated,
        );
        let ic_rect = Rect::from_center_size(art_rect.center(), Vec2::splat(tokens::ICON_MD));
        icon.image(tokens::ICON_MD, pal.text_muted)
            .paint_at(ui, ic_rect);
    }

    let text_x = art_rect.right() + tokens::ROW_COLUMN_GAP;
    let text_w = (rect.right() - tokens::ROW_PAD_X - text_x).max(20.0);
    let title_galley = layout_one_line(
        ui,
        title,
        text_w,
        FontId::proportional(tokens::FONT_BODY),
        pal.text_primary,
    );
    if subtitle.is_empty() {
        let y = rect.center().y - title_galley.size().y * 0.5;
        ui.painter()
            .galley(Pos2::new(text_x, y), title_galley, pal.text_primary);
    } else {
        let sub_galley = layout_one_line(
            ui,
            subtitle,
            text_w,
            FontId::proportional(tokens::FONT_SMALL),
            pal.text_muted,
        );
        let total_h = title_galley.size().y + sub_galley.size().y;
        let top = rect.center().y - total_h * 0.5;
        ui.painter()
            .galley(Pos2::new(text_x, top), title_galley, pal.text_primary);
        ui.painter().galley(
            Pos2::new(text_x, top + total_h - sub_galley.size().y),
            sub_galley,
            pal.text_muted,
        );
    }

    resp.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, true, title));
    resp
}

pub(crate) fn render_card_row(
    ui: &mut egui::Ui,
    card: &BrowseCard,
    idx: usize,
    env: &mut TrackRowEnv<'_>,
) {
    let icon = match card.kind {
        BrowseCardKind::Artist => Icon::User,
        BrowseCardKind::Album => Icon::Layers,
        BrowseCardKind::Playlist => Icon::ListMusic,
        BrowseCardKind::Track => Icon::Music,
    };
    let art = card
        .thumbnail_url
        .as_deref()
        .and_then(|url| env.artwork.texture_for(ui.ctx(), url))
        .map(egui::TextureHandle::id);
    let id = ui.id().with(("search_yt_card", idx, &card.title));
    let resp = render_plain_row(ui, id, env.pal, icon, art, &card.title, &card.subtitle);
    let enter = resp.has_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
    if (resp.clicked() || enter)
        && let Some(bid) = &card.browse_id
    {
        env.actions.push(PlayAction::OpenBrowse(bid.clone()));
    }
    if let Some(target) = ContextTarget::from_browse_card(card) {
        attach_context_menu_ex(
            ui,
            &resp,
            false,
            || target,
            ContextMenuEnv {
                lang: env.lang,
                playlists: env.playlists,
                sync_queue: env.sync_queue,
                toast: env.toast,
                actions: env.actions,
            },
            None,
            None,
        );
    }
}

pub(crate) fn render_radio_row(
    ui: &mut egui::Ui,
    st: &RadioStation,
    idx: usize,
    pal: &Palette,
    artwork: &mut ArtworkCache,
) -> bool {
    let art = (!st.favicon.trim().is_empty()
        && ytm_core::validate_public_http_url(st.favicon.trim()).is_ok())
    .then(|| artwork.texture_for(ui.ctx(), st.favicon.trim()))
    .flatten()
    .map(egui::TextureHandle::id);
    let mut sub = Vec::new();
    if !st.country.trim().is_empty() {
        sub.push(st.country.as_str());
    }
    if !st.tags.trim().is_empty() {
        sub.push(st.tags.as_str());
    }
    let subtitle = sub.join(" · ");
    let id = ui.id().with(("search_radio_row", idx, &st.stationuuid));
    let resp = render_plain_row(ui, id, pal, Icon::Radio, art, &st.name, &subtitle);
    let enter = resp.has_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
    resp.clicked() || enter
}

pub(crate) fn render_section_heading(ui: &mut egui::Ui, pal: &Palette, title: &str) {
    ui.add_space(tokens::SPACE_LG);
    ui.label(
        crate::fonts::semibold(title)
            .size(tokens::FONT_SECTION)
            .color(pal.text_primary),
    );
    ui.add_space(tokens::SPACE_XS);
}

pub(crate) fn paint_quiet_icon_line(ui: &mut egui::Ui, pal: &Palette, icon: Icon, text: &str) {
    ui.horizontal(|ui| {
        paint_icon(ui, icon, tokens::ICON_SM, pal.text_muted);
        ui.label(
            egui::RichText::new(text)
                .size(tokens::FONT_SMALL)
                .color(pal.text_muted),
        );
    });
}

fn layout_one_line(
    ui: &egui::Ui,
    text: &str,
    max_width: f32,
    font_id: FontId,
    color: egui::Color32,
) -> std::sync::Arc<egui::Galley> {
    let mut job = egui::text::LayoutJob::single_section(
        text.to_owned(),
        egui::TextFormat {
            font_id,
            color,
            ..Default::default()
        },
    );
    job.wrap = egui::text::TextWrapping {
        max_width,
        max_rows: 1,
        break_anywhere: false,
        overflow_character: Some('…'),
    };
    ui.fonts(|f| f.layout_job(job))
}
