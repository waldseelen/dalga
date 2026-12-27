//! Calm, borderless Home/Browse shelf cards and shared artwork helpers.

use eframe::egui::{self, Color32, FontId, Rect, Vec2};
use ytm_core::{BrowseCard, BrowseCardKind, PlaylistSummary};

use crate::artwork::ArtworkCache;
use crate::i18n::{Key, ResolvedLang, tr};
use crate::icons::Icon;
use crate::navigation::ToastState;
use crate::playback_ops::PlayAction;
use crate::sync_queue::SyncQueue;
use crate::theme::Palette;
use crate::tokens;
use crate::views::context_menu::{ContextMenuEnv, ContextTarget, attach_context_menu};
use crate::views::layout_helpers::paint_focus_ring;

#[path = "home_continue.rs"]
mod continue_row;
pub(crate) use continue_row::{
    render_collapsible_subtitle, render_continue_card, render_skeleton_shelves,
};

const CARD_W_DEFAULT: f32 = 148.0;
const CARD_W_NARROW: f32 = 128.0;
const CARD_PLAY_SIZE: f32 = 36.0;

/// Shared mutable rendering environment for Home shelves, cards, and track rows.
pub(crate) struct ShelfUiEnv<'a> {
    pub lang: ResolvedLang,
    pub playlists: &'a [PlaylistSummary],
    pub sync_queue: &'a mut SyncQueue,
    pub artwork: &'a mut ArtworkCache,
    pub toast: &'a mut Option<ToastState>,
    pub actions: &'a mut Vec<PlayAction>,
}

/// Deterministic shelf card width for the current viewport width.
#[must_use]
pub(crate) fn shelf_card_width(avail_w: f32) -> f32 {
    if avail_w < 460.0 {
        CARD_W_NARROW
    } else {
        CARD_W_DEFAULT
    }
}

/// Render a borderless cover card (cover, title, subtitle; no Open button).
/// Clicking opens/plays the card; hovering or focusing a track card overlays a Play button
/// inside the cover rect without shifting any layout geometry.
pub(crate) fn render_shelf_card(
    ui: &mut egui::Ui,
    pal: &Palette,
    card: &BrowseCard,
    id_salt: egui::Id,
    card_w: f32,
    env: &mut ShelfUiEnv<'_>,
) {
    let lang = env.lang;
    let title_h = 18.0_f32;
    let sub_h = 16.0_f32;
    let card_h = card_w + tokens::SPACE_MD + title_h + 2.0 + sub_h;
    let (card_rect, _) = ui.allocate_exact_size(Vec2::new(card_w, card_h), egui::Sense::hover());
    if !ui.is_rect_visible(card_rect) {
        return;
    }

    let card_resp = ui.interact(card_rect, id_salt, egui::Sense::click());
    let play_id = id_salt.with("play");
    let play_focused = ui.ctx().memory(|m| m.has_focus(play_id));
    let hovered = card_resp.hovered() || ui.rect_contains_pointer(card_rect);
    let focused = card_resp.has_focus();
    let show_overlay = hovered || focused || play_focused;

    let cover_rect = Rect::from_min_size(card_rect.min, Vec2::splat(card_w));
    let radius = if card.kind == BrowseCardKind::Artist {
        card_w * 0.5
    } else {
        tokens::RADIUS_ART as f32
    };
    paint_art_rect(
        ui,
        pal,
        cover_rect,
        card.thumbnail_url.as_deref(),
        radius,
        env.artwork,
    );

    let mut play_clicked = false;
    if show_overlay {
        ui.painter()
            .rect_filled(cover_rect, radius, Color32::from_black_alpha(48));
        if card.kind == BrowseCardKind::Track {
            let play_rect = Rect::from_min_size(
                egui::pos2(
                    cover_rect.right() - CARD_PLAY_SIZE - tokens::SPACE_MD,
                    cover_rect.bottom() - CARD_PLAY_SIZE - tokens::SPACE_MD,
                ),
                Vec2::splat(CARD_PLAY_SIZE),
            );
            let play_resp = ui.interact(play_rect, play_id, egui::Sense::click());
            let fill = if play_resp.hovered() {
                pal.primary_btn_bg
            } else {
                Color32::from_rgba_unmultiplied(
                    pal.primary_btn_bg.r(),
                    pal.primary_btn_bg.g(),
                    pal.primary_btn_bg.b(),
                    235,
                )
            };
            ui.painter()
                .circle_filled(play_rect.center(), CARD_PLAY_SIZE * 0.5, fill);
            let ic = Rect::from_center_size(play_rect.center(), Vec2::splat(tokens::ICON_MD));
            Icon::Play
                .image(tokens::ICON_MD, pal.primary_btn_fg)
                .paint_at(ui, ic);
            paint_focus_ring(ui, &play_resp, pal.focus_ring());
            if play_resp.hovered() {
                ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
            }
            let enter_play = play_resp.has_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
            play_clicked = play_resp.clicked() || enter_play;
            play_resp.widget_info(|| {
                egui::WidgetInfo::labeled(egui::WidgetType::Button, true, tr(lang, Key::CtxPlayNow))
            });
        }
    }

    let text_top = cover_rect.bottom() + tokens::SPACE_MD;
    let title_rect = Rect::from_min_size(
        egui::pos2(card_rect.left(), text_top),
        Vec2::new(card_w, title_h),
    );
    let sub_rect = Rect::from_min_size(
        egui::pos2(card_rect.left(), text_top + title_h + 2.0),
        Vec2::new(card_w, sub_h),
    );
    let mut title_ui = ui.new_child(egui::UiBuilder::new().max_rect(title_rect));
    title_ui.add(
        egui::Label::new(
            egui::RichText::new(&card.title)
                .font(FontId::proportional(tokens::FONT_BODY))
                .color(pal.text_primary),
        )
        .truncate()
        .selectable(false),
    );
    let mut sub_ui = ui.new_child(egui::UiBuilder::new().max_rect(sub_rect));
    sub_ui.add(
        egui::Label::new(
            egui::RichText::new(&card.subtitle)
                .font(FontId::proportional(tokens::FONT_SMALL))
                .color(pal.text_muted),
        )
        .truncate()
        .selectable(false),
    );

    if hovered && !play_clicked {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    paint_focus_ring(ui, &card_resp, pal.focus_ring());

    if card.kind == BrowseCardKind::Track
        && let Some(id) = &card.video_id
    {
        crate::play_ahead::mark(&card_resp, id);
    }

    let enter_card = focused && ui.input(|i| i.key_pressed(egui::Key::Enter));
    if play_clicked || card_resp.clicked() || enter_card {
        match card.kind {
            BrowseCardKind::Track => {
                if let Some(ContextTarget::Track { track, .. }) =
                    ContextTarget::from_browse_card(card)
                {
                    env.actions.push(PlayAction::PlayFromList {
                        tracks: vec![track],
                        start_idx: 0,
                    });
                }
            }
            BrowseCardKind::Artist | BrowseCardKind::Album | BrowseCardKind::Playlist => {
                if let Some(bid) = &card.browse_id {
                    env.actions.push(PlayAction::OpenBrowse(bid.clone()));
                }
            }
        }
    }

    if let Some(target) = ContextTarget::from_browse_card(card) {
        attach_context_menu(
            &card_resp,
            || target,
            ContextMenuEnv {
                lang,
                playlists: env.playlists,
                sync_queue: env.sync_queue,
                toast: env.toast,
                actions: env.actions,
            },
            None,
        );
    }
}

pub(crate) fn paint_art_rect(
    ui: &mut egui::Ui,
    pal: &Palette,
    rect: Rect,
    url: Option<&str>,
    radius: f32,
    artwork: &mut ArtworkCache,
) {
    let size = rect.size();
    let tex_opt = url.and_then(|u| {
        if size.x >= 96.0 || size.y >= 96.0 {
            artwork.texture_for_card(ui.ctx(), u)
        } else {
            artwork.texture_for(ui.ctx(), u)
        }
    });
    if let Some(tex) = tex_opt {
        let uv = crate::artwork_hires::cover_crop_uv(tex.size_vec2(), size);
        egui::Image::new((tex.id(), size))
            .uv(uv)
            .corner_radius(radius)
            .paint_at(ui, rect);
    } else {
        ui.painter().rect_filled(rect, radius, pal.bg_elevated);
    }
}
