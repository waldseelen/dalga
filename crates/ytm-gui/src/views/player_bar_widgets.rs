//! Shared V2 interactive controls for the floating player bar and mini player.
//!
//! Enforces V1 color discipline: only elapsed progress, active shuffle/repeat, and the live radio
//! badge use `pal.playing_accent`. Navigation, drawer toggles, like, and play/pause stay neutral.

use eframe::egui::{self, Color32, CornerRadius, Pos2, Rect, Stroke, Vec2};

use crate::i18n::{Key, ResolvedLang, tr};
use crate::icons::{Icon, Named};
use crate::player::PlayerState;
use crate::theme::Palette;
use crate::tokens;
use crate::views::layout_helpers::paint_focus_ring;

pub(crate) use super::meta::{MetaOpts, live_badge, player_track_metadata, tinted_clock_slot};

/// Parameters for [`seek_rail`].
pub(crate) struct SeekRail<'a> {
    pub id: egui::Id,
    pub value: f64,
    pub max_value: f64,
    pub width: f32,
    pub active_color: Color32,
    pub enabled: bool,
    pub step_amount: f64,
    pub label: &'a str,
}

/// Options for [`neutral_icon_button_sized`].
#[derive(Clone, Copy)]
pub(crate) struct NeutralBtnOpts<'a> {
    pub icon: Icon,
    pub target_size: f32,
    pub icon_size: f32,
    pub tooltip: &'a str,
    pub selected: bool,
    pub enabled: bool,
}

/// Outcome of a [`seek_rail`] interaction.
#[derive(Debug, Clone, Copy, Default)]
pub(crate) struct SeekOutcome {
    /// New value while dragging, clicking, or stepping with keyboard arrows.
    pub changed_to: Option<f64>,
    /// Final committed value on click release, drag stop, or keyboard step.
    pub committed_to: Option<f64>,
    pub hovered: bool,
    pub preview_frac: Option<f32>,
}

/// Frameless icon button with a **neutral** active/selected state (never uses `playing_accent`).
pub(crate) fn neutral_icon_button(
    ui: &mut egui::Ui,
    pal: &Palette,
    icon: Icon,
    tooltip: &str,
    selected: bool,
    enabled: bool,
) -> egui::Response {
    neutral_icon_button_sized(
        ui,
        pal,
        NeutralBtnOpts {
            icon,
            target_size: tokens::ICON_TARGET,
            icon_size: tokens::ICON_MD,
            tooltip,
            selected,
            enabled,
        },
    )
}

/// Sized frameless icon button with a neutral active/selected state.
pub(crate) fn neutral_icon_button_sized(
    ui: &mut egui::Ui,
    pal: &Palette,
    opts: NeutralBtnOpts<'_>,
) -> egui::Response {
    let NeutralBtnOpts {
        icon,
        target_size,
        icon_size,
        tooltip,
        selected,
        enabled,
    } = opts;
    let sense = if enabled {
        egui::Sense::click()
    } else {
        egui::Sense::hover()
    };
    let (rect, resp) = ui.allocate_exact_size(Vec2::splat(target_size), sense);
    let hovered = enabled && resp.hovered();
    let pressed = enabled && resp.is_pointer_button_down_on();

    let bg = if pressed {
        pal.selection_bg
    } else if hovered {
        pal.bg_hover
    } else if selected && enabled {
        pal.selection_bg
    } else {
        Color32::TRANSPARENT
    };
    if bg != Color32::TRANSPARENT {
        ui.painter()
            .rect_filled(rect, CornerRadius::same(tokens::RADIUS_CONTROL), bg);
    }

    let tint = if !enabled {
        Color32::from_rgba_unmultiplied(
            pal.text_subtle.r(),
            pal.text_subtle.g(),
            pal.text_subtle.b(),
            120,
        )
    } else if selected || hovered || pressed {
        pal.text_primary
    } else {
        pal.text_muted
    };

    let icon_rect = Rect::from_center_size(rect.center(), Vec2::splat(icon_size));
    icon.image(icon_size, tint).paint_at(ui, icon_rect);

    if enabled && hovered {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    paint_focus_ring(ui, &resp, pal.focus_ring());
    if selected {
        resp.named_toggle(true, tooltip)
    } else {
        resp.named(tooltip)
    }
}

/// Round monochrome Play / Pause / Buffering Spinner / Error Retry button.
pub(crate) fn monochrome_play_button(
    ui: &mut egui::Ui,
    pal: &Palette,
    size: f32,
    state: &PlayerState,
    lang: ResolvedLang,
    enabled: bool,
) -> egui::Response {
    let is_busy = matches!(
        state,
        PlayerState::Loading { .. } | PlayerState::Buffering { .. } | PlayerState::Retrying { .. }
    );
    let play_icon = match state {
        PlayerState::Playing { .. } => Icon::Pause,
        PlayerState::Error(_) | PlayerState::Offline => Icon::Refresh,
        _ => Icon::Play,
    };
    let hover = match state {
        PlayerState::Playing { .. } => tr(lang, Key::PlayerPause),
        PlayerState::Loading { .. } => tr(lang, Key::PlayerLoading),
        PlayerState::Buffering { .. } => tr(lang, Key::PlayerBuffering),
        PlayerState::Retrying { .. } => tr(lang, Key::PlayerConnecting),
        PlayerState::Error(_) | PlayerState::Offline => tr(lang, Key::BrowseRetry),
        _ => tr(lang, Key::PlayerPlay),
    };
    let sense = if enabled {
        egui::Sense::click()
    } else {
        egui::Sense::hover()
    };
    let (rect, resp) = ui.allocate_exact_size(Vec2::splat(size), sense);
    let hovered = enabled && resp.hovered();
    let pressed = enabled && resp.is_pointer_button_down_on();
    let fill = if !enabled {
        pal.bg_elevated
    } else if pressed {
        shift_tone(pal.primary_btn_bg, !pal.dark_mode, 28)
    } else if hovered {
        shift_tone(pal.primary_btn_bg, !pal.dark_mode, 16)
    } else {
        pal.primary_btn_bg
    };
    let fg = if enabled {
        pal.primary_btn_fg
    } else {
        pal.text_subtle
    };
    ui.painter().circle_filled(rect.center(), size * 0.5, fill);
    if !enabled {
        ui.painter().circle_stroke(
            rect.center(),
            size * 0.5,
            Stroke::new(1.0_f32, pal.border_subtle),
        );
    }

    let icon_sz = (size * 0.45).round();
    if is_busy && enabled {
        let mut child = ui.new_child(
            egui::UiBuilder::new()
                .max_rect(Rect::from_center_size(rect.center(), Vec2::splat(icon_sz)))
                .layout(egui::Layout::centered_and_justified(
                    egui::Direction::LeftToRight,
                )),
        );
        child.add(egui::Spinner::new().size(icon_sz).color(fg));
    } else {
        let offset_x = if matches!(play_icon, Icon::Play) {
            1.0
        } else {
            0.0
        };
        let icon_rect = Rect::from_center_size(
            egui::pos2(rect.center().x + offset_x, rect.center().y),
            Vec2::splat(icon_sz),
        );
        play_icon.image(icon_sz, fg).paint_at(ui, icon_rect);
    }

    if enabled && hovered {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    if resp.has_focus() {
        ui.painter().circle_stroke(
            rect.center(),
            size * 0.5 + 3.0,
            Stroke::new(2.0_f32, pal.focus_ring()),
        );
    }
    resp.named(&format!("{hover} (Space)"))
}

/// 3 pt high rail inside a 20 pt hit target; thumb appears ONLY on hover, focus, or drag.
pub(crate) fn seek_rail(ui: &mut egui::Ui, pal: &Palette, rail: SeekRail<'_>) -> SeekOutcome {
    let SeekRail {
        id,
        value,
        max_value,
        width,
        active_color,
        enabled,
        step_amount,
        label,
    } = rail;
    let w = width.max(24.0);
    let (rect, _) = ui.allocate_exact_size(Vec2::new(w, 20.0), egui::Sense::hover());
    let sense = if enabled {
        egui::Sense::click_and_drag()
    } else {
        egui::Sense::hover()
    };
    let resp = ui.interact(rect, id, sense);
    let track = Rect::from_center_size(rect.center(), Vec2::new(rect.width(), 3.0));
    let track_bg = if pal.dark_mode {
        Color32::from_rgb(46, 46, 56)
    } else {
        Color32::from_rgb(212, 212, 220)
    };
    ui.painter()
        .rect_filled(track, CornerRadius::same(2), track_bg);

    let mut out = SeekOutcome::default();
    if !enabled || max_value <= 0.0 {
        resp.widget_info(|| egui::WidgetInfo::slider(false, value, label));
        return out;
    }

    let focused = resp.has_focus();
    let hovered = resp.hovered();
    let dragged = resp.dragged();
    out.hovered = hovered;

    let current_frac = (value / max_value).clamp(0.0, 1.0) as f32;
    let pointer_frac = resp
        .interact_pointer_pos()
        .filter(|_| dragged || resp.clicked() || resp.drag_stopped())
        .map(|p| ((p.x - track.left()) / track.width()).clamp(0.0, 1.0));
    let hover_frac = ui
        .input(|i| i.pointer.hover_pos())
        .filter(|_| hovered)
        .map(|p| ((p.x - track.left()) / track.width()).clamp(0.0, 1.0));
    let shown_frac = pointer_frac.unwrap_or(current_frac);
    out.preview_frac = hover_frac.or(pointer_frac);

    let fill_x = track.left() + track.width() * shown_frac;
    if fill_x > track.left() {
        ui.painter().rect_filled(
            Rect::from_min_max(track.min, Pos2::new(fill_x, track.max.y)),
            CornerRadius::same(2),
            active_color,
        );
    }

    if hovered || focused || dragged {
        let thumb_r = if dragged { 5.5 } else { 5.0 };
        ui.painter()
            .circle_filled(Pos2::new(fill_x, track.center().y), thumb_r, active_color);
        if hovered || dragged {
            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
        }
    }

    if focused {
        let (left, right, shift) = ui.input(|i| {
            (
                i.key_pressed(egui::Key::ArrowLeft),
                i.key_pressed(egui::Key::ArrowRight),
                i.modifiers.shift,
            )
        });
        let delta = if shift {
            step_amount * 0.2
        } else {
            step_amount
        };
        if left {
            let next = (value - delta).clamp(0.0, max_value);
            out.changed_to = Some(next);
            out.committed_to = Some(next);
        } else if right {
            let next = (value + delta).clamp(0.0, max_value);
            out.changed_to = Some(next);
            out.committed_to = Some(next);
        }
        ui.painter().rect_stroke(
            rect.shrink(1.0),
            CornerRadius::same(tokens::RADIUS_CONTROL),
            Stroke::new(2.0_f32, pal.focus_ring()),
            egui::StrokeKind::Inside,
        );
    }

    if let Some(frac) = pointer_frac {
        let target = f64::from(frac) * max_value;
        if dragged {
            out.changed_to = Some(target);
        }
        if resp.clicked() || resp.drag_stopped() {
            out.changed_to = Some(target);
            out.committed_to = Some(target);
        }
    }

    resp.widget_info(|| egui::WidgetInfo::slider(true, value, label));
    out
}

fn shift_tone(c: Color32, darken: bool, delta: u8) -> Color32 {
    let shift = |v: u8| {
        if darken {
            v.saturating_sub(delta)
        } else {
            v.saturating_add(delta)
        }
    };
    Color32::from_rgb(shift(c.r()), shift(c.g()), shift(c.b()))
}
