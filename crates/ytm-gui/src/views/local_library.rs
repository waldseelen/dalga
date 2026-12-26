use std::path::PathBuf;

use eframe::egui::{self, RichText};
use ytm_store::LocalPlaylist;

use crate::app::YtmGuiApp;
use crate::i18n::{Key, ResolvedLang, tr};
use crate::icons::{Icon, paint_icon};
use crate::local_state::{LocalSubView, search_local_cached};
use crate::play_origin::ListOrigin;
use crate::state::WorkerCmd;
use crate::tokens;
use crate::views::local_library_detail::{LocalDetail, show_detail};
use crate::views::local_library_tables::{
    show_albums_view, show_artists_view, show_favorites_view, show_songs_view,
};

/// Render the Local Library workspace (Tasks 28.1–28.4) as a full-width single-rail view
/// with horizontal segmented sub-tabs (eliminating the redundant double sidebar).
pub fn show(ui: &mut egui::Ui, app: &mut YtmGuiApp) {
    if !app.local_lib.loaded_once {
        app.local_lib.loaded_once = true;
        let _ = app.cmd_tx.send(WorkerCmd::LocalLoadIndex);
    }

    let lang = app.lang();
    let pal = app.theme_state.palette;

    // Unified top bar: title + segmented tabs + track count + folder actions.
    ui.horizontal_wrapped(|ui| {
        paint_icon(ui, Icon::Music, 16.0, pal.accent_primary);
        ui.heading(tr(lang, Key::LocalLibrary));
        ui.separator();

        for (view, key) in [
            (LocalSubView::Songs, Key::LocalSongs),
            (LocalSubView::Albums, Key::LocalAlbums),
            (LocalSubView::Artists, Key::LocalArtists),
            (LocalSubView::Playlists, Key::LocalPlaylists),
            (LocalSubView::Favorites, Key::LocalFavorites),
        ] {
            if ui
                .selectable_label(app.local_lib.sub_view == view, tr(lang, key))
                .clicked()
            {
                app.local_lib.sub_view = view;
                LocalDetail::clear(ui.ctx());
            }
        }

        ui.separator();
        let count = RichText::new(format!(
            "{} {}",
            app.local_lib.tracks.len(),
            tr(lang, Key::LocalTracksSuffix)
        ));
        ui.add(egui::Label::new(count.small().color(pal.text_muted)).extend());
        if app.local_lib.scanning {
            ui.spinner();
        }

        // Right-aligned actions in a short remainder would draw over the tabs.
        if ui.available_size_before_wrap().x < 400.0 {
            ui.end_row();
        }
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if ui.button(tr(lang, Key::LocalScanNow)).clicked() {
                trigger_scan(app);
            }
            if ui
                .add(
                    egui::Button::new(
                        RichText::new(tr(lang, Key::LocalAddFolderBtn))
                            .color(pal.accent_text)
                            .strong(),
                    )
                    .fill(pal.accent_primary),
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
            ui.add(
                egui::TextEdit::singleline(&mut app.local_lib.new_folder_input)
                    .hint_text(tr(lang, Key::LocalAddFolderHint))
                    .desired_width(180.0),
            );
        });
    });

    show_watched_folders_strip(ui, lang, app);
    ui.separator();

    match app.local_lib.sub_view {
        LocalSubView::Songs => show_songs_view(ui, lang, app),
        LocalSubView::Albums => show_albums_view(ui, lang, app),
        LocalSubView::Artists => show_artists_view(ui, lang, app),
        LocalSubView::Playlists => show_playlists_view(ui, lang, app),
        LocalSubView::Favorites => show_favorites_view(ui, lang, app),
    }
}

fn show_watched_folders_strip(ui: &mut egui::Ui, lang: ResolvedLang, app: &mut YtmGuiApp) {
    let pal = app.theme_state.palette;
    if app.gui_config.watched_folders.is_empty() && app.local_lib.last_report.is_none() {
        return;
    }
    let mut remove_idx = None;
    ui.horizontal_wrapped(|ui| {
        if !app.gui_config.watched_folders.is_empty() {
            ui.label(
                RichText::new(tr(lang, Key::LocalWatchedLabel))
                    .small()
                    .color(pal.text_muted),
            );
            for (idx, folder) in app.gui_config.watched_folders.iter().enumerate() {
                ui.label(RichText::new(folder).small());
                if ui.small_button("x").clicked() {
                    remove_idx = Some(idx);
                }
            }
        }
        if let Some(rep) = &app.local_lib.last_report {
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.label(RichText::new(rep).small().color(pal.text_muted));
            });
        }
    });
    if let Some(idx) = remove_idx {
        app.gui_config.watched_folders.remove(idx);
        trigger_scan(app);
    }
}

fn trigger_scan(app: &mut YtmGuiApp) {
    app.local_lib.scanning = true;
    let folders: Vec<PathBuf> = app
        .gui_config
        .watched_folders
        .iter()
        .map(PathBuf::from)
        .collect();
    let _ = app.cmd_tx.send(WorkerCmd::LocalScanFolders(folders));
}

fn show_playlists_view(ui: &mut egui::Ui, lang: ResolvedLang, app: &mut YtmGuiApp) {
    let pal = app.theme_state.palette;
    if let Some(target) = app.reveal.target.as_ref()
        && let ListOrigin::LocalPlaylist { id } = &target.list
        && !target.awaiting_load
        && let Some(pl) = app.local_lib.playlists.iter().find(|p| &p.id == id)
    {
        LocalDetail::open(
            ui.ctx(),
            LocalDetail::Playlist {
                id: pl.id.clone(),
                name: pl.name.clone(),
            },
        );
    }

    if let Some(LocalDetail::Playlist { id, name }) = LocalDetail::load(ui.ctx())
        && let Some(pl) = app.local_lib.playlists.iter().find(|p| p.id == id)
    {
        let tracks: Vec<ytm_store::LocalTrack> = pl
            .track_paths
            .iter()
            .map(|p| {
                app.local_lib
                    .tracks
                    .iter()
                    .find(|t| &t.path == p)
                    .cloned()
                    .unwrap_or_else(|| ytm_store::LocalTrack {
                        path: p.clone(),
                        mtime: 0,
                        title: std::path::Path::new(p)
                            .file_stem()
                            .and_then(|s| s.to_str())
                            .unwrap_or(p)
                            .to_string(),
                        artist: String::new(),
                        album: String::new(),
                        duration_sec: None,
                        track_number: None,
                        cover_path: None,
                    })
            })
            .collect();
        show_detail(
            ui,
            lang,
            &pal,
            &LocalDetail::Playlist { id, name },
            &tracks,
            app,
        );
        return;
    }

    ui.horizontal_wrapped(|ui| {
        ui.add(
            egui::TextEdit::singleline(&mut app.local_lib.new_playlist_name)
                .hint_text(tr(lang, Key::LocalNewPlaylistHint))
                .desired_width(200.0),
        );
        if ui.button(tr(lang, Key::LocalSavePlaylistBtn)).clicked() {
            let name = app.local_lib.new_playlist_name.trim().to_string();
            if !name.is_empty() {
                let all_tracks = std::sync::Arc::clone(&app.local_lib.tracks);
                let paths: Vec<String> =
                    search_local_cached(&all_tracks, &app.local_lib.filter, all_tracks.len())
                        .into_iter()
                        .map(|t| t.path.clone())
                        .collect();
                let pl = LocalPlaylist {
                    id: format!("local-{}", chrono::Utc::now().timestamp_millis()),
                    name,
                    track_paths: paths,
                };
                app.local_lib.new_playlist_name.clear();
                let _ = app.cmd_tx.send(WorkerCmd::LocalSavePlaylist(pl));
            }
        }
        ui.add(
            egui::TextEdit::singleline(&mut app.local_lib.export_path)
                .hint_text("/path/to/local.m3u8")
                .desired_width(180.0),
        );
    });
    ui.add_space(6.0);

    let suffix = tr(lang, Key::LocalTracksSuffix);
    let mut open_pl: Option<(String, String)> = None;
    let mut export_req: Option<(PathBuf, Vec<String>)> = None;
    egui::ScrollArea::vertical()
        .id_salt("local_playlists_list")
        .auto_shrink([false, false])
        .show(ui, |ui| {
            for pl in &app.local_lib.playlists {
                ui.horizontal(|ui| {
                    let title = ui.add(
                        egui::Label::new(
                            RichText::new(&pl.name)
                                .font(egui::FontId::new(
                                    tokens::FONT_BODY,
                                    crate::fonts::semibold_family(),
                                ))
                                .color(pal.text_primary),
                        )
                        .sense(egui::Sense::click()),
                    );
                    if title.hovered() {
                        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                    }
                    if title.clicked() {
                        open_pl = Some((pl.id.clone(), pl.name.clone()));
                    }
                    ui.label(
                        RichText::new(format!("({} {suffix})", pl.track_paths.len()))
                            .small()
                            .color(pal.text_muted),
                    );
                    if ui.small_button(tr(lang, Key::LocalExportM3u8)).clicked() {
                        let out = app.local_lib.export_path.trim();
                        if !out.is_empty() {
                            export_req = Some((PathBuf::from(out), pl.track_paths.clone()));
                        }
                    }
                });
            }
            ui.add_space(tokens::PLAYER_CLEARANCE);
        });
    if let Some((id, name)) = open_pl {
        LocalDetail::open(ui.ctx(), LocalDetail::Playlist { id, name });
    }
    if let Some((path, track_paths)) = export_req {
        let _ = app
            .cmd_tx
            .send(WorkerCmd::LocalExportPlaylistM3u8 { path, track_paths });
    }
}
