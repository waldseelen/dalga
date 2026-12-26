//! V4 shared track row component with fixed column geometry, zero shift on hover/focus,
//! static wave mark on the playing row, inline metadata links, and draggable row response.

use eframe::egui::{self, Color32, CornerRadius, Pos2, Rect, Vec2};

use crate::i18n::{ResolvedLang, txt};
use crate::icons::Icon;
use crate::theme::Palette;
use crate::tokens;
use crate::views::buttons::{IconBtn, icon_button_at};
use crate::views::layout_helpers::paint_focus_ring;
use crate::views::metadata_links::{LinkStyle, metadata_link_at};

#[path = "track_row_header.rs"]
mod header;
#[path = "track_row_paint.rs"]
mod paint;

pub use header::{RowGeometry, compute_row_geometry, track_row_header};
use paint::{fmt_usize, paint_cover, paint_main_column, paint_row_bg};

/// Playback state of a row relative to the currently loaded track.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum RowPlayState {
    #[default]
    Idle,
    Playing,
    Paused,
}

/// Optional columns and density toggle for a track list (V11).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TrackRowFields {
    pub cover: bool,
    pub artist: bool,
    pub album: bool,
    pub duration: bool,
    pub compact: bool,
    pub media_type: bool,
    pub availability: bool,
    pub track_id: bool,
}

impl Default for TrackRowFields {
    fn default() -> Self {
        Self {
            cover: true,
            artist: true,
            album: true,
            duration: true,
            compact: false,
            media_type: false,
            availability: false,
            track_id: false,
        }
    }
}

impl TrackRowFields {
    /// Fixed row height in logical points (44 pt normal, 32 pt compact; V2 / V4).
    #[must_use]
    pub const fn row_height(self) -> f32 {
        if self.compact {
            tokens::ROW_HEIGHT_COMPACT
        } else {
            tokens::ROW_HEIGHT
        }
    }
}

/// Borrowed input for one track row; avoids per-row owned string allocations.
pub struct TrackRowInput<'a> {
    /// Stable unique ID for this row instance (handles duplicate tracks cleanly).
    pub id: egui::Id,
    /// Optional 1-based track number shown in the leading slot.
    pub number: Option<usize>,
    /// Optional pre-decoded artwork texture.
    pub artwork: Option<egui::TextureId>,
    pub title: &'a str,
    pub artists: &'a [&'a str],
    pub album: Option<&'a str>,
    /// Pre-formatted duration string (e.g. `"3:42"`).
    pub duration: Option<&'a str>,
    /// Optional media type label (shown only when `fields.media_type` is true).
    pub media_type: Option<&'a str>,
    /// Optional track id (shown only when `fields.track_id` is true).
    pub track_id: Option<&'a str>,
    pub play_state: RowPlayState,
    pub unavailable: bool,
    pub selected: bool,
    pub fields: TrackRowFields,
}

/// Event emitted by [`track_row`] for the current frame.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TrackRowAction {
    None,
    PlayPause,
    RowClicked { modifiers: egui::Modifiers },
    RowDoubleClicked,
    ArtistClicked(usize),
    AlbumClicked,
    MenuRequested,
}

/// Rendered row event paired with its draggable background response.
pub struct TrackRowOutput {
    pub action: TrackRowAction,
    /// Background response; attach drag payloads or context menus to this response.
    pub response: egui::Response,
}

/// Render a single V4 track row suitable for `ScrollArea::show_rows`.
/// Child buttons and links win over row clicks; off-screen rows return immediately.
pub fn track_row(
    ui: &mut egui::Ui,
    pal: &Palette,
    lang: ResolvedLang,
    input: &TrackRowInput<'_>,
) -> TrackRowOutput {
    let height = input.fields.row_height();
    let (rect, alloc_resp) = ui.allocate_exact_size(
        Vec2::new(ui.available_width(), height),
        egui::Sense::hover(),
    );
    if !ui.is_rect_visible(rect) {
        return TrackRowOutput {
            action: TrackRowAction::None,
            response: alloc_resp,
        };
    }

    let geom = compute_row_geometry(rect, input.fields, input.number.is_some());
    let row_resp = ui.interact(rect, input.id, egui::Sense::click_and_drag());

    let play_id = input.id.with("play");
    let menu_id = input.id.with("menu");
    let play_focused = ui.ctx().memory(|m| m.has_focus(play_id));
    let menu_focused = ui.ctx().memory(|m| m.has_focus(menu_id));
    let row_hovered = row_resp.hovered() || ui.rect_contains_pointer(rect);
    let row_focused = row_resp.has_focus();
    let show_play = row_hovered || row_focused || play_focused;
    let show_menu = row_hovered || row_focused || menu_focused;

    paint_row_bg(ui, rect, input.selected, row_hovered, pal);
    paint_focus_ring(ui, &row_resp, pal.focus_ring());

    let mut action = TrackRowAction::None;
    let active_play = input.play_state != RowPlayState::Idle;
    let play_btn = IconBtn {
        icon: if input.play_state == RowPlayState::Playing {
            Icon::Pause
        } else {
            Icon::Play
        },
        tooltip: if input.play_state == RowPlayState::Playing {
            txt(lang, "Duraklat", "Pause")
        } else {
            txt(lang, "Çal", "Play")
        },
        active: false,
        enabled: !input.unavailable,
    };

    if let Some(num_rect) = geom.number {
        if show_play {
            let r = Rect::from_center_size(
                num_rect.center(),
                Vec2::splat(tokens::ICON_TARGET.min(height)),
            );
            if icon_button_at(ui, r, play_id, pal, play_btn).clicked() {
                action = TrackRowAction::PlayPause;
            }
        } else if active_play {
            let r = Rect::from_center_size(num_rect.center(), Vec2::splat(tokens::ICON_MD));
            Icon::Wave
                .image(tokens::ICON_MD, pal.playing_accent)
                .paint_at(ui, r);
        } else if let Some(n) = input.number {
            let mut buf = [0u8; 20];
            let s = fmt_usize(n, &mut buf);
            let font = egui::TextStyle::Small.resolve(ui.style());
            ui.painter().text(
                num_rect.center(),
                egui::Align2::CENTER_CENTER,
                s,
                font,
                pal.text_subtle,
            );
        }
    }

    if let Some(cover_rect) = geom.cover {
        paint_cover(ui, cover_rect, input.artwork, input.unavailable, pal);
        if geom.number.is_none() && (show_play || active_play) {
            ui.painter().rect_filled(
                cover_rect,
                CornerRadius::same(tokens::RADIUS_CONTROL),
                Color32::from_black_alpha(150),
            );
            if show_play {
                if icon_button_at(ui, cover_rect, play_id, pal, play_btn).clicked() {
                    action = TrackRowAction::PlayPause;
                }
            } else {
                let r = Rect::from_center_size(cover_rect.center(), Vec2::splat(tokens::ICON_MD));
                Icon::Wave
                    .image(tokens::ICON_MD, pal.playing_accent)
                    .paint_at(ui, r);
            }
        }
    }

    let inner_act = paint_main_column(ui, geom.main, geom.narrow, pal, lang, input);
    if action == TrackRowAction::None && inner_act != TrackRowAction::None {
        action = inner_act;
    }

    if let Some(album_rect) = geom.album
        && let Some(album) = input.album
        && !album.is_empty()
    {
        let mut style = LinkStyle::secondary(ui, pal);
        if input.unavailable {
            style.color = pal.text_subtle;
        }
        if metadata_link_at(ui, album_rect, input.id.with("album"), album, &style).activated
            && action == TrackRowAction::None
        {
            action = TrackRowAction::AlbumClicked;
        }
    }

    if let Some(dur_rect) = geom.duration
        && let Some(dur) = input.duration
    {
        let font = egui::TextStyle::Small.resolve(ui.style());
        ui.painter().text(
            Pos2::new(dur_rect.right(), dur_rect.center().y),
            egui::Align2::RIGHT_CENTER,
            dur,
            font,
            pal.text_subtle,
        );
    }

    if show_menu {
        let btn_rect = Rect::from_center_size(
            geom.menu.center(),
            Vec2::splat(tokens::ICON_TARGET.min(height)),
        );
        let menu_btn = IconBtn {
            icon: Icon::More,
            tooltip: txt(lang, "Diğer seçenekler", "More options"),
            active: false,
            enabled: true,
        };
        if icon_button_at(ui, btn_rect, menu_id, pal, menu_btn).clicked()
            && action == TrackRowAction::None
        {
            action = TrackRowAction::MenuRequested;
        }
    }

    if action == TrackRowAction::None {
        let enter_on_row = row_focused && ui.input(|i| i.key_pressed(egui::Key::Enter));
        if enter_on_row {
            action = if active_play {
                TrackRowAction::PlayPause
            } else {
                TrackRowAction::RowDoubleClicked
            };
        } else if row_resp.double_clicked() {
            action = TrackRowAction::RowDoubleClicked;
        } else if row_resp.clicked() {
            let modifiers = ui.input(|i| i.modifiers);
            action = TrackRowAction::RowClicked { modifiers };
        }
    }

    row_resp.widget_info(|| {
        egui::WidgetInfo::selected(egui::WidgetType::Button, true, input.selected, input.title)
    });

    TrackRowOutput {
        action,
        response: row_resp,
    }
}

#[cfg(test)]
#[path = "track_row_tests.rs"]
mod tests;
