use std::path::PathBuf;

use eframe::egui::{self, RichText, ScrollArea};
use ytm_store::{LocalPlaylist, LocalTrack};

use crate::app::YtmGuiApp;
use crate::icons::{Icon, paint_icon};
use crate::local_state::{LocalSubView, group_by_album, group_by_artist, search_local_cached};
use crate::media_source::PlayableItem;
use crate::playback_ops::start_playing_item;
use crate::state::WorkerCmd;

/// Render the Local Library workspace (Tasks 28.1–28.4).
pub fn show(ui: &mut egui::Ui, app: &mut YtmGuiApp) {
    if !app.local_lib.loaded_once {
        app.local_lib.loaded_once = true;
        let _ = app.cmd_tx.send(WorkerCmd::LocalLoadIndex);
    }

    ui.horizontal_wrapped(|ui| {
        paint_icon(ui, Icon::Music, 16.0, ui.visuals().selection.stroke.color);
        ui.heading("Local Library");
        ui.separator();
        for (view, label) in [
            (LocalSubView::Songs, "Songs"),
            (LocalSubView::Albums, "Albums"),
            (LocalSubView::Artists, "Artists"),
            (LocalSubView::Playlists, "Playlists"),
        ] {
            if ui
                .selectable_label(app.local_lib.sub_view == view, label)
                .clicked()
            {
                app.local_lib.sub_view = view;
            }
        }
        ui.separator();
        ui.small(format!("{} tracks", app.local_lib.tracks.len()));
        if app.local_lib.scanning {
            ui.spinner();
        }
    });

    show_watched_folders_bar(ui, app);
    ui.separator();

    match app.local_lib.sub_view {
        LocalSubView::Songs => show_songs_view(ui, app),
        LocalSubView::Albums => show_albums_view(ui, app),
        LocalSubView::Artists => show_artists_view(ui, app),
        LocalSubView::Playlists => show_playlists_view(ui, app),
    }
}

fn show_watched_folders_bar(ui: &mut egui::Ui, app: &mut YtmGuiApp) {
    ui.horizontal_wrapped(|ui| {
        ui.add(
            egui::TextEdit::singleline(&mut app.local_lib.new_folder_input)
                .hint_text("Add watched folder path (e.g. /home/user/Music)...")
                .desired_width(260.0),
        );
        if ui.button("+ Add Folder").clicked() {
            let p = app.local_lib.new_folder_input.trim().to_string();
            if !p.is_empty() && !app.gui_config.watched_folders.contains(&p) {
                app.gui_config.watched_folders.push(p);
                app.local_lib.new_folder_input.clear();
                trigger_scan(app);
            }
        }
        if ui.button("Scan Now").clicked() {
            trigger_scan(app);
        }
        if let Some(rep) = &app.local_lib.last_report {
            ui.small(rep);
        }
    });
    if !app.gui_config.watched_folders.is_empty() {
        let mut remove_idx = None;
        ui.horizontal_wrapped(|ui| {
            ui.small("Watched:");
            for (idx, folder) in app.gui_config.watched_folders.iter().enumerate() {
                ui.label(RichText::new(folder).small().monospace());
                if ui.small_button("x").clicked() {
                    remove_idx = Some(idx);
                }
            }
        });
        if let Some(idx) = remove_idx {
            app.gui_config.watched_folders.remove(idx);
            trigger_scan(app);
        }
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

fn show_songs_view(ui: &mut egui::Ui, app: &mut YtmGuiApp) {
    ui.horizontal(|ui| {
        ui.add(
            egui::TextEdit::singleline(&mut app.local_lib.filter)
                .hint_text("Filter local songs by title, artist, or album...")
                .desired_width(280.0),
        );
    });
    ui.add_space(4.0);

    let all_tracks = std::sync::Arc::clone(&app.local_lib.tracks);
    let filtered = search_local_cached(&all_tracks, &app.local_lib.filter, all_tracks.len());
    if filtered.is_empty() {
        ui.label("No local tracks indexed yet. Add a watched folder or drop audio files here.");
        return;
    }

    let mut play_idx: Option<usize> = None;
    ScrollArea::vertical()
        .id_salt("local_songs_rows")
        .auto_shrink([false, false])
        .show_rows(ui, 30.0, filtered.len(), |ui, range| {
            for idx in range {
                let t = filtered[idx];
                ui.horizontal(|ui| {
                    if ui.small_button(">").clicked() {
                        play_idx = Some(idx);
                    }
                    ui.strong(&t.title);
                    ui.label(
                        RichText::new(format!("{} · {}", t.artist, t.album))
                            .small()
                            .color(ui.visuals().weak_text_color()),
                    );
                });
            }
        });

    if let Some(idx) = play_idx {
        let items: Vec<PlayableItem> = filtered
            .iter()
            .map(|t| PlayableItem::from_local_track(t))
            .collect();
        if let Some(cur) = app.play_queue.start_with_items(items, idx, 1).cloned() {
            start_playing_item(&cur, app);
        }
    }
}

fn show_albums_view(ui: &mut egui::Ui, app: &mut YtmGuiApp) {
    let all_tracks = std::sync::Arc::clone(&app.local_lib.tracks);
    let albums = group_by_album(&all_tracks);
    let mut play_list: Option<Vec<LocalTrack>> = None;
    ScrollArea::vertical()
        .id_salt("local_albums_scroll")
        .auto_shrink([false, false])
        .show(ui, |ui| {
            for ((album, artist), tracks) in &albums {
                ui.horizontal(|ui| {
                    if ui.small_button(">").clicked() {
                        play_list = Some(tracks.iter().map(|t| (*t).clone()).collect());
                    }
                    ui.strong(album);
                    ui.label(
                        RichText::new(format!("{artist} · {} tracks", tracks.len()))
                            .small()
                            .color(ui.visuals().weak_text_color()),
                    );
                });
            }
        });
    if let Some(list) = play_list {
        let items: Vec<PlayableItem> = list.iter().map(PlayableItem::from_local_track).collect();
        if let Some(cur) = app.play_queue.start_with_items(items, 0, 1).cloned() {
            start_playing_item(&cur, app);
        }
    }
}

fn show_artists_view(ui: &mut egui::Ui, app: &mut YtmGuiApp) {
    let all_tracks = std::sync::Arc::clone(&app.local_lib.tracks);
    let artists = group_by_artist(&all_tracks);
    let mut play_list: Option<Vec<LocalTrack>> = None;
    ScrollArea::vertical()
        .id_salt("local_artists_scroll")
        .auto_shrink([false, false])
        .show(ui, |ui| {
            for (artist, tracks) in &artists {
                ui.horizontal(|ui| {
                    if ui.small_button(">").clicked() {
                        play_list = Some(tracks.iter().map(|t| (*t).clone()).collect());
                    }
                    ui.strong(artist);
                    ui.label(
                        RichText::new(format!("{} tracks", tracks.len()))
                            .small()
                            .color(ui.visuals().weak_text_color()),
                    );
                });
            }
        });
    if let Some(list) = play_list {
        let items: Vec<PlayableItem> = list.iter().map(PlayableItem::from_local_track).collect();
        if let Some(cur) = app.play_queue.start_with_items(items, 0, 1).cloned() {
            start_playing_item(&cur, app);
        }
    }
}

fn show_playlists_view(ui: &mut egui::Ui, app: &mut YtmGuiApp) {
    ui.horizontal_wrapped(|ui| {
        ui.add(
            egui::TextEdit::singleline(&mut app.local_lib.new_playlist_name)
                .hint_text("New local playlist name...")
                .desired_width(200.0),
        );
        if ui.button("Save Filtered Songs as Playlist").clicked() {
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

    let playlists = app.local_lib.playlists.clone();
    for pl in &playlists {
        ui.horizontal(|ui| {
            ui.strong(&pl.name);
            ui.small(format!("({} tracks)", pl.track_paths.len()));
            if ui.small_button("Play").clicked() {
                let items: Vec<PlayableItem> = pl
                    .track_paths
                    .iter()
                    .map(|p| PlayableItem::from_local_path(std::path::Path::new(p)))
                    .collect();
                if let Some(cur) = app.play_queue.start_with_items(items, 0, 1).cloned() {
                    start_playing_item(&cur, app);
                }
            }
            if ui.small_button("Export M3U8").clicked() {
                let out = app.local_lib.export_path.trim();
                if !out.is_empty() {
                    let _ = app.cmd_tx.send(WorkerCmd::LocalExportPlaylistM3u8 {
                        path: PathBuf::from(out),
                        track_paths: pl.track_paths.clone(),
                    });
                }
            }
        });
    }
}
