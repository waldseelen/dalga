//! Virtualized Local Library views (`Songs`, `Favorites`, `Albums`, `Artists`) built on the
//! shared V4 track row. Clicking an album or artist opens its detail view; hovering its cover
//! reveals a Play/Pause button without shifting anything.

use std::sync::Arc;
use std::time::Instant;

use eframe::egui::{self, FontId, RichText};
use ytm_store::LocalTrack;

#[path = "local_group_row.rs"]
mod group_row;
use group_row::{GROUP_ROW_H, render_group_row};

use crate::app::YtmGuiApp;
use crate::i18n::{Key, ResolvedLang, tr, txt};
use crate::interaction::search_box_with_clear;
use crate::local_state::{
    AlbumRow, ArtistRow, LocalSubView, favorite_tracks, play_local_items as play_from,
};
use crate::media_source::PlayableItem;
use crate::play_intent::{ClickIntent, click_intent, is_current_group};
use crate::play_origin::ListOrigin;
use crate::reveal::REVEAL_TARGET_TTL;
use crate::tokens;
use crate::views::buttons;
use crate::views::local_library_detail::{LocalDetail, show_detail, show_local_track_rows};
use crate::views::track_row_scroll::scroll_rows_with_clearance;

fn names_match(a: &str, b: &str) -> bool {
    let a = a.trim();
    let b = b.trim();
    a.eq_ignore_ascii_case(b) || a.to_lowercase() == b.to_lowercase()
}

pub(crate) fn show_songs_view(ui: &mut egui::Ui, lang: ResolvedLang, app: &mut YtmGuiApp) {
    let pal = app.theme_state.palette;
    let field_w = (ui.available_width() - 8.0).clamp(140.0, 320.0);
    search_box_with_clear(
        ui,
        "local_songs_filter",
        &mut app.local_lib.filter,
        tr(lang, Key::LocalFilterHint),
        field_w,
        false,
    );
    ui.add_space(tokens::SPACE_SM);

    let all_tracks = Arc::clone(&app.local_lib.tracks);
    let filtered = app
        .local_lib
        .song_rows
        .rows(&all_tracks, &app.local_lib.filter);
    if filtered.is_empty() {
        ui.add_space(tokens::SPACE_XL);
        ui.label(
            RichText::new(tr(lang, Key::LocalNoTracks))
                .font(FontId::proportional(tokens::FONT_BODY))
                .color(pal.text_muted),
        );
        if !app.local_lib.filter.trim().is_empty() {
            ui.add_space(tokens::SPACE_SM);
            if buttons::secondary(
                ui,
                &pal,
                None,
                txt(lang, "Filtreyi temizle", "Clear filter"),
                true,
            )
            .clicked()
            {
                app.local_lib.filter.clear();
            }
        }
        return;
    }

    let tracks: Vec<&LocalTrack> = filtered.iter().map(|&i| &all_tracks[i]).collect();
    let fields = app.gui_config.inspect_columns.to_track_row_fields();
    show_local_track_rows(
        ui,
        lang,
        &pal,
        "local_songs_rows",
        &tracks,
        fields,
        ListOrigin::LocalSongs,
        app,
    );
}

pub(crate) fn show_favorites_view(ui: &mut egui::Ui, lang: ResolvedLang, app: &mut YtmGuiApp) {
    let pal = app.theme_state.palette;
    let all_tracks = Arc::clone(&app.local_lib.tracks);
    let favorites = favorite_tracks(&all_tracks, &app.favorite_ids);
    if favorites.is_empty() {
        ui.add_space(tokens::SPACE_XL);
        ui.label(
            RichText::new(tr(lang, Key::LocalNoFavorites))
                .font(FontId::proportional(tokens::FONT_BODY))
                .color(pal.text_muted),
        );
        ui.add_space(tokens::SPACE_SM);
        if buttons::secondary(ui, &pal, None, tr(lang, Key::LocalSongs), true).clicked() {
            app.local_lib.sub_view = LocalSubView::Songs;
        }
        return;
    }

    let fields = app.gui_config.inspect_columns.to_track_row_fields();
    show_local_track_rows(
        ui,
        lang,
        &pal,
        "local_favorites_rows",
        &favorites,
        fields,
        ListOrigin::LocalFavorites,
        app,
    );
}

pub(crate) fn show_albums_view(ui: &mut egui::Ui, lang: ResolvedLang, app: &mut YtmGuiApp) {
    let pal = app.theme_state.palette;
    let all_tracks = Arc::clone(&app.local_lib.tracks);

    if let Some(target) = app.reveal.target.as_ref()
        && let ListOrigin::LocalAlbum { album, artist } = &target.list
        && !target.awaiting_load
        && Instant::now().saturating_duration_since(target.requested_at) < REVEAL_TARGET_TTL
    {
        let (canon_album, canon_artist) = all_tracks
            .iter()
            .find(|t| {
                names_match(&t.album, album)
                    && (artist.is_empty() || names_match(&t.artist, artist))
            })
            .or_else(|| all_tracks.iter().find(|t| names_match(&t.album, album)))
            .map_or_else(
                || (album.clone(), artist.clone()),
                |t| (t.album.clone(), t.artist.clone()),
            );
        LocalDetail::open(
            ui.ctx(),
            LocalDetail::Album {
                album: canon_album,
                artist: canon_artist,
            },
        );
        if target.entry.item_id.is_empty() {
            app.reveal.target = None;
        }
    }

    if let Some(LocalDetail::Album { album, artist }) = LocalDetail::load(ui.ctx()) {
        let subset: Vec<&LocalTrack> = all_tracks
            .iter()
            .filter(|t| {
                names_match(&t.album, &album)
                    && (artist.is_empty() || names_match(&t.artist, &artist))
            })
            .collect();
        show_detail(
            ui,
            lang,
            &pal,
            &LocalDetail::Album { album, artist },
            &subset,
            app,
        );
        return;
    }

    let rows = app.local_lib.album_rows.rows(&all_tracks);
    if rows.is_empty() {
        ui.add_space(tokens::SPACE_XL);
        ui.label(
            RichText::new(txt(lang, "Henüz albüm yok.", "No albums yet."))
                .font(FontId::proportional(tokens::FONT_BODY))
                .color(pal.text_muted),
        );
        return;
    }
    let suffix = tr(lang, Key::LocalTracksSuffix);
    let snap = app.player.snapshot();
    let is_playing_state = matches!(snap.state, crate::player::PlayerState::Playing { .. });
    let mut open_album: Option<(String, String)> = None;
    let mut play_list: Option<(ListOrigin, Vec<LocalTrack>)> = None;
    let mut toggle_pause = false;

    scroll_rows_with_clearance(
        ui,
        "local_albums_scroll",
        GROUP_ROW_H,
        rows.len(),
        None,
        tokens::PLAYER_CLEARANCE,
        |ui, range| {
            for idx in range {
                let AlbumRow {
                    album,
                    artist,
                    tracks,
                } = &rows[idx];
                let cover = tracks
                    .iter()
                    .find_map(|&i| all_tracks[i].cover_path.as_deref());
                let paths: Vec<&str> = tracks
                    .iter()
                    .map(|&i| all_tracks[i].path.as_str())
                    .collect();
                let current = is_current_group(
                    snap.current_source.as_ref(),
                    &paths,
                    app.play_queue.tracks(),
                );
                let sub = format!("{artist} · {} {suffix}", tracks.len());
                let (opened, play_clicked) = render_group_row(
                    ui,
                    egui::Id::new(("local_album_row", idx, album, artist)),
                    cover,
                    album,
                    &sub,
                    current,
                    is_playing_state,
                    &pal,
                    lang,
                    &mut app.artwork,
                );
                if play_clicked {
                    if current {
                        toggle_pause = true;
                    } else {
                        play_list = Some((
                            ListOrigin::LocalAlbum {
                                album: album.clone(),
                                artist: artist.clone(),
                            },
                            tracks.iter().map(|&i| all_tracks[i].clone()).collect(),
                        ));
                    }
                } else if opened {
                    open_album = Some((album.clone(), artist.clone()));
                }
            }
        },
    );

    if toggle_pause {
        crate::transport::play_pause(app);
    } else if let Some((origin, list)) = play_list
        && starts_group(app, &list)
    {
        let items: Vec<PlayableItem> = list.iter().map(PlayableItem::from_local_track).collect();
        play_from(app, items, origin, 0);
    } else if let Some((album, artist)) = open_album {
        LocalDetail::open(ui.ctx(), LocalDetail::Album { album, artist });
    }
}

pub(crate) fn show_artists_view(ui: &mut egui::Ui, lang: ResolvedLang, app: &mut YtmGuiApp) {
    let pal = app.theme_state.palette;
    let all_tracks = Arc::clone(&app.local_lib.tracks);

    if let Some(target) = app.reveal.target.as_ref()
        && let ListOrigin::LocalArtist { artist } = &target.list
        && !target.awaiting_load
        && Instant::now().saturating_duration_since(target.requested_at) < REVEAL_TARGET_TTL
    {
        let canon_artist = all_tracks
            .iter()
            .find(|t| names_match(&t.artist, artist))
            .map_or_else(|| artist.clone(), |t| t.artist.clone());
        LocalDetail::open(
            ui.ctx(),
            LocalDetail::Artist {
                artist: canon_artist,
            },
        );
        if target.entry.item_id.is_empty() {
            app.reveal.target = None;
        }
    }

    if let Some(LocalDetail::Artist { artist }) = LocalDetail::load(ui.ctx()) {
        let subset: Vec<&LocalTrack> = all_tracks
            .iter()
            .filter(|t| names_match(&t.artist, &artist))
            .collect();
        show_detail(
            ui,
            lang,
            &pal,
            &LocalDetail::Artist { artist },
            &subset,
            app,
        );
        return;
    }

    let rows = app.local_lib.artist_rows.rows(&all_tracks);
    if rows.is_empty() {
        ui.add_space(tokens::SPACE_XL);
        ui.label(
            RichText::new(txt(lang, "Henüz sanatçı yok.", "No artists yet."))
                .font(FontId::proportional(tokens::FONT_BODY))
                .color(pal.text_muted),
        );
        return;
    }
    let suffix = tr(lang, Key::LocalTracksSuffix);
    let snap = app.player.snapshot();
    let is_playing_state = matches!(snap.state, crate::player::PlayerState::Playing { .. });
    let mut open_artist: Option<String> = None;
    let mut play_list: Option<(ListOrigin, Vec<LocalTrack>)> = None;
    let mut toggle_pause = false;

    scroll_rows_with_clearance(
        ui,
        "local_artists_scroll",
        GROUP_ROW_H,
        rows.len(),
        None,
        tokens::PLAYER_CLEARANCE,
        |ui, range| {
            for idx in range {
                let ArtistRow { artist, tracks } = &rows[idx];
                let cover = tracks
                    .iter()
                    .find_map(|&i| all_tracks[i].cover_path.as_deref());
                let paths: Vec<&str> = tracks
                    .iter()
                    .map(|&i| all_tracks[i].path.as_str())
                    .collect();
                let current = is_current_group(
                    snap.current_source.as_ref(),
                    &paths,
                    app.play_queue.tracks(),
                );
                let sub = format!("{} {suffix}", tracks.len());
                let (opened, play_clicked) = render_group_row(
                    ui,
                    egui::Id::new(("local_artist_row", idx, artist)),
                    cover,
                    artist,
                    &sub,
                    current,
                    is_playing_state,
                    &pal,
                    lang,
                    &mut app.artwork,
                );
                if play_clicked {
                    if current {
                        toggle_pause = true;
                    } else {
                        play_list = Some((
                            ListOrigin::LocalArtist {
                                artist: artist.clone(),
                            },
                            tracks.iter().map(|&i| all_tracks[i].clone()).collect(),
                        ));
                    }
                } else if opened {
                    open_artist = Some(artist.clone());
                }
            }
        },
    );

    if toggle_pause {
        crate::transport::play_pause(app);
    } else if let Some((origin, list)) = play_list
        && starts_group(app, &list)
    {
        let items: Vec<PlayableItem> = list.iter().map(PlayableItem::from_local_track).collect();
        play_from(app, items, origin, 0);
    } else if let Some(artist) = open_artist {
        LocalDetail::open(ui.ctx(), LocalDetail::Artist { artist });
    }
}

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
