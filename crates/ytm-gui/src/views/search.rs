//! V2 unified Search page (V8): no second search field — displays results for the top bar
//! query with fixed sections (Your library, Local files, Radio, and YouTube strictly below them).

use std::collections::{HashMap, HashSet};
use std::sync::Arc;
use std::sync::mpsc::Sender;

use eframe::egui;
use ytm_core::{Playlist, PlaylistSummary, SearchFilter, SearchPage};
use ytm_store::LocalTrack;

#[path = "search_matches.rs"]
pub(crate) mod matches;
#[path = "search_plain_rows.rs"]
mod plain_rows;
#[path = "search_rows.rs"]
mod rows;
#[path = "search_sections.rs"]
mod sections;
#[path = "search_youtube.rs"]
mod youtube;

use crate::artwork::ArtworkCache;
use crate::i18n::{ResolvedLang, txt};
use crate::navigation::ToastState;
use crate::playback_ops::PlayAction;
use crate::radio_state::RadioState;
use crate::reveal::RevealState;
use crate::search_controller::SearchController;
use crate::state::{AsyncState, GuiTab, WorkerCmd};
use crate::sync_queue::SyncQueue;
use crate::theme::Palette;
use crate::tokens;
use crate::views::local_library_detail::LocalDetail;
use crate::views::track_row::TrackRowFields;

use matches::{MatchInputs, PAGE_CAPS, cached_matches};
use plain_rows::{render_radio_row, render_section_heading};
use rows::{PlayWithOrigins, TrackRowEnv};
use sections::{render_header, render_library_section, render_local_section};
use youtube::{YoutubeSectionCtx, render_youtube_section};

const ALL_FILTERS: [(SearchFilter, &str, &str); 6] = [
    (SearchFilter::Top, "Tümü", "All"),
    (SearchFilter::Songs, "Şarkılar", "Songs"),
    (SearchFilter::Videos, "Videolar", "Videos"),
    (SearchFilter::Albums, "Albümler", "Albums"),
    (SearchFilter::Artists, "Sanatçılar", "Artists"),
    (SearchFilter::CommunityPlaylists, "Listeler", "Playlists"),
];

const LOCAL_FILTERS: [(SearchFilter, &str, &str); 4] = [
    (SearchFilter::Top, "Tümü", "All"),
    (SearchFilter::Songs, "Şarkılar", "Songs"),
    (SearchFilter::Albums, "Albümler", "Albums"),
    (SearchFilter::Artists, "Sanatçılar", "Artists"),
];

const TOP_ONLY_FILTERS: [(SearchFilter, &str, &str); 1] = [(SearchFilter::Top, "Tümü", "All")];

/// Format catalog / live search failures clearly for listeners without technical noise.
#[must_use]
pub(crate) fn format_search_error(lang: ResolvedLang, raw: &str) -> String {
    let lower = raw.to_ascii_lowercase();
    if lower.contains("timed out") || lower.contains("deadline") {
        txt(
            lang,
            "YouTube Music yanıt vermedi. Bağlantını kontrol edip tekrar dene.",
            "YouTube Music didn't respond in time. Check your connection and try again.",
        )
        .to_string()
    } else if lower.contains("connection failed")
        || lower.contains("connect")
        || lower.contains("offline")
        || lower.contains("dns")
        || lower.contains("resolve")
    {
        txt(
            lang,
            "YouTube Music'e bağlanılamadı. Ağ bağlantını kontrol edip tekrar dene.",
            "Couldn't reach YouTube Music. Check your network and try again.",
        )
        .to_string()
    } else if lower.contains("401")
        || lower.contains("403")
        || lower.contains("unauth")
        || lower.contains("no account")
    {
        txt(
            lang,
            "YouTube Music hesabının bağlantısını yenilemen gerekiyor.",
            "Your YouTube Music account needs to be reconnected.",
        )
        .to_string()
    } else {
        raw.to_string()
    }
}

/// Borrowed state required by the unified V2 Search page.
pub struct SearchPageCtx<'a> {
    pub lang: ResolvedLang,
    pub pal: &'a Palette,
    pub fields: TrackRowFields,
    pub catalog_query: &'a mut String,
    pub filter: &'a mut SearchFilter,
    pub results: &'a mut AsyncState<SearchPage>,
    pub search: &'a mut SearchController,
    pub playlists: &'a [PlaylistSummary],
    pub playlist_cache: &'a HashMap<String, Playlist>,
    pub local_tracks: &'a Arc<[LocalTrack]>,
    pub radio: &'a RadioState,
    pub uses_youtube: bool,
    pub no_account: bool,
    pub offline_mode: bool,
    pub playing_video_id: Option<&'a str>,
    pub playing_local_path: Option<&'a str>,
    pub is_playing: bool,
    pub sync_queue: &'a mut SyncQueue,
    pub artwork: &'a mut ArtworkCache,
    pub toast: &'a mut Option<ToastState>,
    pub selected_playlist_id: &'a mut Option<String>,
    pub loading_playlists: &'a mut HashSet<String>,
    pub active_tab: &'a mut GuiTab,
    pub reveal: &'a mut RevealState,
    pub cmd_tx: &'a Sender<WorkerCmd>,
}

/// Render the unified Search page (no second search field; results follow the top bar query).
pub fn show(ui: &mut egui::Ui, ctx: SearchPageCtx<'_>) -> Vec<PlayAction> {
    show_with_origins(ui, ctx).actions
}

pub(crate) struct SearchPageOutput {
    pub actions: Vec<PlayAction>,
    pub mixed_play: Option<PlayWithOrigins>,
    pub open_local: Option<LocalDetail>,
}

pub(crate) fn show_with_origins(ui: &mut egui::Ui, ctx: SearchPageCtx<'_>) -> SearchPageOutput {
    let mut actions = Vec::new();
    let mut play_with_origins = None;
    let active_query = ctx.search.query.trim().to_string();

    if std::mem::take(&mut ctx.search.catalog_started) && ctx.uses_youtube && !ctx.no_account {
        *ctx.results = AsyncState::Loading(format!(
            "{} '{}'...",
            txt(ctx.lang, "Aranıyor", "Searching"),
            active_query
        ));
    }

    let filters: &[(SearchFilter, &str, &str)] = if ctx.uses_youtube {
        &ALL_FILTERS
    } else if !ctx.local_tracks.is_empty() {
        &LOCAL_FILTERS
    } else {
        &TOP_ONLY_FILTERS
    };
    if !filters.iter().any(|(f, _, _)| *f == *ctx.filter) {
        *ctx.filter = SearchFilter::Top;
    }

    let avail_w = ui.available_width();
    let content_w = avail_w.min(tokens::CONTENT_MAX_PAGE);
    let pad_x = ((avail_w - content_w) * 0.5).max(0.0);
    let local_matches = cached_matches(
        ui.ctx(),
        "dalga_search_page_matches",
        MatchInputs {
            query: &active_query,
            playlists: ctx.playlists,
            playlist_cache: ctx.playlist_cache,
            sync_queue: ctx.sync_queue,
            local_tracks: ctx.local_tracks,
            radio: ctx.radio,
            caps: PAGE_CAPS,
        },
    );

    let mut run_filter_search = false;
    let mut open_playlist: Option<String> = None;
    let mut open_local: Option<LocalDetail> = None;
    let mut open_auth = false;
    let mut retry_yt = false;

    egui::ScrollArea::vertical()
        .id_salt("catalog_search_scroll")
        .auto_shrink([false, false])
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                if pad_x > 0.0 {
                    ui.add_space(pad_x);
                }
                ui.vertical(|ui| {
                    ui.set_width(content_w);
                    ui.set_max_width(content_w);
                    render_header(ui, ctx.lang, ctx.pal, &active_query, filters, ctx.filter, ctx.uses_youtube, &mut run_filter_search);

                    if active_query.is_empty() {
                        ui.add_space(tokens::SPACE_XL);
                        let empty_hint = if ctx.uses_youtube {
                            txt(
                                ctx.lang,
                                "Yukarıdaki arama çubuğuna bir şey yaz. Kitaplığın, yerel dosyalar ve radyo anında süzülür; Enter YouTube Music'te de arar.",
                                "Type in the top search bar. Your library, local files, and radio filter instantly; Enter also searches YouTube Music.",
                            )
                        } else {
                            txt(
                                ctx.lang,
                                "Yukarıdaki arama çubuğuna bir şey yaz. Yerel dosyaların ve radyo anında süzülür.",
                                "Type in the top search bar. Your local files and radio filter instantly.",
                            )
                        };
                        ui.label(egui::RichText::new(empty_hint).color(ctx.pal.text_muted));
                        ui.add_space(tokens::PLAYER_CLEARANCE);
                        return;
                    }

                    let filter = *ctx.filter;
                    let has_local = !local_matches.is_empty_for(filter, ctx.uses_youtube);
                    let mut env = TrackRowEnv {
                        lang: ctx.lang,
                        pal: ctx.pal,
                        fields: ctx.fields,
                        playing_video_id: ctx.playing_video_id,
                        playing_local_path: ctx.playing_local_path,
                        is_playing: ctx.is_playing,
                        playlists: ctx.playlists,
                        sync_queue: ctx.sync_queue,
                        artwork: ctx.artwork,
                        toast: ctx.toast,
                        actions: &mut actions,
                        play_with_origins: &mut play_with_origins,
                    };

                    if local_matches.has_library_for(filter, ctx.uses_youtube) {
                        render_library_section(ui, &local_matches, filter, &mut env, &mut open_playlist);
                    }
                    if local_matches.has_local_for(filter) {
                        render_local_section(ui, &local_matches, filter, &mut env, &mut open_local);
                    }
                    if local_matches.has_radio_for(filter) {
                        render_section_heading(ui, env.pal, txt(env.lang, "Radyo", "Radio"));
                        for (idx, st) in local_matches.radio_stations.iter().enumerate() {
                            if render_radio_row(ui, st, idx, env.pal, env.artwork) {
                                env.actions.push(PlayAction::PlayRadioStation(st.clone()));
                            }
                        }
                    }

                    if ctx.uses_youtube {
                        render_youtube_section(
                            ui,
                            YoutubeSectionCtx {
                                active_query: &active_query,
                                active_filter: *ctx.filter,
                                lang: ctx.lang,
                                pal: ctx.pal,
                                fields: ctx.fields,
                                results: ctx.results,
                                search: ctx.search,
                                no_account: ctx.no_account,
                                offline_mode: ctx.offline_mode,
                                playing_video_id: ctx.playing_video_id,
                                playing_local_path: ctx.playing_local_path,
                                is_playing: ctx.is_playing,
                                playlists: ctx.playlists,
                                sync_queue: ctx.sync_queue,
                                artwork: ctx.artwork,
                                toast: ctx.toast,
                                reveal: ctx.reveal,
                                cmd_tx: ctx.cmd_tx,
                                actions: &mut actions,
                                open_auth: &mut open_auth,
                                retry_yt: &mut retry_yt,
                            },
                        );
                    } else if !has_local {
                        ui.add_space(tokens::SPACE_XL);
                        ui.label(
                            egui::RichText::new(txt(
                                ctx.lang,
                                "Eşleşen sonuç bulunamadı.",
                                "No matching results.",
                            ))
                            .color(ctx.pal.text_muted),
                        );
                    }
                    ui.add_space(tokens::PLAYER_CLEARANCE);
                });
            });
        });

    if (run_filter_search || retry_yt) && ctx.uses_youtube && !ctx.no_account {
        *ctx.catalog_query = active_query.clone();
        ctx.search.start_catalog(&active_query, *ctx.filter);
        ctx.search.catalog_started = false;
        *ctx.results = AsyncState::Loading(format!(
            "{} '{active_query}'...",
            txt(ctx.lang, "Aranıyor", "Searching")
        ));
    }
    if open_auth {
        *ctx.active_tab = GuiTab::Auth;
    }
    if let Some(pid) = open_playlist {
        crate::views::repertoire_tree::close(ui.ctx());
        *ctx.selected_playlist_id = Some(pid.clone());
        *ctx.active_tab = GuiTab::Inspector;
        if !ctx.playlist_cache.contains_key(&pid) && ctx.loading_playlists.insert(pid.clone()) {
            let _ = ctx.cmd_tx.send(WorkerCmd::LoadPlaylist(pid));
        }
    }
    let open_local_out = open_local.clone();
    if let Some(detail) = open_local {
        LocalDetail::open(ui.ctx(), detail);
        *ctx.active_tab = GuiTab::LocalLibrary;
    }
    SearchPageOutput {
        actions,
        mixed_play: play_with_origins,
        open_local: open_local_out,
    }
}

/// Render the unified Search tab directly from `YtmGuiApp` (keeps `tab_router.rs` concise).
pub fn show_tab(ui: &mut egui::Ui, app: &mut crate::app::YtmGuiApp) -> Vec<PlayAction> {
    let lang = app.lang();
    let pal = app.theme_state.palette;
    let uses_youtube =
        crate::sidebar_mode::SourceScope::from_app_mode(app.gui_config.app_mode).uses_youtube();
    let fields = app.gui_config.inspect_columns.to_track_row_fields();
    let snap = app.player.snapshot();
    let is_playing = matches!(snap.state, crate::player::PlayerState::Playing { .. });
    let current = app.play_queue.current_track();
    let playing_video_id = current
        .and_then(crate::media_source::PlayableItem::video_id)
        .map(str::to_string);
    let playing_local_path = current.and_then(|item| match &item.source {
        crate::media_source::MediaSource::LocalFile { path } => Some(path.clone()),
        _ => None,
    });
    let playlists = app.library.data().map(Vec::as_slice).unwrap_or(&[]);
    let out = show_with_origins(
        ui,
        SearchPageCtx {
            lang,
            pal: &pal,
            fields,
            catalog_query: &mut app.catalog_query,
            filter: &mut app.catalog_filter,
            results: &mut app.catalog_results,
            search: &mut app.search_controller,
            playlists,
            playlist_cache: &app.playlist_cache,
            local_tracks: &app.local_lib.tracks,
            radio: &app.radio,
            uses_youtube,
            no_account: app.no_account,
            offline_mode: app.offline_mode,
            playing_video_id: playing_video_id.as_deref(),
            playing_local_path: playing_local_path.as_deref(),
            is_playing,
            sync_queue: &mut app.sync_queue,
            artwork: &mut app.artwork,
            toast: &mut app.toast,
            selected_playlist_id: &mut app.selected_playlist_id,
            loading_playlists: &mut app.loading_playlists,
            active_tab: &mut app.active_tab,
            reveal: &mut app.reveal,
            cmd_tx: &app.cmd_tx,
        },
    );
    if let Some(detail) = out.open_local {
        app.local_lib.sub_view = match detail {
            LocalDetail::Album { .. } => crate::local_state::LocalSubView::Albums,
            LocalDetail::Artist { .. } => crate::local_state::LocalSubView::Artists,
            LocalDetail::Playlist { .. } => crate::local_state::LocalSubView::Playlists,
        };
    }
    if let Some(req) = out.mixed_play {
        let seed = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(7, |d| d.as_secs());
        if let Some(item) = app
            .play_queue
            .start_with_tracks_and_origins(req.tracks, req.origins, req.start_idx, seed)
            .cloned()
        {
            crate::playback_ops::start_playing_item(&item, app);
        }
    }
    out.actions
}

#[cfg(test)]
#[path = "search_tests.rs"]
mod tests;
