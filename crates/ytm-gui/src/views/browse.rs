use std::sync::mpsc::Sender;

use eframe::egui;
use ytm_core::{BROWSE_HOME, BrowsePage, BrowsePageKind, PlaylistAccess, PlaylistSummary};

use crate::artwork::ArtworkCache;
use crate::i18n::{Key, ResolvedLang, tr};
use crate::icons::{Icon, icon_text_button};
use crate::navigation::ToastState;
use crate::play_queue::PlayQueue;
use crate::playback_ops::PlayAction;
use crate::state::{AsyncState, BrowserKind, WorkerCmd};
use crate::sync_queue::{StagedOp, SyncQueue};
use crate::theme::Palette;
use crate::views::async_banner;
use crate::views::browse_rows::render_track_row;
use crate::views::home_cards::{
    ShelfUiEnv, paint_art_box_rounded, render_collapsible_subtitle, render_continue_card,
    render_import_session_prompt, render_shelf_card, render_skeleton_shelves,
};
use crate::views::layout_helpers::{empty_note, page_header};

pub struct BrowseCtx<'a> {
    pub lang: ResolvedLang,
    pub pal: Palette,
    pub browse_target: &'a mut String,
    pub browse_state: &'a AsyncState<BrowsePage>,
    pub browse_from_cache: bool,
    pub session_expired: bool,
    pub auth_browser: BrowserKind,
    pub open_auth: &'a mut bool,
    pub play_queue: &'a PlayQueue,
    pub playlists: &'a [PlaylistSummary],
    pub sync_queue: &'a mut SyncQueue,
    pub artwork: &'a mut ArtworkCache,
    pub toast: &'a mut Option<ToastState>,
    pub cmd_tx: &'a Sender<WorkerCmd>,
}

/// Render Home (`FEmusic_home`), Explore, History, Artist, Album, or Browse shelf view.
pub fn show(ui: &mut egui::Ui, ctx: BrowseCtx<'_>) -> Vec<PlayAction> {
    let BrowseCtx {
        lang,
        pal,
        browse_target,
        browse_state,
        browse_from_cache,
        session_expired,
        auth_browser,
        open_auth,
        play_queue,
        playlists,
        sync_queue,
        artwork,
        toast,
        cmd_tx,
    } = ctx;
    let mut actions = Vec::new();
    let mut env = ShelfUiEnv {
        lang,
        playlists,
        sync_queue,
        artwork,
        toast,
        actions: &mut actions,
    };

    match browse_state {
        AsyncState::Idle => {
            render_continue_card(ui, play_queue, &mut env);
            if session_expired {
                render_import_session_prompt(ui, lang, auth_browser, open_auth, cmd_tx);
            } else {
                page_header(
                    ui,
                    &pal,
                    Some(Icon::Globe),
                    tr(lang, Key::BrowseKindHome),
                    |_| {},
                );
                empty_note(ui, &pal, tr(lang, Key::BrowseIntro));
                if ui.button(tr(lang, Key::BrowseLoadHome)).clicked() {
                    env.actions
                        .push(PlayAction::OpenBrowse(BROWSE_HOME.to_string()));
                }
            }
            return actions;
        }
        AsyncState::Loading(msg) => {
            render_continue_card(ui, play_queue, &mut env);
            page_header(
                ui,
                &pal,
                Some(Icon::Globe),
                tr(lang, Key::BrowseKindHome),
                |_| {},
            );
            render_skeleton_shelves(ui, msg);
            return actions;
        }
        AsyncState::Failed(err) => {
            async_banner(ui, None, Some(err.as_str()));
            if session_expired {
                render_import_session_prompt(ui, lang, auth_browser, open_auth, cmd_tx);
            } else if ui.button(tr(lang, Key::BrowseRetry)).clicked()
                && !browse_target.trim().is_empty()
            {
                env.actions
                    .push(PlayAction::OpenBrowse(browse_target.trim().to_string()));
            }
            return actions;
        }
        AsyncState::Ready(_) => {}
    }

    let Some(page) = browse_state.data() else {
        return actions;
    };

    if browse_from_cache {
        ui.small(tr(lang, Key::HomeCachedNotice));
    }

    egui::ScrollArea::vertical().show(ui, |ui| {
        if page.kind == BrowsePageKind::Home {
            render_continue_card(ui, play_queue, &mut env);
        }
        render_header(ui, lang, &pal, page, &mut env);
        ui.add_space(8.0);

        for (s_idx, section) in page.sections.iter().enumerate() {
            ui.group(|ui| {
                ui.horizontal(|ui| {
                    ui.heading(&section.title);
                    if let Some(bid) = &section.browse_id
                        && ui.button(tr(lang, Key::BrowseSeeAll)).clicked()
                    {
                        env.actions.push(PlayAction::OpenBrowseWithParams {
                            browse_id: bid.clone(),
                            params: section.browse_params.clone(),
                        });
                    }
                });
                if !section.cards.is_empty() {
                    egui::ScrollArea::horizontal()
                        .id_salt(("browse_shelf_h", &page.browse_id, s_idx))
                        .show(ui, |ui| {
                            ui.horizontal(|ui| {
                                for card in &section.cards {
                                    render_shelf_card(ui, card, &mut env);
                                }
                            });
                        });
                }
                if !section.tracks.is_empty() {
                    for (tidx, track) in section.tracks.iter().enumerate() {
                        render_track_row(ui, track, &section.tracks, tidx, &mut env);
                    }
                }
            });
            ui.add_space(6.0);
        }
        if let Some(token) = &page.continuation {
            ui.add_space(6.0);
            if ui.button(tr(lang, Key::BrowseLoadMore)).clicked() {
                let _ = cmd_tx.send(WorkerCmd::LoadBrowseContinuation {
                    browse_id: page.browse_id.clone(),
                    token: token.clone(),
                });
            }
        }
    });

    actions
}

fn render_header(
    ui: &mut egui::Ui,
    lang: ResolvedLang,
    pal: &Palette,
    page: &BrowsePage,
    env: &mut ShelfUiEnv<'_>,
) {
    let plain = page.thumbnail_url.is_none() && page.artists.is_empty();
    let refresh_label = tr(lang, Key::BrowseRefresh);
    if plain {
        // Home / Explore / History style pages: the shared page header carries the title and Refresh.
        let mut refresh = false;
        let title = crate::views::home_explore_nav::page_title(lang, &page.browse_id, &page.title);
        page_header(ui, pal, Some(Icon::Globe), title, |ui| {
            refresh = icon_text_button(ui, Icon::Refresh, refresh_label, 13.0, true).clicked();
        });
        if refresh {
            env.actions
                .push(PlayAction::OpenBrowse(page.browse_id.clone()));
        }
    }
    ui.horizontal(|ui| {
        if let Some(url) = &page.thumbnail_url {
            let (art_size, radius) = match page.kind {
                BrowsePageKind::Artist => (egui::vec2(112.0, 112.0), 56.0),
                BrowsePageKind::Album | BrowsePageKind::Playlist => {
                    (egui::vec2(112.0, 112.0), 12.0)
                }
                _ => (egui::vec2(84.0, 84.0), 8.0),
            };
            paint_art_box_rounded(ui, url, art_size, radius, env.artwork);
            ui.add_space(6.0);
        }
        ui.vertical(|ui| {
            ui.set_max_width(ui.available_width().min(660.0));
            if !plain {
                ui.horizontal(|ui| {
                    ui.heading(&page.title);
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if icon_text_button(ui, Icon::Refresh, refresh_label, 13.0, true).clicked()
                        {
                            env.actions
                                .push(PlayAction::OpenBrowse(page.browse_id.clone()));
                        }
                    });
                });
            }
            if !page.artists.is_empty() {
                ui.horizontal_wrapped(|ui| {
                    for (idx, artist) in page.artists.iter().enumerate() {
                        if idx > 0 {
                            ui.small(",");
                        }
                        if let Some(bid) = &artist.browse_id {
                            if ui.link(&artist.name).clicked() {
                                env.actions.push(PlayAction::OpenBrowse(bid.clone()));
                            }
                        } else {
                            ui.small(&artist.name);
                        }
                    }
                });
            }
            let kind_str = match page.kind {
                BrowsePageKind::Home => tr(lang, Key::BrowseKindHome),
                BrowsePageKind::Artist => tr(lang, Key::BrowseKindArtist),
                BrowsePageKind::Album => tr(lang, Key::BrowseKindAlbum),
                BrowsePageKind::Playlist => tr(lang, Key::BrowseKindPlaylist),
                BrowsePageKind::Unknown => tr(lang, Key::BrowseKindOther),
            };
            // The kind label only helps on art pages; plain pages are named by the nav row and header.
            if !plain && !kind_str.eq_ignore_ascii_case(&page.title) {
                ui.small(kind_str);
            }
            if let Some(sub) = &page.subtitle {
                render_collapsible_subtitle(ui, &page.browse_id, sub);
            }
            if !page.tracks.is_empty() {
                ui.horizontal_wrapped(|ui| {
                    if icon_text_button(ui, Icon::Play, tr(lang, Key::BrowsePlayAll), 13.0, true)
                        .clicked()
                    {
                        env.actions.push(PlayAction::PlayFromList {
                            tracks: page.tracks.clone(),
                            start_idx: 0,
                        });
                    }
                    if ui.button(tr(lang, Key::BrowseQueueAll)).clicked() {
                        for t in &page.tracks {
                            env.actions.push(PlayAction::AppendQueue(t.clone()));
                        }
                    }
                    let has_editable = env
                        .playlists
                        .iter()
                        .any(|p| p.access() == PlaylistAccess::EditableOwned);
                    if has_editable {
                        ui.menu_button(tr(lang, Key::BrowseStageAll), |ui| {
                            for dest in env
                                .playlists
                                .iter()
                                .filter(|p| p.access() == PlaylistAccess::EditableOwned)
                            {
                                if ui.button(&dest.title).clicked() {
                                    let count = page.tracks.len();
                                    let eid = env.sync_queue.push(StagedOp::AddTracks {
                                        playlist_id: dest.id.clone(),
                                        playlist_title: dest.title.clone(),
                                        tracks: page.tracks.clone(),
                                        allow_duplicates: false,
                                    });
                                    *env.toast = Some(ToastState::staged(
                                        tr(lang, Key::BrowseStagedFmt)
                                            .replacen("{}", &count.to_string(), 1)
                                            .replacen("{}", &dest.title, 1),
                                        Some(eid),
                                    ));
                                    ui.close_menu();
                                }
                            }
                        });
                    }
                });
            }
        });
    });
}
