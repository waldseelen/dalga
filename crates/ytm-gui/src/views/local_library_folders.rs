//! Folder management panel (also used as the empty state) for Local Library (V2).

use eframe::egui::{self, CornerRadius, FontId, Margin, RichText};

use crate::app::YtmGuiApp;
use crate::i18n::{Key, ResolvedLang, tr, txt};
use crate::icons::Icon;
use crate::state::WorkerCmd;
use crate::theme::Palette;
use crate::tokens;
use crate::views::buttons;

use super::trigger_scan;

pub(super) fn show_folders_panel(
    ui: &mut egui::Ui,
    pal: &Palette,
    lang: ResolvedLang,
    empty_state: bool,
    app: &mut YtmGuiApp,
) {
    egui::Frame::NONE
        .fill(pal.bg_elevated)
        .corner_radius(CornerRadius::same(tokens::RADIUS_CARD))
        .inner_margin(Margin::symmetric(
            tokens::SPACE_XL as i8,
            tokens::SPACE_LG as i8,
        ))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            if empty_state {
                ui.label(
                    RichText::new(txt(
                        lang,
                        "Yerel kitaplığınız henüz boş.",
                        "Your local library is empty.",
                    ))
                    .font(FontId::new(
                        tokens::FONT_SECTION,
                        crate::fonts::semibold_family(),
                    ))
                    .color(pal.text_primary),
                );
                ui.add_space(tokens::SPACE_XS);
                ui.label(
                    RichText::new(txt(
                        lang,
                        "Müzik dosyalarınızı taramak için bir klasör ekleyin.",
                        "Add a folder to scan your music files.",
                    ))
                    .font(FontId::proportional(tokens::FONT_SMALL))
                    .color(pal.text_muted),
                );
                ui.add_space(tokens::SPACE_MD);
            }

            let margin = Margin {
                left: 8,
                right: 8,
                top: 4,
                bottom: 4,
            };
            let field_w = (ui.available_width() - margin.sum().x).clamp(120.0, 420.0);
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = egui::vec2(tokens::GAP_BUTTONS, tokens::SPACE_SM);
                // Row height of the tallest control, so shorter ones are centred beside it.
                ui.spacing_mut().interact_size.y = tokens::PRIMARY_BTN_H;
                ui.add(
                    egui::TextEdit::singleline(&mut app.local_lib.new_folder_input)
                        .hint_text(tr(lang, Key::LocalAddFolderHint))
                        .margin(margin)
                        .desired_width(field_w.min((ui.available_width() - 24.0).max(120.0))),
                );
                if buttons::primary(
                    ui,
                    pal,
                    Some(Icon::Plus),
                    tr(lang, Key::LocalAddFolderBtn).trim_start_matches("+ "),
                    true,
                )
                .clicked()
                {
                    let p = app.local_lib.new_folder_input.trim().to_string();
                    if p.is_empty() {
                        let _ = app.cmd_tx.send(WorkerCmd::LocalPickFolder);
                    } else if !app.gui_config.watched_folders.contains(&p) {
                        app.gui_config.watched_folders.push(p);
                        app.local_lib.new_folder_input.clear();
                        trigger_scan(app);
                    }
                }
                if buttons::secondary(
                    ui,
                    pal,
                    Some(Icon::Refresh),
                    tr(lang, Key::LocalScanNow),
                    !app.gui_config.watched_folders.is_empty() && !app.local_lib.scanning,
                )
                .clicked()
                {
                    trigger_scan(app);
                }
            });

            let mut remove_idx = None;
            if !app.gui_config.watched_folders.is_empty() {
                ui.add_space(tokens::SPACE_MD);
                ui.label(
                    RichText::new(tr(lang, Key::LocalWatchedLabel))
                        .font(FontId::proportional(tokens::FONT_CAPTION))
                        .color(pal.text_muted),
                );
                ui.add_space(tokens::SPACE_XS);
                egui::ScrollArea::vertical()
                    .id_salt("local_watched_folders_scroll")
                    .max_height(110.0)
                    .show(ui, |ui| {
                        for (idx, folder) in app.gui_config.watched_folders.iter().enumerate() {
                            ui.horizontal(|ui| {
                                ui.add(
                                    egui::Label::new(
                                        RichText::new(folder)
                                            .font(FontId::proportional(tokens::FONT_SMALL))
                                            .color(pal.text_primary),
                                    )
                                    .truncate(),
                                );
                                if buttons::icon_button(
                                    ui,
                                    pal,
                                    Icon::Close,
                                    txt(lang, "Klasörü kaldır", "Remove folder"),
                                    false,
                                    true,
                                )
                                .clicked()
                                {
                                    remove_idx = Some(idx);
                                }
                            });
                        }
                    });
            }
            if let Some(idx) = remove_idx {
                app.gui_config.watched_folders.remove(idx);
                trigger_scan(app);
            }
            if let Some(rep) = &app.local_lib.last_report {
                ui.add_space(tokens::SPACE_SM);
                ui.label(
                    RichText::new(rep)
                        .font(FontId::proportional(tokens::FONT_SMALL))
                        .color(pal.text_muted),
                );
            }
        });
    ui.add_space(tokens::SPACE_MD);
}
