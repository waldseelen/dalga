//! Local Library workspace (V2): calm header, folder management inside a panel (or directly
//! shown as a helpful empty state when empty), quiet tabs, monochrome controls, and V4 rows.

use std::path::PathBuf;

use eframe::egui::{self, FontId, RichText};

use crate::app::YtmGuiApp;
use crate::i18n::{Key, ResolvedLang, tr, txt};
use crate::icons::Icon;
use crate::local_state::LocalSubView;
use crate::state::WorkerCmd;
use crate::theme::Palette;
use crate::tokens;
use crate::views::buttons;
use crate::views::layout_helpers::centered_container;
use crate::views::local_library_detail::LocalDetail;
use crate::views::local_library_tables::{
    show_albums_view, show_artists_view, show_favorites_view, show_songs_view,
};

#[path = "local_library_folders.rs"]
mod folders;
#[path = "local_library_panels.rs"]
mod panels;
use folders::show_folders_panel;
use panels::show_playlists_view;

fn folders_open_id() -> egui::Id {
    egui::Id::new("local_folders_panel_open")
}

/// Render the Local Library workspace inside a centred `CONTENT_MAX_PAGE` column.
pub fn show(ui: &mut egui::Ui, app: &mut YtmGuiApp) {
    if !app.local_lib.loaded_once {
        app.local_lib.loaded_once = true;
        let _ = app.cmd_tx.send(WorkerCmd::LocalLoadIndex);
    }

    let lang = app.lang();
    let pal = app.theme_state.palette;
    let is_empty = app.local_lib.tracks.is_empty();
    let mut folders_open = ui
        .ctx()
        .data(|d| d.get_temp::<bool>(folders_open_id()))
        .unwrap_or(false);

    centered_container(ui, tokens::CONTENT_MAX_PAGE, |ui| {
        show_header(ui, &pal, lang, is_empty, &mut folders_open, app);
        ui.ctx()
            .data_mut(|d| d.insert_temp(folders_open_id(), folders_open));

        if is_empty {
            show_folders_panel(ui, &pal, lang, true, app);
            return;
        }

        if folders_open {
            show_folders_panel(ui, &pal, lang, false, app);
        }

        show_tabs(ui, &pal, lang, app);

        match app.local_lib.sub_view {
            LocalSubView::Songs => show_songs_view(ui, lang, app),
            LocalSubView::Albums => show_albums_view(ui, lang, app),
            LocalSubView::Artists => show_artists_view(ui, lang, app),
            LocalSubView::Playlists => show_playlists_view(ui, &pal, lang, app),
            LocalSubView::Favorites => show_favorites_view(ui, lang, app),
        }
    });
}

fn show_header(
    ui: &mut egui::Ui,
    pal: &Palette,
    lang: ResolvedLang,
    is_empty: bool,
    folders_open: &mut bool,
    app: &mut YtmGuiApp,
) {
    ui.horizontal(|ui| {
        ui.add(
            egui::Label::new(
                RichText::new(tr(lang, Key::LocalLibrary))
                    .font(FontId::new(
                        tokens::FONT_PAGE_TITLE,
                        crate::fonts::semibold_family(),
                    ))
                    .color(pal.text_primary),
            )
            .truncate(),
        );
        if !is_empty {
            ui.add_space(tokens::SPACE_SM);
            ui.label(
                RichText::new(format!(
                    "{} {}",
                    app.local_lib.tracks.len(),
                    tr(lang, Key::LocalTracksSuffix)
                ))
                .font(FontId::proportional(tokens::FONT_SMALL))
                .color(pal.text_muted),
            );
        }
        if app.local_lib.scanning {
            ui.spinner();
        }
        if !is_empty {
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.spacing_mut().item_spacing.x = tokens::GAP_BUTTONS;
                let resp = buttons::icon_button(
                    ui,
                    pal,
                    Icon::More,
                    txt(lang, "Diğer", "More"),
                    false,
                    true,
                );
                let popup_id = ui.make_persistent_id("local_header_more");
                if resp.clicked() {
                    ui.memory_mut(|m| m.toggle_popup(popup_id));
                }
                egui::popup_below_widget(
                    ui,
                    popup_id,
                    &resp,
                    egui::PopupCloseBehavior::CloseOnClickOutside,
                    |ui| {
                        ui.set_min_width(170.0);
                        if ui.button(tr(lang, Key::LocalScanNow)).clicked() {
                            trigger_scan(app);
                            ui.memory_mut(|m| m.close_popup());
                        }
                        let folder_lbl = if *folders_open {
                            txt(lang, "Klasörleri gizle", "Hide folders")
                        } else {
                            txt(lang, "Klasörleri yönet", "Manage folders")
                        };
                        if ui.button(folder_lbl).clicked() {
                            *folders_open = !*folders_open;
                            ui.memory_mut(|m| m.close_popup());
                        }
                    },
                );
                if buttons::secondary(ui, pal, None, txt(lang, "Klasörler", "Folders"), true)
                    .clicked()
                {
                    *folders_open = !*folders_open;
                }
            });
        }
    });
    ui.add_space(tokens::SPACE_SM);
}

fn show_tabs(ui: &mut egui::Ui, pal: &Palette, lang: ResolvedLang, app: &mut YtmGuiApp) {
    egui::ScrollArea::horizontal()
        .id_salt("local_tabs_scroll")
        .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysHidden)
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = tokens::SPACE_XS;
                for (view, key) in [
                    (LocalSubView::Songs, Key::LocalSongs),
                    (LocalSubView::Albums, Key::LocalAlbums),
                    (LocalSubView::Artists, Key::LocalArtists),
                    (LocalSubView::Playlists, Key::LocalPlaylists),
                    (LocalSubView::Favorites, Key::LocalFavorites),
                ] {
                    let label = tr(lang, key);
                    if crate::studio_menu::neutral_tab_button(
                        ui,
                        pal,
                        label,
                        app.local_lib.sub_view == view,
                        label,
                    )
                    .clicked()
                    {
                        app.local_lib.sub_view = view;
                        LocalDetail::clear(ui.ctx());
                    }
                }
            });
        });
    ui.add_space(tokens::SPACE_XS);
    ui.separator();
    ui.add_space(tokens::SPACE_MD);
}

pub(super) fn trigger_scan(app: &mut YtmGuiApp) {
    app.local_lib.scanning = true;
    let folders: Vec<PathBuf> = app
        .gui_config
        .watched_folders
        .iter()
        .map(PathBuf::from)
        .collect();
    let _ = app.cmd_tx.send(WorkerCmd::LocalScanFolders(folders));
}
