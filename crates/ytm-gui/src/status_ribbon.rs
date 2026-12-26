use eframe::egui::{self, Color32};

use crate::contracts::{StatusMessage, StatusPriority};
use crate::i18n::{Key, ResolvedLang, tr};
use crate::icons::{Icon, icon_button, paint_icon};
use crate::state::GuiTab;
use crate::status_bus::StatusBus;
use crate::sync_queue::SyncQueue;
use crate::system_status::{Level, StatusLine, SystemStatus};
use crate::theme::Palette;

/// How long an overflowing text rests at each end, and how often it is shown before it stays put.
const TICKER_REST_SECS: f32 = 1.5;
const TICKER_PASSES: f32 = 2.0;

/// Offset of an overflowing message `elapsed_secs` after it appeared, or `None` once it rests for
/// good. It starts readable, slides left until its end shows, and starts over; after two passes it
/// stops, so a message that stays up does not keep the app drawing.
#[must_use]
pub fn scroll_offset(
    elapsed_secs: f32,
    text_width: f32,
    viewport_width: f32,
    speed_px_per_sec: f32,
    reduced_motion: bool,
) -> Option<f32> {
    let hidden = text_width - viewport_width;
    if reduced_motion || hidden <= 0.0 || speed_px_per_sec <= 0.0 {
        return None;
    }
    let slide = hidden / speed_px_per_sec;
    let pass = slide + 2.0 * TICKER_REST_SECS;
    let elapsed = elapsed_secs.max(0.0);
    if elapsed >= pass * TICKER_PASSES {
        return None;
    }
    let moved = (elapsed % pass - TICKER_REST_SECS).clamp(0.0, slide);
    Some(-moved * speed_px_per_sec)
}

/// Actions requested from the Status Ribbon or its 50-message history popup.
#[derive(Debug, Default)]
pub struct RibbonOutcome {
    pub dismiss_id: Option<u64>,
    pub undo_entry_id: Option<u64>,
    pub open_sync: bool,
}

/// Remembers across frames that the popup is open, so its lines are only built then.
#[must_use]
pub(crate) fn popup_open(ctx: &egui::Context) -> bool {
    ctx.data(|d| d.get_temp(egui::Id::new(POPUP_OPEN_KEY)))
        .unwrap_or(false)
}

const POPUP_OPEN_KEY: &str = "dalga_status_popup_open";

/// Timing & motion configuration for Status Ribbon rendering.
#[derive(Debug, Clone, Copy)]
pub struct RibbonTiming {
    pub now_ms: u64,
    pub ticker_speed: f32,
    pub reduced_motion: bool,
}

/// Render the clickable right-side Status Ribbon ticker + last-50 history popup.
#[allow(clippy::too_many_arguments)]
pub(crate) fn show_status_ribbon(
    ui: &mut egui::Ui,
    bus: &mut StatusBus,
    palette: &Palette,
    lang: ResolvedLang,
    timing: RibbonTiming,
    system: &SystemStatus,
    compact: bool,
    sync_queue: &mut SyncQueue,
    active_tab: &mut GuiTab,
) {
    let RibbonTiming {
        now_ms,
        ticker_speed,
        reduced_motion,
    } = timing;
    bus.prune_expired(now_ms);
    let current = bus.current(now_ms).cloned();
    let popup_id = ui.make_persistent_id("dalga_status_history_popup");
    #[cfg(feature = "screenshot-harness")]
    if std::env::var_os("DALGA_PREVIEW_STATUS").is_some() {
        ui.memory_mut(|m| m.open_popup(popup_id));
    }
    let mut outcome = RibbonOutcome::default();

    let (icon, color, text) = match &current {
        Some(msg) => (
            priority_icon(msg),
            priority_color(msg, palette),
            msg.text.as_str(),
        ),
        None => match &system.activity {
            Some(line) => (
                level_icon(line.level),
                level_color(line.level, palette),
                line.text.as_ref(),
            ),
            None => (Icon::Bell, palette.text_muted, tr(lang, Key::RibbonEmpty)),
        },
    };
    let counted;
    let text = match &current {
        Some(msg) if msg.repeats > 0 => {
            counted = format!("{text} (×{})", msg.repeats + 1);
            counted.as_str()
        }
        _ => text,
    };

    let width = if compact {
        26.0
    } else {
        230.0_f32.min(ui.available_width().max(110.0))
    };
    let (rect, resp) = ui.allocate_exact_size(egui::vec2(width, 22.0), egui::Sense::click());
    let bg = if resp.hovered() {
        palette.bg_hover
    } else {
        palette.bg_elevated
    };
    resp.widget_info(|| {
        let label = format!("{}: {text}", tr(lang, Key::StatusTitle));
        egui::WidgetInfo::labeled(egui::WidgetType::Button, true, label)
    });
    let border = if resp.has_focus() {
        palette.accent_primary
    } else {
        palette.border_subtle
    };
    ui.painter().rect(
        rect,
        4.0,
        bg,
        egui::Stroke::new(1.0_f32, border),
        egui::StrokeKind::Inside,
    );

    let icon_rect = egui::Rect::from_min_size(
        egui::pos2(rect.left() + 6.0, rect.center().y - 6.5),
        egui::vec2(13.0, 13.0),
    );
    icon.image(13.0, color).paint_at(ui, icon_rect);

    if !compact {
        let text_clip = egui::Rect::from_min_max(
            egui::pos2(icon_rect.right() + 6.0, rect.top() + 2.0),
            egui::pos2(rect.right() - 6.0, rect.bottom() - 2.0),
        );
        let font = egui::FontId::proportional(12.0);
        let galley = ui.painter().layout_no_wrap(text.to_string(), font, color);
        let shown_secs = current.as_ref().map_or(0.0, |m| {
            now_ms.saturating_sub(m.created_at_ms) as f32 / 1000.0
        });
        let window_active = ui
            .ctx()
            .input(|i| i.viewport().minimized != Some(true) && i.viewport().focused != Some(false));
        let offset = scroll_offset(
            shown_secs,
            galley.size().x,
            text_clip.width().max(1.0),
            ticker_speed,
            reduced_motion,
        )
        .filter(|_| current.is_some() && window_active);
        let y_pos = text_clip.center().y - galley.size().y * 0.5;
        ui.painter().with_clip_rect(text_clip).galley(
            egui::pos2(text_clip.left() + offset.unwrap_or(0.0), y_pos),
            galley,
            color,
        );
        if offset.is_some() {
            ui.ctx()
                .request_repaint_after(std::time::Duration::from_millis(33));
        }
    }

    if resp
        .clone()
        .on_hover_text(format!("{text}\n{}", tr(lang, Key::StatusOpenHint)))
        .clicked()
    {
        ui.memory_mut(|m| m.toggle_popup(popup_id));
    }

    if let Some(msg) = &current
        && msg.sticky
        && icon_button(ui, Icon::Close, 12.0, true, tr(lang, Key::RibbonDismiss)).clicked()
    {
        outcome.dismiss_id = Some(msg.id);
    }

    egui::popup_below_widget(
        ui,
        popup_id,
        &resp,
        egui::PopupCloseBehavior::CloseOnClickOutside,
        |ui| {
            ui.set_min_width(340.0);
            ui.set_max_height(460.0);
            show_system_lines(ui, lang, palette, &system.lines);
            ui.separator();
            ui.strong(tr(lang, Key::RibbonHistoryTitle));
            ui.separator();
            if let Some(msg) = &current {
                ui.horizontal(|ui| {
                    if let Some(eid) = msg.undo_entry_id
                        && ui.small_button(tr(lang, Key::RibbonUndo)).clicked()
                    {
                        outcome.undo_entry_id = Some(eid);
                    }
                    if msg.offer_sync_link
                        && *active_tab != GuiTab::Sync
                        && ui.small_button(tr(lang, Key::RibbonOpenSync)).clicked()
                    {
                        outcome.open_sync = true;
                    }
                    if ui.small_button(tr(lang, Key::RibbonDismiss)).clicked() {
                        outcome.dismiss_id = Some(msg.id);
                    }
                    if bus.active_count() > 1 && ui.small_button("Clear All").clicked() {
                        bus.clear_active();
                    }
                });
                ui.separator();
            }
            egui::ScrollArea::vertical().show(ui, |ui| {
                if bus.history().is_empty() {
                    ui.weak(tr(lang, Key::RibbonEmpty));
                } else {
                    for item in bus.history().iter().rev() {
                        let col = priority_color(item, palette);
                        ui.horizontal(|ui| {
                            paint_icon(ui, priority_icon(item), 12.0, col);
                            ui.weak(age_label(now_ms.saturating_sub(item.created_at_ms)));
                            let repeats = if item.repeats > 0 {
                                format!(" (×{})", item.repeats + 1)
                            } else {
                                String::new()
                            };
                            ui.colored_label(col, format!("{}{repeats}", item.text));
                        });
                    }
                }
            });
        },
    );

    let open = ui.memory(|m| m.is_popup_open(popup_id));
    if open != popup_open(ui.ctx()) {
        ui.data_mut(|d| d.insert_temp(egui::Id::new(POPUP_OPEN_KEY), open));
        ui.ctx().request_repaint();
    }

    if let Some(id) = outcome.dismiss_id {
        bus.dismiss(id);
    }
    if let Some(eid) = outcome.undo_entry_id {
        sync_queue.remove_entry(eid);
        bus.push_info(true, "Undid last staged action.", now_ms);
    }
    if outcome.open_sync {
        *active_tab = GuiTab::Sync;
    }
}

/// One row per part of the app: icon, name, state. The icon differs per level, not only its colour.
fn show_system_lines(ui: &mut egui::Ui, lang: ResolvedLang, pal: &Palette, lines: &[StatusLine]) {
    ui.strong(tr(lang, Key::StatusTitle));
    egui::Grid::new("dalga_system_status")
        .num_columns(2)
        .spacing([12.0, 3.0])
        .show(ui, |ui| {
            for line in lines {
                let color = level_color(line.level, pal);
                ui.horizontal(|ui| {
                    paint_icon(ui, level_icon(line.level), 12.0, color);
                    ui.colored_label(pal.text_muted, tr(lang, line.area));
                });
                ui.add(
                    egui::Label::new(egui::RichText::new(line.text.as_ref()).color(color))
                        .truncate(),
                );
                ui.end_row();
            }
        });
}

/// Coarse age of a message, such as `12s`, `4m` or `2h`.
fn age_label(age_ms: u64) -> String {
    match age_ms / 1000 {
        s @ 0..=59 => format!("{s}s"),
        s @ 60..=3599 => format!("{}m", s / 60),
        s => format!("{}h", s / 3600),
    }
}

const fn level_icon(level: Level) -> Icon {
    match level {
        Level::Quiet => Icon::Minus,
        Level::Ok => Icon::Check,
        Level::Busy => Icon::Refresh,
        Level::Warn => Icon::Warn,
        Level::Error => Icon::Close,
    }
}

const fn level_color(level: Level, pal: &Palette) -> Color32 {
    match level {
        Level::Quiet => pal.text_muted,
        Level::Ok => pal.status_ok,
        Level::Busy => pal.text_primary,
        Level::Warn => pal.status_warn,
        Level::Error => pal.status_err,
    }
}

const fn priority_icon(msg: &StatusMessage) -> Icon {
    if msg.is_error || matches!(msg.priority, StatusPriority::ErrorWarning) {
        Icon::Warn
    } else if matches!(msg.priority, StatusPriority::ActionResult) {
        Icon::Check
    } else {
        Icon::Bell
    }
}

const fn priority_color(msg: &StatusMessage, pal: &Palette) -> Color32 {
    if msg.is_error {
        pal.status_err
    } else {
        match msg.priority {
            StatusPriority::ErrorWarning => pal.status_warn,
            StatusPriority::ActionResult => pal.status_ok,
            StatusPriority::ContextualHint | StatusPriority::Greeting => pal.text_muted,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_long_message_starts_readable_scrolls_twice_then_rests() {
        let at = |secs| scroll_offset(secs, 400.0, 200.0, 50.0, false);
        assert_eq!(at(0.0), Some(0.0));
        assert_eq!(at(1.0), Some(0.0));
        assert_eq!(at(3.5), Some(-100.0));
        assert_eq!(at(6.0), Some(-200.0));
        assert_eq!(at(7.5), Some(0.0));
        assert_eq!(at(14.5), None);
    }

    #[test]
    fn text_that_fits_and_reduced_motion_never_scroll() {
        assert_eq!(scroll_offset(2.0, 100.0, 200.0, 50.0, false), None);
        assert_eq!(scroll_offset(2.0, 400.0, 200.0, 50.0, true), None);
    }
}
