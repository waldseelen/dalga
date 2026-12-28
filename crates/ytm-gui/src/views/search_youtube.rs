//! YouTube Music results section rendered strictly below local sections on the Search page.

use std::sync::mpsc::Sender;

use eframe::egui;
use ytm_core::{PlaylistSummary, SearchFilter, SearchPage, Track};

use crate::artwork::ArtworkCache;
use crate::i18n::{Key, ResolvedLang, tr, txt};
use crate::icons::Icon;
use crate::navigation::ToastState;
use crate::play_origin::ListOrigin;
use crate::playback_ops::PlayAction;
use crate::reveal::RevealState;
use crate::search_controller::SearchController;
use crate::state::{AsyncState, WorkerCmd};
use crate::sync_queue::SyncQueue;
use crate::theme::Palette;
use crate::tokens;
use crate::views::buttons;
use crate::views::search::format_search_error;
use crate::views::search::plain_rows::{
    paint_quiet_icon_line, render_card_row, render_section_heading,
};
use crate::views::search::rows::{OriginRef, TrackRowEnv, TrackRowMeta, render_track_row};
use crate::views::track_row::TrackRowFields;

pub(crate) struct YoutubeSectionCtx<'a> {
    pub active_query: &'a str,
    pub active_filter: SearchFilter,
    pub lang: ResolvedLang,
    pub pal: &'a Palette,
    pub fields: TrackRowFields,
    pub results: &'a AsyncState<SearchPage>,
    pub search: &'a mut SearchController,
    pub no_account: bool,
    pub offline_mode: bool,
    pub playing_video_id: Option<&'a str>,
    pub playing_local_path: Option<&'a str>,
    pub is_playing: bool,
    pub playlists: &'a [PlaylistSummary],
    pub sync_queue: &'a mut SyncQueue,
    pub artwork: &'a mut ArtworkCache,
    pub toast: &'a mut Option<ToastState>,
    pub reveal: &'a mut RevealState,
    pub cmd_tx: &'a Sender<WorkerCmd>,
    pub actions: &'a mut Vec<PlayAction>,
    pub open_auth: &'a mut bool,
    pub retry_yt: &'a mut bool,
}

pub(crate) fn render_youtube_section(ui: &mut egui::Ui, ctx: YoutubeSectionCtx<'_>) {
    render_section_heading(ui, ctx.pal, "YouTube Music");
    ui.allocate_ui_with_layout(
        egui::vec2(ui.available_width(), 0.0),
        egui::Layout::top_down(egui::Align::Min),
        |ui| {
            ui.set_min_height(44.0);
            if ctx.no_account {
                ui.horizontal_wrapped(|ui| {
                    ui.label(
                        egui::RichText::new(txt(
                            ctx.lang,
                            "YouTube Music'te aramak için hesabını bağla.",
                            "Connect your account to search YouTube Music.",
                        ))
                        .color(ctx.pal.text_muted),
                    );
                    if buttons::secondary(
                        ui,
                        ctx.pal,
                        None,
                        txt(ctx.lang, "Hesabı Bağla", "Connect Account"),
                        true,
                    )
                    .clicked()
                    {
                        *ctx.open_auth = true;
                    }
                });
                return;
            }
            if ctx.offline_mode && ctx.results.data().is_none() {
                ui.horizontal_wrapped(|ui| {
                    paint_quiet_icon_line(
                        ui,
                        ctx.pal,
                        Icon::Warn,
                        txt(
                            ctx.lang,
                            "Çevrimdışı — YouTube Music'e şu an ulaşılamıyor.",
                            "Offline — YouTube Music can't be reached right now.",
                        ),
                    );
                    if buttons::secondary(
                        ui,
                        ctx.pal,
                        Some(Icon::Refresh),
                        txt(ctx.lang, "Tekrar Dene", "Retry"),
                        true,
                    )
                    .clicked()
                    {
                        *ctx.retry_yt = true;
                    }
                });
                return;
            }

            let matches_active = ctx
                .search
                .is_current_catalog(ctx.active_query, ctx.active_filter);
            if !matches_active {
                ui.label(
                    egui::RichText::new(txt(
                        ctx.lang,
                        "YouTube Music sonuçları için Enter'a bas.",
                        "Press Enter to search YouTube Music.",
                    ))
                    .size(tokens::FONT_SMALL)
                    .color(ctx.pal.text_muted),
                );
                return;
            }
            match ctx.results {
                AsyncState::Idle => {
                    ui.label(
                        egui::RichText::new(txt(
                            ctx.lang,
                            "YouTube Music sonuçları için Enter'a bas.",
                            "Press Enter to search YouTube Music.",
                        ))
                        .size(tokens::FONT_SMALL)
                        .color(ctx.pal.text_muted),
                    );
                }
                AsyncState::Loading(msg) => {
                    ui.horizontal(|ui| {
                        ui.spinner();
                        ui.label(
                            egui::RichText::new(crate::notices::localize(ctx.lang, msg))
                                .size(tokens::FONT_SMALL)
                                .color(ctx.pal.text_muted),
                        );
                    });
                }
                AsyncState::Failed(err) => {
                    let message = format_search_error(ctx.lang, err);
                    ui.horizontal_wrapped(|ui| {
                        paint_quiet_icon_line(ui, ctx.pal, Icon::Warn, &message);
                        if buttons::secondary(
                            ui,
                            ctx.pal,
                            Some(Icon::Refresh),
                            txt(ctx.lang, "Tekrar Dene", "Retry"),
                            true,
                        )
                        .clicked()
                        {
                            *ctx.retry_yt = true;
                        }
                    });
                }
                AsyncState::Ready(page) => {
                    if page.tracks.is_empty() && page.cards.is_empty() {
                        ui.label(
                            egui::RichText::new(txt(
                                ctx.lang,
                                "YouTube Music'te sonuç bulunamadı.",
                                "No results on YouTube Music.",
                            ))
                            .size(tokens::FONT_SMALL)
                            .color(ctx.pal.text_muted),
                        );
                        return;
                    }
                    let now = std::time::Instant::now();
                    let (scroll_to, hl_row) = resolve_search_reveal(
                        ctx.reveal,
                        ctx.active_query,
                        &page.tracks,
                        now,
                        ui.ctx(),
                    );
                    let mut unused_mixed = None;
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
                        actions: ctx.actions,
                        play_with_origins: &mut unused_mixed,
                    };
                    for (idx, t) in page.tracks.iter().enumerate() {
                        let meta = TrackRowMeta {
                            row_id: ui.id().with(("search_yt_tr", idx, &t.video_id)),
                            number: idx + 1,
                            origin: OriginRef::Search(ctx.active_query),
                            reveal_scroll: scroll_to == Some(idx),
                            reveal_highlight: hl_row == Some(idx),
                        };
                        render_track_row(ui, t, &page.tracks, idx, meta, &mut env);
                    }
                    if !page.cards.is_empty() {
                        ui.add_space(tokens::SPACE_MD);
                        for (idx, card) in page.cards.iter().enumerate() {
                            render_card_row(ui, card, idx, &mut env);
                        }
                    }
                    if let Some(err) = &ctx.search.catalog_more_error {
                        ui.add_space(tokens::SPACE_SM);
                        let msg = format_search_error(ctx.lang, err);
                        paint_quiet_icon_line(ui, ctx.pal, Icon::Warn, &msg);
                    }
                    if let Some(token) = &page.continuation {
                        ui.add_space(tokens::SPACE_MD);
                        let label = if ctx.search.catalog_more {
                            tr(ctx.lang, Key::BrowseLoading)
                        } else if ctx.search.catalog_more_error.is_some() {
                            txt(ctx.lang, "Tekrar Dene", "Retry")
                        } else {
                            txt(ctx.lang, "Daha Fazla Sonuç", "Load More Results")
                        };
                        if buttons::secondary(ui, ctx.pal, None, label, !ctx.search.catalog_more)
                            .clicked()
                        {
                            ctx.search.load_more_catalog(token, ctx.cmd_tx);
                        }
                    }
                }
            }
        },
    );
}

fn resolve_search_reveal(
    reveal: &mut RevealState,
    query: &str,
    tracks: &[Track],
    now: std::time::Instant,
    ctx: &egui::Context,
) -> (Option<usize>, Option<usize>) {
    let matches =
        |o: &ListOrigin| matches!(o, ListOrigin::Search { query: q } if q.trim() == query);
    if let Some(target) = reveal.consume_matching(now, matches)
        && let Some(idx) = target.entry.find_in_track_slice(tracks)
    {
        ctx.request_repaint_after(crate::reveal::REVEAL_HIGHLIGHT_DURATION);
        return (Some(idx), Some(idx));
    }
    if let Some((entry, remaining)) = reveal.active_highlight(now, matches)
        && let Some(idx) = entry.find_in_track_slice(tracks)
    {
        ctx.request_repaint_after(remaining);
        return (None, Some(idx));
    }
    (None, None)
}
