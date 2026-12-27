//! First-run mode picker: calm neutral 2×2 card grid that fits narrow viewports.

use eframe::egui::{self, CornerRadius, RichText, Stroke, StrokeKind, Vec2};

use crate::app::YtmGuiApp;
use crate::i18n::{Key, ResolvedLang, tr};
use crate::icons::{Icon, paint_icon};
use crate::state::{AppMode, AsyncState, WorkerCmd};
use crate::theme::Palette;
use crate::tokens;
use crate::views::buttons;
use crate::views::tool_frame::title_font;

/// Shown whenever `gui_config.app_mode` is `None`; picking a card persists the choice and
/// switches to the mode's initial tab. Escape closes the dialog only when a mode already
/// exists (re-opened from Settings), so first run always ends with a choice.
pub fn show(ctx: &egui::Context, app: &mut YtmGuiApp) {
    if !app.mode_picker_open {
        return;
    }
    let lang = app.lang();
    let pal = app.theme_state.palette;
    let current = app.gui_config.app_mode;
    let mut picked: Option<AppMode> = None;
    let mut close = false;
    let max_w = (ctx.screen_rect().width() - 32.0).clamp(260.0, 480.0);
    let cols = if max_w >= 420.0 { 2 } else { 1 };
    let card_w = if cols == 2 {
        (max_w - tokens::SPACE_LG) * 0.5
    } else {
        max_w
    };
    let card_size = Vec2::new(card_w, 104.0);

    egui::Window::new("dalga_mode_picker")
        .title_bar(false)
        .resizable(false)
        .collapsible(false)
        .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
        .frame(
            egui::Frame::window(&ctx.style())
                .fill(pal.bg_floating)
                .stroke(Stroke::new(1.0_f32, pal.border_subtle))
                .inner_margin(egui::Margin::symmetric(
                    tokens::SPACE_2XL as i8,
                    tokens::SPACE_XL as i8,
                ))
                .corner_radius(CornerRadius::same(tokens::RADIUS_OVERLAY)),
        )
        .show(ctx, |ui| {
            ui.set_width(max_w);
            ui.add(
                egui::Label::new(
                    RichText::new(tr(lang, Key::ModePickerTitle))
                        .font(title_font(tokens::FONT_SECTION, ui))
                        .color(pal.text_primary),
                )
                .wrap(),
            );
            ui.add_space(tokens::SPACE_XS);
            ui.add(
                egui::Label::new(
                    RichText::new(tr(lang, Key::ModePickerBody))
                        .small()
                        .color(pal.text_muted),
                )
                .wrap(),
            );
            ui.add_space(tokens::SPACE_LG);
            egui::Grid::new("mode_picker_grid")
                .num_columns(cols)
                .spacing([tokens::SPACE_LG, tokens::SPACE_LG])
                .show(ui, |ui| {
                    for (idx, mode) in AppMode::ALL.iter().enumerate() {
                        if mode_card(ui, lang, &pal, *mode, current == Some(*mode), card_size)
                            .clicked()
                        {
                            picked = Some(*mode);
                        }
                        if cols == 1 || idx % 2 == 1 {
                            ui.end_row();
                        }
                    }
                });
            if current.is_some() {
                ui.add_space(tokens::SPACE_MD);
                if ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
                    close = true;
                }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if buttons::quiet(ui, &pal, None, tr(lang, Key::ModePickerClose), true)
                        .clicked()
                    {
                        close = true;
                    }
                });
            }
        });

    if let Some(mode) = picked {
        app.gui_config.app_mode = Some(mode);
        app.active_tab = mode.tab();
        app.mode_picker_open = false;
        let _ = app
            .cmd_tx
            .send(WorkerCmd::UpdateGuiConfig(app.gui_config.clone()));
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
    pal: &Palette,
    mode: AppMode,
    selected: bool,
    size: Vec2,
) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(size, egui::Sense::click());
    let hovered = resp.hovered();
    let fill = if selected {
        pal.selection_bg
    } else if hovered {
        pal.bg_hover
    } else {
        pal.bg_elevated
    };
    let stroke = if selected {
        Stroke::new(1.5_f32, pal.selection_border)
    } else {
        Stroke::new(1.0_f32, pal.border_subtle)
    };
    ui.painter().rect(
        rect,
        CornerRadius::same(tokens::RADIUS_CARD),
        fill,
        stroke,
        StrokeKind::Inside,
    );

    let (icon, title, desc) = labels(lang, mode);
    ui.scope_builder(
        egui::UiBuilder::new()
            .max_rect(rect.shrink(tokens::SPACE_LG))
            .layout(egui::Layout::top_down(egui::Align::Min)),
        |ui| {
            ui.horizontal(|ui| {
                paint_icon(
                    ui,
                    icon,
                    tokens::ICON_MD,
                    if selected {
                        pal.text_primary
                    } else {
                        pal.text_muted
                    },
                );
                ui.add_space(tokens::SPACE_XS);
                ui.add(
                    egui::Label::new(
                        RichText::new(title)
                            .font(egui::FontId::new(
                                tokens::FONT_BODY,
                                crate::fonts::semibold_family(),
                            ))
                            .color(pal.text_primary),
                    )
                    .truncate(),
                );
            });
            ui.add_space(tokens::SPACE_SM);
            ui.set_max_width(size.x - tokens::SPACE_LG * 2.0);
            ui.add(
                egui::Label::new(RichText::new(desc).small().color(pal.text_muted))
                    .wrap()
                    .selectable(false),
            );
        },
    );
    if hovered {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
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
