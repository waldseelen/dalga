//! Status surface in the top bar: silent icon when healthy, text only for errors,
//! running work, and short confirmations (with inline Undo / Review for staged edits).

use eframe::egui;

use crate::contracts::{StatusMessage, StatusPriority};
use crate::i18n::{Key, ResolvedLang, tr, txt};
use crate::icons::Icon;
use crate::status_bus::StatusBus;
use crate::status_ribbon_popup::{
    PopupCtx, level_color, level_icon, priority_color, priority_icon, show_popup,
};
use crate::sync_queue::SyncQueue;
use crate::system_status::{Level, StatusLine, SystemStatus};
use crate::theme::Palette;
use crate::tokens;
use crate::views::buttons;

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

/// Actions requested from the Status surface or its 50-message history popup.
#[derive(Debug, Default)]
pub struct RibbonOutcome {
    pub dismiss_id: Option<u64>,
    pub undo_entry_id: Option<u64>,
    pub open_review: bool,
}

/// Remembers across frames that the popup is open, so its lines are only built then.
#[must_use]
pub(crate) fn popup_open(ctx: &egui::Context) -> bool {
    ctx.data(|d| d.get_temp(egui::Id::new(POPUP_OPEN_KEY)))
        .unwrap_or(false)
}

const POPUP_OPEN_KEY: &str = "dalga_status_popup_open";

/// Timing & motion configuration for Status surface rendering.
#[derive(Debug, Clone, Copy)]
pub struct RibbonTiming {
    pub now_ms: u64,
    pub ticker_speed: f32,
    pub reduced_motion: bool,
}

/// Context struct for `show_status_ribbon` (avoids long parameter lists).
pub(crate) struct StatusRibbonCtx<'a> {
    pub bus: &'a mut StatusBus,
    pub palette: &'a Palette,
    pub lang: ResolvedLang,
    pub timing: RibbonTiming,
    pub system: &'a SystemStatus,
    pub compact: bool,
    pub sync_queue: &'a mut SyncQueue,
    pub sync_drawer_open: &'a mut bool,
}

/// True when the status surface should display text beside its icon (errors, running work,
/// or short action confirmations — never greetings or idle healthy state).
#[must_use]
pub(crate) fn should_show_text(
    current: Option<&StatusMessage>,
    activity: Option<&StatusLine>,
) -> bool {
    match current {
        Some(msg) => {
            msg.is_error
                || matches!(
                    msg.priority,
                    StatusPriority::ErrorWarning | StatusPriority::ActionResult
                )
        }
        None => activity.is_some_and(|line| line.level == Level::Busy || line.level >= Level::Warn),
    }
}

/// Render the calm top-bar status control + last-50 history popup.
pub(crate) fn show_status_ribbon(ui: &mut egui::Ui, ctx: StatusRibbonCtx<'_>) {
    let StatusRibbonCtx {
        bus,
        palette,
        lang,
        timing,
        system,
        compact,
        sync_queue,
        sync_drawer_open,
    } = ctx;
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

    let show_text = !compact && should_show_text(current.as_ref(), system.activity.as_ref());
    let (icon, color, text) = match &current {
        Some(msg) if should_show_text(Some(msg), None) => (
            priority_icon(msg),
            priority_color(msg, palette),
            msg.text.as_str(),
        ),
        _ => match &system.activity {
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
        Some(msg) if show_text && msg.repeats > 0 => {
            counted = format!("{text} (×{})", msg.repeats + 1);
            counted.as_str()
        }
        _ => text,
    };

    let has_inline_review = show_text && current.as_ref().is_some_and(|m| m.offer_sync_link);
    let inline_undo = if show_text {
        current.as_ref().and_then(|m| m.undo_entry_id)
    } else {
        None
    };

    let resp = if show_text {
        // Right-to-left parent: optional inline Review / Undo sit beside the message pill.
        if has_inline_review
            && ui.available_width() > 220.0
            && buttons::quiet(ui, palette, None, txt(lang, "İncele", "Review"), true).clicked()
        {
            outcome.open_review = true;
        }
        if let Some(eid) = inline_undo
            && ui.available_width() > 170.0
            && buttons::quiet(ui, palette, None, tr(lang, Key::RibbonUndo), true).clicked()
        {
            outcome.undo_entry_id = Some(eid);
        }
        let width = 200.0_f32.min(ui.available_width().max(84.0));
        let (rect, resp) = ui.allocate_exact_size(
            egui::vec2(width, tokens::CONTROL_H - 4.0),
            egui::Sense::click(),
        );
        let bg = if resp.hovered() {
            palette.bg_hover
        } else {
            palette.bg_elevated
        };
        let border = if resp.has_focus() {
            palette.selection_border
        } else {
            palette.border_subtle
        };
        ui.painter().rect(
            rect,
            egui::CornerRadius::same(tokens::RADIUS_CONTROL),
            bg,
            egui::Stroke::new(1.0_f32, border),
            egui::StrokeKind::Inside,
        );
        let icon_rect = egui::Rect::from_center_size(
            egui::pos2(rect.left() + 12.0, rect.center().y),
            egui::vec2(tokens::ICON_SM, tokens::ICON_SM),
        );
        icon.image(tokens::ICON_SM, color).paint_at(ui, icon_rect);
        let text_clip = egui::Rect::from_min_max(
            egui::pos2(icon_rect.right() + 6.0, rect.top() + 2.0),
            egui::pos2(rect.right() - 6.0, rect.bottom() - 2.0),
        );
        let font = egui::FontId::proportional(tokens::FONT_SMALL);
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
        resp
    } else {
        // Healthy & idle: quiet frameless 32×32 icon button.
        let r = buttons::icon_button(ui, palette, icon, tr(lang, Key::StatusTitle), false, true);
        if color != palette.text_muted
            && should_show_text(current.as_ref(), system.activity.as_ref())
        {
            // Small status dot on the icon when compact mode hides the text of an error/busy state.
            let dot_pos = egui::pos2(r.rect.right() - 7.0, r.rect.top() + 7.0);
            ui.painter().circle_filled(dot_pos, 3.0, color);
        }
        r
    };

    resp.widget_info(|| {
        let label = format!("{}: {text}", tr(lang, Key::StatusTitle));
        egui::WidgetInfo::labeled(egui::WidgetType::Button, true, label)
    });
    if resp
        .clone()
        .on_hover_text(format!("{text}\n{}", tr(lang, Key::StatusOpenHint)))
        .clicked()
    {
        ui.memory_mut(|m| m.toggle_popup(popup_id));
    }

    show_popup(
        ui,
        PopupCtx {
            popup_id,
            anchor: &resp,
            bus,
            palette,
            lang,
            system,
            current: current.as_ref(),
            now_ms,
            outcome: &mut outcome,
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
        bus.push_info(
            true,
            txt(
                lang,
                "Son bekleyen değişiklik geri alındı.",
                "Undid last staged action.",
            ),
            now_ms,
        );
    }
    if outcome.open_review {
        *sync_drawer_open = true;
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

    #[test]
    fn healthy_idle_status_is_silent_and_errors_or_work_show_text() {
        assert!(!should_show_text(None, None));
        let greeting = StatusMessage {
            id: 1,
            priority: StatusPriority::Greeting,
            category: crate::contracts::StatusCategory::General,
            text: "Hello".into(),
            is_error: false,
            sticky: false,
            ttl_ms: None,
            created_at_ms: 0,
            undo_entry_id: None,
            offer_sync_link: false,
            repeats: 0,
        };
        assert!(!should_show_text(Some(&greeting), None));
        let ok_action = StatusMessage {
            priority: StatusPriority::ActionResult,
            ..greeting.clone()
        };
        assert!(should_show_text(Some(&ok_action), None));
        let err = StatusMessage {
            is_error: true,
            priority: StatusPriority::ErrorWarning,
            ..greeting
        };
        assert!(should_show_text(Some(&err), None));
        let busy = StatusLine {
            area: Key::StatusLibrary,
            level: Level::Busy,
            text: "Loading".into(),
        };
        assert!(should_show_text(None, Some(&busy)));
        let quiet = StatusLine {
            level: Level::Ok,
            ..busy
        };
        assert!(!should_show_text(None, Some(&quiet)));
    }
}
