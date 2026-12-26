//! Full-width virtualized 4-column tables for Local Library (`Songs`, `Favorites`, `Albums`, `Artists`).

use eframe::egui::{self, RichText, ScrollArea};
use ytm_store::LocalTrack;

use crate::app::YtmGuiApp;
use crate::i18n::{Key, ResolvedLang, tr};
use crate::icons::{Icon, Named, icon_button};
use crate::local_state::{AlbumRow, ArtistRow, favorite_tracks, play_local_items as play_from};
use crate::media_source::PlayableItem;
use crate::play_intent::{
    ClickIntent, click_intent, is_current_file, is_current_group, row_activated,
};
use crate::play_origin::ListOrigin;
use crate::state::WorkerCmd;
use crate::theme::Palette;
use crate::views::layout_helpers::paint_list_row_chrome;

const ROW_H: f32 = 30.0;

pub(crate) fn show_songs_view(ui: &mut egui::Ui, lang: ResolvedLang, app: &mut YtmGuiApp) {
    let pal = app.theme_state.palette;
    ui.horizontal(|ui| {
        ui.add(
            egui::TextEdit::singleline(&mut app.local_lib.filter)
                .hint_text(tr(lang, Key::LocalFilterHint))
                .desired_width(300.0),
        );
    });
    ui.add_space(6.0);

    let all_tracks = std::sync::Arc::clone(&app.local_lib.tracks);
    let filtered = app
        .local_lib
        .song_rows
        .rows(&all_tracks, &app.local_lib.filter);
    if filtered.is_empty() {
        ui.label(RichText::new(tr(lang, Key::LocalNoTracks)).color(pal.text_muted));
        return;
    }

    let playing_id = app.play_queue.current_track().map(|t| t.source.stable_id());
    render_track_table_header(ui, &pal);

    let mut play_idx: Option<usize> = None;
    let mut fav_toggle: Option<String> = None;
    let favorite_ids = &app.favorite_ids;

    ScrollArea::vertical()
        .id_salt("local_songs_rows")
        .auto_shrink([false, false])
        .max_height(ui.available_height())
        .show_rows(ui, ROW_H, filtered.len(), |ui, range| {
            ui.spacing_mut().item_spacing.y = 0.0;
            for idx in range {
                let t = &all_tracks[filtered[idx]];
                let stable_id = format!("file:{}", t.path);
                let is_playing = playing_id.as_deref() == Some(stable_id.as_str());
                let is_fav = favorite_ids.contains(&stable_id);
                let (clicked_play, clicked_fav) =
                    render_track_row(ui, t, is_playing, is_fav, &pal, lang);
                if clicked_play {
                    play_idx = Some(idx);
                }
                if clicked_fav {
                    fav_toggle = Some(t.path.clone());
                }
            }
        });

    if let Some(path) = fav_toggle {
        let _ = app.cmd_tx.send(WorkerCmd::LocalToggleFavorite { path });
    }
    if let Some(idx) = play_idx
        && starts_file(app, &all_tracks[filtered[idx]].path)
    {
        let items: Vec<PlayableItem> = filtered
            .iter()
            .map(|&i| PlayableItem::from_local_track(&all_tracks[i]))
            .collect();
        play_from(app, items, crate::play_origin::ListOrigin::LocalSongs, idx);
    }
}

pub(crate) fn show_favorites_view(ui: &mut egui::Ui, lang: ResolvedLang, app: &mut YtmGuiApp) {
    let pal = app.theme_state.palette;
    let all_tracks = std::sync::Arc::clone(&app.local_lib.tracks);
    let favorites = favorite_tracks(&all_tracks, &app.favorite_ids);
    if favorites.is_empty() {
        ui.label(RichText::new(tr(lang, Key::LocalNoFavorites)).color(pal.text_muted));
        return;
    }

    let playing_id = app.play_queue.current_track().map(|t| t.source.stable_id());
    render_track_table_header(ui, &pal);

    let mut play_idx: Option<usize> = None;
    let mut fav_toggle: Option<String> = None;
    ScrollArea::vertical()
        .id_salt("local_favorites_rows")
        .auto_shrink([false, false])
        .max_height(ui.available_height())
        .show_rows(ui, ROW_H, favorites.len(), |ui, range| {
            ui.spacing_mut().item_spacing.y = 0.0;
            for idx in range {
                let t = favorites[idx];
                let stable_id = format!("file:{}", t.path);
                let is_playing = playing_id.as_deref() == Some(stable_id.as_str());
                let (clicked_play, clicked_fav) =
                    render_track_row(ui, t, is_playing, true, &pal, lang);
                if clicked_play {
                    play_idx = Some(idx);
                }
                if clicked_fav {
                    fav_toggle = Some(t.path.clone());
                }
            }
        });

    if let Some(path) = fav_toggle {
        let _ = app.cmd_tx.send(WorkerCmd::LocalToggleFavorite { path });
    }
    if let Some(idx) = play_idx
        && starts_file(app, &favorites[idx].path)
    {
        let items: Vec<PlayableItem> = favorites
            .iter()
            .map(|t| PlayableItem::from_local_track(t))
            .collect();
        play_from(app, items, ListOrigin::LocalFavorites, idx);
    }
}

pub(crate) fn show_albums_view(ui: &mut egui::Ui, lang: ResolvedLang, app: &mut YtmGuiApp) {
    let pal = app.theme_state.palette;
    let all_tracks = std::sync::Arc::clone(&app.local_lib.tracks);
    let rows = app.local_lib.album_rows.rows(&all_tracks);
    let suffix = tr(lang, Key::LocalTracksSuffix);
    let mut play_list: Option<(ListOrigin, Vec<LocalTrack>)> = None;

    ScrollArea::vertical()
        .id_salt("local_albums_scroll")
        .auto_shrink([false, false])
        .max_height(ui.available_height())
        .show_rows(ui, ROW_H, rows.len(), |ui, range| {
            ui.spacing_mut().item_spacing.y = 0.0;
            for idx in range {
                let AlbumRow {
                    album,
                    artist,
                    tracks,
                } = &rows[idx];
                let (rect, resp) = ui.allocate_exact_size(
                    egui::vec2(ui.available_width(), ROW_H),
                    egui::Sense::click(),
                );
                paint_list_row_chrome(ui, rect, false, resp.hovered(), &pal);
                let mut row = ui.new_child(
                    egui::UiBuilder::new()
                        .max_rect(rect.shrink2(egui::vec2(6.0, 2.0)))
                        .layout(egui::Layout::left_to_right(egui::Align::Center)),
                );
                let resp = resp.on_hover_cursor(egui::CursorIcon::PointingHand);
                if icon_button(&mut row, Icon::Play, 12.0, true, tr(lang, Key::PlayerPlay))
                    .clicked()
                    || row_activated(&row, &resp)
                {
                    let origin = ListOrigin::LocalAlbum {
                        album: album.clone(),
                        artist: artist.clone(),
                    };
                    play_list = Some((
                        origin,
                        tracks.iter().map(|&i| all_tracks[i].clone()).collect(),
                    ));
                }
                row.add(
                    egui::Label::new(RichText::new(album).strong().color(pal.text_primary))
                        .truncate()
                        .selectable(false),
                );
                row.add(
                    egui::Label::new(
                        RichText::new(format!("{artist} · {} {suffix}", tracks.len()))
                            .small()
                            .color(pal.text_muted),
                    )
                    .truncate()
                    .selectable(false),
                );
            }
        });
    if let Some((origin, list)) = play_list
        && starts_group(app, &list)
    {
        let items: Vec<PlayableItem> = list.iter().map(PlayableItem::from_local_track).collect();
        play_from(app, items, origin, 0);
    }
}

pub(crate) fn show_artists_view(ui: &mut egui::Ui, lang: ResolvedLang, app: &mut YtmGuiApp) {
    let pal = app.theme_state.palette;
    let all_tracks = std::sync::Arc::clone(&app.local_lib.tracks);
    let rows = app.local_lib.artist_rows.rows(&all_tracks);
    let suffix = tr(lang, Key::LocalTracksSuffix);
    let mut play_list: Option<(ListOrigin, Vec<LocalTrack>)> = None;

    ScrollArea::vertical()
        .id_salt("local_artists_scroll")
        .auto_shrink([false, false])
        .max_height(ui.available_height())
        .show_rows(ui, ROW_H, rows.len(), |ui, range| {
            ui.spacing_mut().item_spacing.y = 0.0;
            for idx in range {
                let ArtistRow { artist, tracks } = &rows[idx];
                let (rect, resp) = ui.allocate_exact_size(
                    egui::vec2(ui.available_width(), ROW_H),
                    egui::Sense::click(),
                );
                paint_list_row_chrome(ui, rect, false, resp.hovered(), &pal);
                let mut row = ui.new_child(
                    egui::UiBuilder::new()
                        .max_rect(rect.shrink2(egui::vec2(6.0, 2.0)))
                        .layout(egui::Layout::left_to_right(egui::Align::Center)),
                );
                let resp = resp.on_hover_cursor(egui::CursorIcon::PointingHand);
                if icon_button(&mut row, Icon::Play, 12.0, true, tr(lang, Key::PlayerPlay))
                    .clicked()
                    || row_activated(&row, &resp)
                {
                    let origin = ListOrigin::LocalArtist {
                        artist: artist.clone(),
                    };
                    play_list = Some((
                        origin,
                        tracks.iter().map(|&i| all_tracks[i].clone()).collect(),
                    ));
                }
                row.add(
                    egui::Label::new(RichText::new(artist).strong().color(pal.text_primary))
                        .truncate()
                        .selectable(false),
                );
                row.add(
                    egui::Label::new(
                        RichText::new(format!("{} {suffix}", tracks.len()))
                            .small()
                            .color(pal.text_muted),
                    )
                    .truncate()
                    .selectable(false),
                );
            }
        });
    if let Some((origin, list)) = play_list
        && starts_group(app, &list)
    {
        let items: Vec<PlayableItem> = list.iter().map(PlayableItem::from_local_track).collect();
        play_from(app, items, origin, 0);
    }
}

/// Whether a click on this file row (or its play icon) should start it.
fn starts_file(app: &YtmGuiApp, path: &str) -> bool {
    let snap = app.player.snapshot();
    let current = is_current_file(snap.current_source.as_ref(), path);
    click_intent(current, &snap.state) == ClickIntent::Play
}

/// Same rule for an album or artist row.
fn starts_group(app: &YtmGuiApp, tracks: &[LocalTrack]) -> bool {
    let snap = app.player.snapshot();
    let paths: Vec<&str> = tracks.iter().map(|t| t.path.as_str()).collect();
    let current = is_current_group(
        snap.current_source.as_ref(),
        &paths,
        app.play_queue.tracks(),
    );
    click_intent(current, &snap.state) == ClickIntent::Play
}

fn col_widths(total_w: f32) -> (f32, f32, f32, f32) {
    let actions_w = 104.0;
    let body = (total_w - actions_w - 24.0).max(200.0);
    (body * 0.48, body * 0.26, body * 0.26, actions_w)
}

fn render_track_table_header(ui: &mut egui::Ui, pal: &Palette) {
    let total_w = ui.available_width();
    let (title_w, artist_w, album_w, actions_w) = col_widths(total_w);
    let (rect, _) = ui.allocate_exact_size(egui::vec2(total_w, 22.0), egui::Sense::hover());
    paint_list_row_chrome(ui, rect, false, false, pal);
    let mut row = ui.new_child(
        egui::UiBuilder::new()
            .max_rect(rect.shrink2(egui::vec2(6.0, 0.0)))
            .layout(egui::Layout::left_to_right(egui::Align::Center)),
    );
    row.add_sized(
        [title_w, 18.0],
        egui::Label::new(RichText::new("TITLE").small().color(pal.text_muted)),
    );
    row.add_sized(
        [artist_w, 18.0],
        egui::Label::new(RichText::new("ARTIST").small().color(pal.text_muted)),
    );
    row.add_sized(
        [album_w, 18.0],
        egui::Label::new(RichText::new("ALBUM").small().color(pal.text_muted)),
    );
    row.add_sized(
        [actions_w, 18.0],
        egui::Label::new(RichText::new("TIME").small().color(pal.text_muted)),
    );
}

fn render_track_row(
    ui: &mut egui::Ui,
    t: &LocalTrack,
    is_playing: bool,
    is_fav: bool,
    pal: &Palette,
    lang: ResolvedLang,
) -> (bool, bool) {
    let total_w = ui.available_width();
    let (title_w, artist_w, album_w, _actions_w) = col_widths(total_w);
    let (rect, resp) = ui.allocate_exact_size(egui::vec2(total_w, ROW_H), egui::Sense::click());
    paint_list_row_chrome(ui, rect, is_playing, resp.hovered(), pal);
    let resp = resp.on_hover_cursor(egui::CursorIcon::PointingHand);

    let mut clicked_play = row_activated(ui, &resp);
    let mut clicked_fav = false;

    let mut row = ui.new_child(
        egui::UiBuilder::new()
            .max_rect(rect.shrink2(egui::vec2(6.0, 2.0)))
            .layout(egui::Layout::left_to_right(egui::Align::Center)),
    );
    let title_col = if is_playing {
        pal.accent_primary
    } else {
        pal.text_primary
    };
    row.allocate_ui_with_layout(
        egui::vec2(title_w, ROW_H - 4.0),
        egui::Layout::left_to_right(egui::Align::Center),
        |ui| {
            if icon_button(ui, Icon::Play, 12.0, true, tr(lang, Key::PlayerPlay)).clicked() {
                clicked_play = true;
            }
            let title = RichText::new(&t.title).strong().color(title_col);
            ui.add(egui::Label::new(title).truncate().selectable(false));
        },
    );
    row.allocate_ui_with_layout(
        egui::vec2(artist_w, ROW_H - 4.0),
        egui::Layout::left_to_right(egui::Align::Center),
        |ui| {
            ui.add(
                egui::Label::new(RichText::new(&t.artist).small().color(pal.text_muted))
                    .truncate()
                    .selectable(false),
            );
        },
    );
    row.allocate_ui_with_layout(
        egui::vec2(album_w, ROW_H - 4.0),
        egui::Layout::left_to_right(egui::Align::Center),
        |ui| {
            ui.add(
                egui::Label::new(RichText::new(&t.album).small().color(pal.text_muted))
                    .truncate()
                    .selectable(false),
            );
        },
    );
    row.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
        let heart_col = if is_fav {
            egui::Color32::from_rgb(235, 85, 115)
        } else {
            pal.text_muted
        };
        if ui
            .add(egui::Button::image(Icon::Heart.image(13.0, heart_col)))
            .named_toggle(is_fav, tr(lang, Key::PlayerLike))
            .clicked()
        {
            clicked_fav = true;
        }
        let dur = t
            .duration_sec
            .map(|d| format!("{}:{:02}", d / 60, d % 60))
            .unwrap_or_else(|| "—".to_string());
        let dur = RichText::new(dur).small().color(pal.text_muted);
        ui.add(egui::Label::new(dur).selectable(false));
    });

    (clicked_play, clicked_fav)
}
