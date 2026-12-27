//! Local result sections (Your library and Local files) for the V2 unified Search page.

use eframe::egui;
use ytm_core::{SearchFilter, Track};

use crate::i18n::{ResolvedLang, txt};
use crate::icons::Icon;
use crate::play_origin::ListOrigin;
use crate::theme::Palette;
use crate::tokens;
use crate::views::local_library_detail::LocalDetail;
use crate::views::search::matches::InstantMatches;
use crate::views::search::plain_rows::{render_plain_row, render_section_heading};
use crate::views::search::rows::{
    TrackRowEnv, TrackRowMeta, render_local_track_row, render_track_row,
};

#[allow(clippy::too_many_arguments)]
pub(super) fn render_header(
    ui: &mut egui::Ui,
    lang: ResolvedLang,
    pal: &Palette,
    active_query: &str,
    filters: &[(SearchFilter, &'static str, &'static str)],
    active_filter: &mut SearchFilter,
    uses_youtube: bool,
    run_filter_search: &mut bool,
) {
    ui.label(
        crate::fonts::semibold(txt(lang, "Arama", "Search"))
            .size(tokens::FONT_PAGE_TITLE)
            .color(pal.text_primary),
    );
    if !active_query.is_empty() {
        ui.label(
            egui::RichText::new(format!("\"{active_query}\""))
                .size(tokens::FONT_SMALL)
                .color(pal.text_muted),
        );
    }
    ui.add_space(tokens::SPACE_MD);
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing.x = tokens::SPACE_XS;
        for &(f, tr_label, en_label) in filters {
            let label = txt(lang, tr_label, en_label);
            if crate::studio_menu::neutral_tab_button(ui, pal, label, *active_filter == f, label)
                .clicked()
                && *active_filter != f
            {
                *active_filter = f;
                if uses_youtube && !active_query.is_empty() {
                    *run_filter_search = true;
                }
            }
        }
    });
    ui.add_space(tokens::SPACE_SM);
    ui.separator();
}

pub(super) fn render_library_section(
    ui: &mut egui::Ui,
    local: &InstantMatches,
    filter: SearchFilter,
    env: &mut TrackRowEnv<'_>,
    open_playlist: &mut Option<String>,
) {
    render_section_heading(ui, env.pal, txt(env.lang, "Kitaplığın", "Your library"));
    if matches!(filter, SearchFilter::Top | SearchFilter::CommunityPlaylists) {
        for (idx, pl) in local.library_playlists.iter().enumerate() {
            let sub = pl.track_count.map_or_else(
                || txt(env.lang, "Liste", "Playlist").to_string(),
                |n| format!("{n} {}", txt(env.lang, "şarkı", "tracks")),
            );
            let id = ui.id().with(("search_lib_pl", idx, &pl.id));
            let resp = render_plain_row(ui, id, env.pal, Icon::ListMusic, None, &pl.title, &sub);
            let enter = resp.has_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
            if resp.clicked() || enter {
                *open_playlist = Some(pl.id.clone());
            }
        }
    }
    if matches!(filter, SearchFilter::Top | SearchFilter::Songs) {
        let lib_tracks: Vec<Track> = local
            .library_tracks
            .iter()
            .map(|(_, t)| t.clone())
            .collect();
        for (idx, (pl_id, track)) in local.library_tracks.iter().enumerate() {
            let meta = TrackRowMeta {
                row_id: ui.id().with(("search_lib_tr", idx, &track.video_id)),
                number: idx + 1,
                origin: ListOrigin::YouTubePlaylist {
                    playlist_id: pl_id.clone(),
                },
                reveal_scroll: false,
                reveal_highlight: false,
            };
            render_track_row(ui, track, &lib_tracks, idx, meta, env);
        }
    }
}

pub(super) fn render_local_section(
    ui: &mut egui::Ui,
    local: &InstantMatches,
    filter: SearchFilter,
    env: &mut TrackRowEnv<'_>,
    open_local: &mut Option<LocalDetail>,
) {
    render_section_heading(ui, env.pal, txt(env.lang, "Yerel dosyalar", "Local files"));
    match filter {
        SearchFilter::Albums => {
            for (idx, (album, artist, cover)) in local.local_albums.iter().enumerate() {
                let art = cover
                    .as_deref()
                    .and_then(|p| env.artwork.texture_for(ui.ctx(), p))
                    .map(egui::TextureHandle::id);
                let id = ui.id().with(("search_local_album", idx, album));
                let resp = render_plain_row(ui, id, env.pal, Icon::Layers, art, album, artist);
                let enter = resp.has_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
                if resp.clicked() || enter {
                    *open_local = Some(LocalDetail::Album {
                        album: album.clone(),
                        artist: artist.clone(),
                    });
                }
            }
        }
        SearchFilter::Artists => {
            for (idx, (artist, cover)) in local.local_artists.iter().enumerate() {
                let art = cover
                    .as_deref()
                    .and_then(|p| env.artwork.texture_for(ui.ctx(), p))
                    .map(egui::TextureHandle::id);
                let id = ui.id().with(("search_local_artist", idx, artist));
                let resp = render_plain_row(
                    ui,
                    id,
                    env.pal,
                    Icon::User,
                    art,
                    artist,
                    txt(env.lang, "Yerel sanatçı", "Local artist"),
                );
                let enter = resp.has_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
                if resp.clicked() || enter {
                    *open_local = Some(LocalDetail::Artist {
                        artist: artist.clone(),
                    });
                }
            }
        }
        _ => {
            for (idx, lt) in local.local_tracks.iter().enumerate() {
                render_local_track_row(ui, lt, idx, env);
            }
            if local.total_local_tracks > local.local_tracks.len() {
                ui.label(
                    egui::RichText::new(format!(
                        "{} / {}",
                        local.local_tracks.len(),
                        local.total_local_tracks
                    ))
                    .size(tokens::FONT_CAPTION)
                    .color(env.pal.text_subtle),
                );
            }
        }
    }
}
