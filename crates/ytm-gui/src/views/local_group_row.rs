//! Album and artist row widget for Local Library: clicking opens, cover hover plays/pauses.

use eframe::egui::{self, Color32, CornerRadius, Rect, RichText, Vec2};

use crate::i18n::{Key, ResolvedLang, tr};
use crate::icons::Icon;
use crate::theme::Palette;
use crate::tokens;
use crate::views::buttons::{IconBtn, icon_button_at};
use crate::views::layout_helpers::paint_focus_ring;

pub(super) const GROUP_ROW_H: f32 = tokens::ROW_HEIGHT;
const GROUP_COVER_SIZE: f32 = tokens::ROW_ART_SIZE;

/// Returns `(opened, play_clicked)`.
#[allow(clippy::too_many_arguments)]
pub(super) fn render_group_row(
    ui: &mut egui::Ui,
    id: egui::Id,
    cover_path: Option<&str>,
    title: &str,
    subtitle: &str,
    current: bool,
    is_playing: bool,
    pal: &Palette,
    lang: ResolvedLang,
    artwork: &mut crate::artwork::ArtworkCache,
) -> (bool, bool) {
    let (rect, _) = ui.allocate_exact_size(
        Vec2::new(ui.available_width(), GROUP_ROW_H),
        egui::Sense::hover(),
    );
    if !ui.is_rect_visible(rect) {
        return (false, false);
    }
    let row_resp = ui.interact(rect, id, egui::Sense::click());
    let play_id = id.with("play");
    let hovered = row_resp.hovered() || ui.rect_contains_pointer(rect);
    let focused = row_resp.has_focus() || ui.ctx().memory(|m| m.has_focus(play_id));
    if hovered {
        ui.painter().rect_filled(
            rect,
            CornerRadius::same(tokens::RADIUS_CONTROL),
            pal.bg_hover,
        );
    }
    paint_focus_ring(ui, &row_resp, pal.focus_ring());

    let cover_rect = Rect::from_center_size(
        egui::pos2(
            rect.left() + tokens::ROW_PAD_X + GROUP_COVER_SIZE * 0.5,
            rect.center().y,
        ),
        Vec2::splat(GROUP_COVER_SIZE),
    );
    let radius = CornerRadius::same(tokens::RADIUS_CONTROL);
    ui.painter()
        .rect_filled(cover_rect, radius, pal.bg_elevated);
    if let Some(p) = cover_path
        && let Some(tex) = artwork.texture_for(ui.ctx(), p)
    {
        egui::Image::new(egui::load::SizedTexture::new(tex.id(), cover_rect.size()))
            .corner_radius(radius)
            .paint_at(ui, cover_rect);
    } else {
        let ic = Rect::from_center_size(cover_rect.center(), Vec2::splat(tokens::ICON_SM));
        Icon::Music
            .image(tokens::ICON_SM, pal.text_subtle)
            .paint_at(ui, ic);
    }

    let mut play_clicked = false;
    if hovered || focused || current {
        ui.painter()
            .rect_filled(cover_rect, radius, Color32::from_black_alpha(150));
        if hovered || focused {
            let btn = IconBtn {
                icon: if current && is_playing {
                    Icon::Pause
                } else {
                    Icon::Play
                },
                tooltip: if current && is_playing {
                    tr(lang, Key::PlayerPause)
                } else {
                    tr(lang, Key::PlayerPlay)
                },
                active: false,
                enabled: true,
            };
            play_clicked = icon_button_at(ui, cover_rect, play_id, pal, btn).clicked();
        } else {
            let ic = Rect::from_center_size(cover_rect.center(), Vec2::splat(tokens::ICON_MD));
            Icon::Wave
                .image(tokens::ICON_MD, pal.playing_accent)
                .paint_at(ui, ic);
        }
    }

    let text_left = cover_rect.right() + tokens::ROW_COLUMN_GAP;
    let text_w = (rect.right() - text_left - tokens::ROW_PAD_X).max(40.0);
    let text_rect = Rect::from_min_max(
        egui::pos2(text_left, rect.top() + 4.0),
        egui::pos2(text_left + text_w, rect.bottom() - 4.0),
    );
    let mut text_ui = ui.new_child(
        egui::UiBuilder::new()
            .max_rect(text_rect)
            .layout(egui::Layout::top_down(egui::Align::Min)),
    );
    text_ui.spacing_mut().item_spacing.y = 0.0;
    let title_col = if current {
        pal.playing_accent
    } else {
        pal.text_primary
    };
    text_ui.add(
        egui::Label::new(
            RichText::new(title)
                .font(egui::FontId::proportional(tokens::FONT_BODY))
                .color(title_col),
        )
        .truncate()
        .selectable(false),
    );
    text_ui.add(
        egui::Label::new(
            RichText::new(subtitle)
                .font(egui::FontId::proportional(tokens::FONT_SMALL))
                .color(pal.text_muted),
        )
        .truncate()
        .selectable(false),
    );

    let enter = row_resp.has_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
    let opened = !play_clicked && (row_resp.clicked() || enter);
    if hovered && !play_clicked {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    (opened, play_clicked)
}
