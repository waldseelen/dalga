//! Status history popup, system-lines grid, and icon/color mapping for `status_ribbon`.

use eframe::egui::{self, Color32};

use crate::contracts::{StatusMessage, StatusPriority};
use crate::i18n::{Key, ResolvedLang, tr, txt};
use crate::icons::{Icon, paint_icon};
use crate::status_bus::StatusBus;
use crate::status_ribbon::RibbonOutcome;
use crate::system_status::{Level, StatusLine, SystemStatus};
use crate::theme::Palette;

pub(crate) struct PopupCtx<'a> {
    pub popup_id: egui::Id,
    pub anchor: &'a egui::Response,
    pub bus: &'a mut StatusBus,
    pub palette: &'a Palette,
    pub lang: ResolvedLang,
    pub system: &'a SystemStatus,
    pub current: Option<&'a StatusMessage>,
    pub now_ms: u64,
    pub outcome: &'a mut RibbonOutcome,
}

pub(crate) fn show_popup(ui: &mut egui::Ui, ctx: PopupCtx<'_>) {
    let PopupCtx {
        popup_id,
        anchor,
        bus,
        palette,
        lang,
        system,
        current,
        now_ms,
        outcome,
    } = ctx;
    egui::popup_below_widget(
        ui,
        popup_id,
        anchor,
        egui::PopupCloseBehavior::CloseOnClickOutside,
        |ui| {
            ui.set_min_width(340.0);
            ui.set_max_height(460.0);
            show_system_lines(ui, lang, palette, &system.lines);
            ui.separator();
            ui.strong(tr(lang, Key::RibbonHistoryTitle));
            ui.separator();
            if let Some(msg) = current {
                ui.horizontal(|ui| {
                    if let Some(eid) = msg.undo_entry_id
                        && ui.small_button(tr(lang, Key::RibbonUndo)).clicked()
                    {
                        outcome.undo_entry_id = Some(eid);
                    }
                    if msg.offer_sync_link
                        && ui.small_button(txt(lang, "İncele", "Review")).clicked()
                    {
                        outcome.open_review = true;
                    }
                    if ui.small_button(tr(lang, Key::RibbonDismiss)).clicked() {
                        outcome.dismiss_id = Some(msg.id);
                    }
                    if bus.active_count() > 1
                        && ui
                            .small_button(txt(lang, "Tümünü temizle", "Clear all"))
                            .clicked()
                    {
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
}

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

fn age_label(age_ms: u64) -> String {
    match age_ms / 1000 {
        s @ 0..=59 => format!("{s}s"),
        s @ 60..=3599 => format!("{}m", s / 60),
        s => format!("{}h", s / 3600),
    }
}

pub(crate) const fn level_icon(level: Level) -> Icon {
    match level {
        Level::Quiet => Icon::Minus,
        Level::Ok => Icon::Check,
        Level::Busy => Icon::Refresh,
        Level::Warn => Icon::Warn,
        Level::Error => Icon::Close,
    }
}

pub(crate) const fn level_color(level: Level, pal: &Palette) -> Color32 {
    match level {
        Level::Quiet => pal.text_muted,
        Level::Ok => pal.status_ok,
        Level::Busy => pal.text_primary,
        Level::Warn => pal.status_warn,
        Level::Error => pal.status_err,
    }
}

pub(crate) const fn priority_icon(msg: &StatusMessage) -> Icon {
    if msg.is_error || matches!(msg.priority, StatusPriority::ErrorWarning) {
        Icon::Warn
    } else if matches!(msg.priority, StatusPriority::ActionResult) {
        Icon::Check
    } else {
        Icon::Bell
    }
}

pub(crate) const fn priority_color(msg: &StatusMessage, pal: &Palette) -> Color32 {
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
