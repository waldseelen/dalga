use eframe::egui::{self, Color32, RichText, Stroke, StrokeKind, Vec2};

use crate::app::YtmGuiApp;
use crate::i18n::{Key, ResolvedLang, tr};
use crate::icons::{Icon, paint_icon};
use crate::state::{AppMode, AsyncState, WorkerCmd};

const CARD: Vec2 = Vec2::new(228.0, 108.0);

/// First-run mode picker: four cards, Watch & Download disabled until Phase 5.6.
///
/// Shown whenever `gui_config.app_mode` is `None`; picking a card persists the choice and
/// switches to the mode's initial tab. Escape closes the dialog only when a mode already
/// exists (re-opened from Settings), so first run always ends with a choice.
pub fn show(ctx: &egui::Context, app: &mut YtmGuiApp) {
    if !app.mode_picker_open {
        return;
    }
    let lang = app.lang();
    let current = app.gui_config.app_mode;
    let mut picked: Option<AppMode> = None;
    let mut close = false;

    egui::Window::new("dalga_mode_picker")
        .title_bar(false)
        .resizable(false)
        .collapsible(false)
        .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
        .frame(
            egui::Frame::window(&ctx.style())
                .inner_margin(egui::Margin::symmetric(20, 18))
                .corner_radius(12.0),
        )
        .show(ctx, |ui| {
            ui.set_width(468.0);
            ui.label(RichText::new(tr(lang, Key::ModePickerTitle)).heading());
            ui.add_space(2.0);
            ui.label(
                RichText::new(tr(lang, Key::ModePickerBody))
                    .small()
                    .color(ui.visuals().weak_text_color()),
            );
            ui.add_space(14.0);
            egui::Grid::new("mode_picker_grid")
                .num_columns(2)
                .spacing([12.0, 12.0])
                .show(ui, |ui| {
                    for (idx, mode) in AppMode::ALL.iter().enumerate() {
                        let enabled = *mode != AppMode::WatchDownload;
                        if mode_card(ui, lang, *mode, enabled, current == Some(*mode)).clicked()
                            && enabled
                        {
                            picked = Some(*mode);
                        }
                        if idx % 2 == 1 {
                            ui.end_row();
                        }
                    }
                });
            if current.is_some()
                && (ctx.input(|i| i.key_pressed(egui::Key::Escape))
                    || ui
                        .with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            ui.small_button(tr(lang, Key::ModePickerClose)).clicked()
                        })
                        .inner)
            {
                close = true;
            }
        });

    if let Some(mode) = picked {
        app.gui_config.app_mode = Some(mode);
        app.active_tab = mode.tab();
        app.mode_picker_open = false;
        let _ = app
            .cmd_tx
            .send(WorkerCmd::UpdateGuiConfig(app.gui_config.clone()));
        // Switching to a YouTube mode after a Radio/Local start needs a session load;
        // bootstrap already ran and skipped it.
        if mode.yt_enabled() && matches!(app.session, AsyncState::Idle) {
            let _ = app.cmd_tx.send(WorkerCmd::Bootstrap);
        }
    } else if close {
        app.mode_picker_open = false;
    }
}

fn mode_card(
    ui: &mut egui::Ui,
    lang: ResolvedLang,
    mode: AppMode,
    enabled: bool,
    selected: bool,
) -> egui::Response {
    let sense = if enabled {
        egui::Sense::click()
    } else {
        egui::Sense::hover()
    };
    let (rect, resp) = ui.allocate_exact_size(CARD, sense);
    let hovered = enabled && resp.hovered();
    let accent = ui.visuals().selection.stroke.color;
    let fill = if hovered {
        ui.visuals().widgets.hovered.bg_fill
    } else {
        ui.visuals().extreme_bg_color
    };
    let stroke = if selected {
        Stroke::new(1.5_f32, accent)
    } else if hovered {
        Stroke::new(1.0_f32, accent)
    } else {
        Stroke::new(1.0_f32, ui.visuals().widgets.noninteractive.bg_stroke.color)
    };
    ui.painter()
        .rect(rect, 10.0, fill, stroke, StrokeKind::Inside);

    let (icon, title, desc) = labels(lang, mode);
    let text_color = if enabled {
        ui.visuals().text_color()
    } else {
        ui.visuals().weak_text_color()
    };
    let icon_color = if enabled {
        accent
    } else {
        Color32::from_gray(110)
    };
    ui.scope_builder(
        egui::UiBuilder::new()
            .max_rect(rect.shrink(14.0))
            .layout(egui::Layout::top_down(egui::Align::Min)),
        |ui| {
            ui.horizontal(|ui| {
                paint_icon(ui, icon, 16.0, icon_color);
                ui.add_space(2.0);
                ui.label(RichText::new(title).strong().color(text_color));
                if !enabled {
                    ui.add_space(4.0);
                    ui.label(
                        RichText::new(tr(lang, Key::ModeComingNext))
                            .small()
                            .color(icon_color),
                    );
                }
            });
            ui.add_space(6.0);
            ui.set_max_width(CARD.x - 28.0);
            ui.add(
                egui::Label::new(RichText::new(desc).small().color(text_color))
                    .wrap()
                    .selectable(false),
            );
        },
    );
    resp
}

fn labels(lang: ResolvedLang, mode: AppMode) -> (Icon, &'static str, &'static str) {
    match mode {
        AppMode::Radio => (
            Icon::Radio,
            tr(lang, Key::ModeRadio),
            tr(lang, Key::ModeRadioDesc),
        ),
        AppMode::LocalMusic => (
            Icon::Music,
            tr(lang, Key::ModeLocal),
            tr(lang, Key::ModeLocalDesc),
        ),
        AppMode::YouTubeMusic => (
            Icon::Sparkles,
            tr(lang, Key::ModeYt),
            tr(lang, Key::ModeYtDesc),
        ),
        AppMode::WatchDownload => (
            Icon::Activity,
            tr(lang, Key::ModeWatch),
            tr(lang, Key::ModeWatchDesc),
        ),
    }
}
