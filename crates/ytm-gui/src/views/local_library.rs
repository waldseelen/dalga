use std::path::PathBuf;

use eframe::egui::{self, RichText, ScrollArea};
use egui_extras::{Size, StripBuilder};
use ytm_store::{LocalPlaylist, LocalTrack};

use crate::app::YtmGuiApp;
use crate::i18n::{Key, ResolvedLang, tr};
use crate::icons::{Icon, paint_icon};
use crate::local_state::{LocalSubView, group_by_album, group_by_artist, search_local_cached};
use crate::media_source::PlayableItem;
use crate::playback_ops::start_playing_item;
use crate::state::WorkerCmd;

/// Render the Local Library workspace (Tasks 28.1–28.4) as a two-pane layout (H-D9).
pub fn show(ui: &mut egui::Ui, app: &mut YtmGuiApp) {
    if !app.local_lib.loaded_once {
        app.local_lib.loaded_once = true;
        let _ = app.cmd_tx.send(WorkerCmd::LocalLoadIndex);
    }

    let lang = app.lang();
    let narrow = ui.available_width() < 700.0;
    let mut picked: Option<LocalSubView> = None;
    if narrow {
        show_selector(ui, lang, app, &mut picked);
        ui.separator();
        show_body(ui, app);
    } else {
        StripBuilder::new(ui)
            .size(Size::exact(176.0))
            .size(Size::remainder())
            .horizontal(|mut strip| {
                strip.cell(|ui| show_selector(ui, lang, app, &mut picked));
                strip.cell(|ui| show_body(ui, app));
            });
    }
    if let Some(view) = picked {
        app.local_lib.sub_view = view;
    }
}

/// Left rail: sub-view selector + track count (flags/labels only).
fn show_selector(
    ui: &mut egui::Ui,
    lang: ResolvedLang,
    app: &YtmGuiApp,
    picked: &mut Option<LocalSubView>,
) {
    ScrollArea::vertical()
        .id_salt("local_selector")
        .auto_shrink([false, false])
        .show(ui, |ui| {
            paint_icon(ui, Icon::Music, 16.0, ui.visuals().selection.stroke.color);
            ui.heading(tr(lang, Key::LocalLibrary));
            ui.add_space(4.0);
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
                    *picked = Some(view);
                }
            }
            ui.add_space(8.0);
            ui.small(format!(
                "{} {}",
                app.local_lib.tracks.len(),
                tr(lang, Key::LocalTracksSuffix)
            ));
            if app.local_lib.scanning {
                ui.spinner();
            }
        });
}

/// Right pane: watched-folders bar + the active sub-view content.
fn show_body(ui: &mut egui::Ui, app: &mut YtmGuiApp) {
    let lang = app.lang();
    show_watched_folders_bar(ui, lang, app);
    ui.separator();
    match app.local_lib.sub_view {
        LocalSubView::Songs => show_songs_view(ui, lang, app),
        LocalSubView::Albums => show_albums_view(ui, lang, app),
        LocalSubView::Artists => show_artists_view(ui, lang, app),
        LocalSubView::Playlists => show_playlists_view(ui, lang, app),
        LocalSubView::Favorites => show_favorites_view(ui, lang, app),
    }
}

fn show_watched_folders_bar(ui: &mut egui::Ui, lang: ResolvedLang, app: &mut YtmGuiApp) {
    ui.horizontal_wrapped(|ui| {
        ui.add(
            egui::TextEdit::singleline(&mut app.local_lib.new_folder_input)
                .hint_text(tr(lang, Key::LocalAddFolderHint))
                .desired_width(260.0),
        );
        if ui.button(tr(lang, Key::LocalAddFolderBtn)).clicked() {
            let p = app.local_lib.new_folder_input.trim().to_string();
            if p.is_empty() {
                let _ = app.cmd_tx.send(WorkerCmd::LocalPickFolder);
            } else if !app.gui_config.watched_folders.contains(&p) {
                app.gui_config.watched_folders.push(p);
                app.local_lib.new_folder_input.clear();
                trigger_scan(app);
            }
        }
        if ui.button(tr(lang, Key::LocalScanNow)).clicked() {
            trigger_scan(app);
        }
        if let Some(rep) = &app.local_lib.last_report {
            ui.small(rep);
        }
    });
    if !app.gui_config.watched_folders.is_empty() {
        let mut remove_idx = None;
        ui.horizontal_wrapped(|ui| {
            ui.small(tr(lang, Key::LocalWatchedLabel));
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

fn show_songs_view(ui: &mut egui::Ui, lang: ResolvedLang, app: &mut YtmGuiApp) {
    ui.horizontal(|ui| {
        ui.add(
            egui::TextEdit::singleline(&mut app.local_lib.filter)
                .hint_text(tr(lang, Key::LocalFilterHint))
                .desired_width(280.0),
        );
    });
    ui.add_space(4.0);

    let all_tracks = std::sync::Arc::clone(&app.local_lib.tracks);
    let filtered = search_local_cached(&all_tracks, &app.local_lib.filter, all_tracks.len());
    if filtered.is_empty() {
        ui.label(tr(lang, Key::LocalNoTracks));
        return;
    }

    let mut play_idx: Option<usize> = None;
    let mut fav_toggle: Option<String> = None;
    let favorite_ids = &app.favorite_ids;
    const SONG_ROW_H: f32 = 28.0;
    ScrollArea::vertical()
        .id_salt("local_songs_rows")
        .auto_shrink([false, false])
        .max_height(ui.available_height())
        .show_rows(ui, SONG_ROW_H, filtered.len(), |ui, range| {
            ui.spacing_mut().item_spacing.y = 0.0;
            for idx in range {
                let t = filtered[idx];
                ui.allocate_ui_with_layout(
                    egui::vec2(ui.available_width(), SONG_ROW_H),
                    egui::Layout::left_to_right(egui::Align::Center),
                    |ui| {
                        if ui.small_button(">").clicked() {
                            play_idx = Some(idx);
                        }
                        let fav = favorite_ids.contains(&format!("file:{}", t.path));
                        let color = if fav {
                            egui::Color32::from_rgb(235, 85, 115)
                        } else {
                            ui.visuals().weak_text_color()
                        };
                        if ui
                            .add(egui::Button::image(Icon::Heart.image(13.0, color)))
                            .clicked()
                        {
                            fav_toggle = Some(t.path.clone());
                        }
                        ui.add(egui::Label::new(RichText::new(&t.title).strong()).truncate());
                        ui.add(
                            egui::Label::new(
                                RichText::new(format!("{} · {}", t.artist, t.album))
                                    .small()
                                    .color(ui.visuals().weak_text_color()),
                            )
                            .truncate(),
                        );
                    },
                );
            }
        });

    if let Some(path) = fav_toggle {
        let _ = app.cmd_tx.send(WorkerCmd::LocalToggleFavorite { path });
    }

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

fn show_favorites_view(ui: &mut egui::Ui, lang: ResolvedLang, app: &mut YtmGuiApp) {
    let all_tracks = std::sync::Arc::clone(&app.local_lib.tracks);
    let favorites: Vec<&LocalTrack> = all_tracks
        .iter()
        .filter(|t| app.favorite_ids.contains(&format!("file:{}", t.path)))
        .collect();
    if favorites.is_empty() {
        ui.label(tr(lang, Key::LocalNoFavorites));
        return;
    }

    let mut play_list: Option<Vec<LocalTrack>> = None;
    const FAV_ROW_H: f32 = 28.0;
    ScrollArea::vertical()
        .id_salt("local_favorites_rows")
        .auto_shrink([false, false])
        .max_height(ui.available_height())
        .show_rows(ui, FAV_ROW_H, favorites.len(), |ui, range| {
            ui.spacing_mut().item_spacing.y = 0.0;
            for idx in range {
                let t = favorites[idx];
                ui.allocate_ui_with_layout(
                    egui::vec2(ui.available_width(), FAV_ROW_H),
                    egui::Layout::left_to_right(egui::Align::Center),
                    |ui| {
                        if ui.small_button(">").clicked() {
                            play_list = Some(vec![t.clone()]);
                        }
                        ui.add(egui::Label::new(RichText::new(&t.title).strong()).truncate());
                        ui.add(
                            egui::Label::new(
                                RichText::new(format!("{} · {}", t.artist, t.album))
                                    .small()
                                    .color(ui.visuals().weak_text_color()),
                            )
                            .truncate(),
                        );
                    },
                );
            }
        });

    if let Some(list) = play_list {
        let items: Vec<PlayableItem> = list.iter().map(PlayableItem::from_local_track).collect();
        if let Some(cur) = app.play_queue.start_with_items(items, 0, 1).cloned() {
            start_playing_item(&cur, app);
        }
    }
}

fn show_albums_view(ui: &mut egui::Ui, lang: ResolvedLang, app: &mut YtmGuiApp) {
    let all_tracks = std::sync::Arc::clone(&app.local_lib.tracks);
    let albums = group_by_album(&all_tracks);
    let rows: Vec<_> = albums.into_iter().collect();
    let suffix = tr(lang, Key::LocalTracksSuffix);
    let mut play_list: Option<Vec<LocalTrack>> = None;
    const GROUP_ROW_H: f32 = 28.0;
    ScrollArea::vertical()
        .id_salt("local_albums_scroll")
        .auto_shrink([false, false])
        .max_height(ui.available_height())
        .show_rows(ui, GROUP_ROW_H, rows.len(), |ui, range| {
            ui.spacing_mut().item_spacing.y = 0.0;
            for idx in range {
                let ((album, artist), tracks) = &rows[idx];
                ui.allocate_ui_with_layout(
                    egui::vec2(ui.available_width(), GROUP_ROW_H),
                    egui::Layout::left_to_right(egui::Align::Center),
                    |ui| {
                        if ui.small_button(">").clicked() {
                            play_list = Some(tracks.iter().map(|t| (*t).clone()).collect());
                        }
                        ui.add(egui::Label::new(RichText::new(album).strong()).truncate());
                        ui.add(
                            egui::Label::new(
                                RichText::new(format!("{artist} · {} {suffix}", tracks.len()))
                                    .small()
                                    .color(ui.visuals().weak_text_color()),
                            )
                            .truncate(),
                        );
                    },
                );
            }
        });
    if let Some(list) = play_list {
        let items: Vec<PlayableItem> = list.iter().map(PlayableItem::from_local_track).collect();
        if let Some(cur) = app.play_queue.start_with_items(items, 0, 1).cloned() {
            start_playing_item(&cur, app);
        }
    }
}

fn show_artists_view(ui: &mut egui::Ui, lang: ResolvedLang, app: &mut YtmGuiApp) {
    let all_tracks = std::sync::Arc::clone(&app.local_lib.tracks);
    let artists = group_by_artist(&all_tracks);
    let rows: Vec<_> = artists.into_iter().collect();
    let suffix = tr(lang, Key::LocalTracksSuffix);
    let mut play_list: Option<Vec<LocalTrack>> = None;
    const GROUP_ROW_H: f32 = 28.0;
    ScrollArea::vertical()
        .id_salt("local_artists_scroll")
        .auto_shrink([false, false])
        .max_height(ui.available_height())
        .show_rows(ui, GROUP_ROW_H, rows.len(), |ui, range| {
            ui.spacing_mut().item_spacing.y = 0.0;
            for idx in range {
                let (artist, tracks) = &rows[idx];
                ui.allocate_ui_with_layout(
                    egui::vec2(ui.available_width(), GROUP_ROW_H),
                    egui::Layout::left_to_right(egui::Align::Center),
                    |ui| {
                        if ui.small_button(">").clicked() {
                            play_list = Some(tracks.iter().map(|t| (*t).clone()).collect());
                        }
                        ui.add(egui::Label::new(RichText::new(artist).strong()).truncate());
                        ui.add(
                            egui::Label::new(
                                RichText::new(format!("{} {suffix}", tracks.len()))
                                    .small()
                                    .color(ui.visuals().weak_text_color()),
                            )
                            .truncate(),
                        );
                    },
                );
            }
        });
    if let Some(list) = play_list {
        let items: Vec<PlayableItem> = list.iter().map(PlayableItem::from_local_track).collect();
        if let Some(cur) = app.play_queue.start_with_items(items, 0, 1).cloned() {
            start_playing_item(&cur, app);
        }
    }
}

fn show_playlists_view(ui: &mut egui::Ui, lang: ResolvedLang, app: &mut YtmGuiApp) {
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
    let mut play_paths: Option<Vec<String>> = None;
    let mut export_req: Option<(PathBuf, Vec<String>)> = None;
    for pl in &app.local_lib.playlists {
        ui.horizontal(|ui| {
            ui.strong(&pl.name);
            ui.small(format!("({} {suffix})", pl.track_paths.len()));
            if ui.small_button(tr(lang, Key::PlayerPlay)).clicked() {
                play_paths = Some(pl.track_paths.clone());
            }
            if ui.small_button(tr(lang, Key::LocalExportM3u8)).clicked() {
                let out = app.local_lib.export_path.trim();
                if !out.is_empty() {
                    export_req = Some((PathBuf::from(out), pl.track_paths.clone()));
                }
            }
        });
    }
    if let Some(paths) = play_paths {
        let items: Vec<PlayableItem> = paths
            .iter()
            .map(|p| PlayableItem::from_local_path(std::path::Path::new(p)))
            .collect();
        if let Some(cur) = app.play_queue.start_with_items(items, 0, 1).cloned() {
            start_playing_item(&cur, app);
        }
    }
    if let Some((path, track_paths)) = export_req {
        let _ = app
            .cmd_tx
            .send(WorkerCmd::LocalExportPlaylistM3u8 { path, track_paths });
    }
}
