use eframe::egui;

use crate::app::YtmGuiApp;
use crate::i18n::{Key, tr};
use crate::playback_ops::{PlayAction, dispatch_play_actions};
use crate::state::{AsyncState, GuiTab, SidebarSearchMode, WorkerCmd};
use crate::tab_bar::show_tab_bar;
use crate::views;

pub fn show_central_panel(ui: &mut egui::Ui, app: &mut YtmGuiApp) {
    let sync_len = app.sync_queue.len();
    let pal = app.theme_state.palette;
    let lang = app.lang();
    if app.active_tab == GuiTab::Browse
        && app.browse_target != ytm_core::BROWSE_LIKED_ALBUMS
        && views::home_explore_nav::HOME_TABS
            .iter()
            .any(|(id, _)| *id == app.browse_target)
    {
        match views::home_explore_nav::show(ui, &pal, lang, app.active_tab, &app.browse_target) {
            Some(views::home_explore_nav::NavPick::Browse(id)) => {
                dispatch_play_actions(vec![PlayAction::OpenBrowse(id.to_string())], app);
            }
            Some(views::home_explore_nav::NavPick::Tab(tab)) => app.active_tab = tab,
            None => {}
        }
    } else if app.active_tab != GuiTab::Browse
        && !matches!(app.active_tab, GuiTab::Search | GuiTab::QueueLyrics)
    {
        show_tab_bar(ui, &pal, lang, &mut app.active_tab, sync_len);
    }

    // No credentials: YouTube-backed tabs show a connect card instead of error banners.
    // Any other account problem, or a running connect, shows as a slim strip above the content.
    if app.active_tab.requires_account() {
        let lang = app.lang();
        let view = app.account_view();
        if app.no_account {
            let action = views::connect_account::show(ui, lang, view, &mut app.active_tab);
            if let Some(action) = action {
                app.run_account_action(action);
            }
            return;
        }
        if view.needs_strip() {
            let palette = app.theme_state.palette;
            if let Some(action) = views::account_strip::status_row(ui, lang, &palette, view) {
                app.run_account_action(action);
            }
            ui.separator();
        }
    }

    let sel_id = app.selected_playlist_id.as_deref();
    let draft_active = sel_id.and_then(|id| {
        app.draft_cache
            .get_or_compute(id, &app.sync_queue, &app.playlist_cache)
    });

    let mut pending_actions = Vec::new();
    match app.active_tab {
        GuiTab::Browse => {
            if matches!(app.browse_state, AsyncState::Idle) && app.session.data().is_some() {
                app.browse_state =
                    AsyncState::Loading(tr(app.lang(), Key::BrowseLoading).to_string());
                let _ = app.cmd_tx.send(WorkerCmd::LoadBrowse {
                    browse_id: app.browse_target.clone(),
                    params: None,
                });
            }
            let lang = app.lang();
            views::browse_rows::RowListContext::stash_for_browse(ui.ctx(), app);
            let playlists = app.library.data().map(Vec::as_slice).unwrap_or(&[]);
            pending_actions = views::browse::show(
                ui,
                views::browse::BrowseCtx {
                    lang,
                    pal: app.theme_state.palette,
                    browse_target: &mut app.browse_target,
                    browse_state: &app.browse_state,
                    browse_from_cache: app.browse_from_cache,
                    play_queue: &app.play_queue,
                    playlists,
                    sync_queue: &mut app.sync_queue,
                    artwork: &mut app.artwork,
                    toast: &mut app.toast,
                    cmd_tx: &app.cmd_tx,
                },
            );
            views::browse_rows::RowListContext::clear(ui.ctx());
        }
        GuiTab::Radio => {
            views::radio::show(ui, app);
        }
        GuiTab::LocalLibrary => {
            views::local_library::show(ui, app);
        }
        GuiTab::Watch => {
            views::watch::show(ui, app);
        }
        GuiTab::Download => {
            views::download::show(ui, app);
        }
        GuiTab::Search => {
            let lang = app.lang();
            views::browse_rows::RowListContext::stash_for_search(ui.ctx(), app);
            let playlists = app.library.data().map(Vec::as_slice).unwrap_or(&[]);
            pending_actions = views::search::show(
                ui,
                lang,
                &mut app.catalog_query,
                &mut app.catalog_filter,
                &mut app.catalog_results,
                &mut app.search_controller,
                playlists,
                &mut app.sync_queue,
                &mut app.artwork,
                &mut app.toast,
                &app.cmd_tx,
            );
            views::browse_rows::RowListContext::clear(ui.ctx());
        }
        GuiTab::QueueLyrics => {
            pending_actions = views::queue_lyrics::show(ui, app);
        }
        GuiTab::Inspector => {
            // A long playlist still loading: show what has arrived, without any edit action.
            let searching_all = app.sidebar_search_mode == SidebarSearchMode::AllTracks
                && !app.sidebar_filter.trim().is_empty();
            let preview = sel_id
                .filter(|_| draft_active.is_none() && !searching_all)
                .and_then(|id| app.draft_cache.preview(id))
                .map(|p| std::sync::Arc::clone(&p.playlist));
            if let Some(page) = preview {
                let lang = app.lang();
                if let Some(start_idx) = views::playlist_preview::show(ui, lang, &page) {
                    let tracks = page.tracks.clone();
                    let origin = crate::play_origin::ListOrigin::YouTubePlaylist {
                        playlist_id: page.id.clone(),
                    };
                    let play = PlayAction::PlayFromOrigin {
                        tracks,
                        origin,
                        start_idx,
                    };
                    dispatch_play_actions(vec![play], app);
                    let list = app.play_queue.list_id();
                    if let Some(id) = app.selected_playlist_id.as_deref() {
                        app.draft_cache.preview_played(id, list);
                    }
                }
            } else if searching_all {
                let playlists = app.library.data().map(Vec::as_slice).unwrap_or(&[]);
                pending_actions = views::repertoire_tree::show(
                    ui,
                    &mut app.sidebar_filter,
                    &mut app.sidebar_search_mode,
                    playlists,
                    &app.library,
                    &mut app.loading_playlists,
                    &app.playlist_cache,
                    &mut app.sync_queue,
                    &mut app.repertoire_tree,
                    &mut app.drag_mode,
                    &mut app.selected_playlist_id,
                    &mut app.active_tab,
                    &mut app.drop_prompt,
                    &mut app.pending_modal,
                    &mut app.toast,
                    &app.cmd_tx,
                );
            } else {
                let playlists = app.library.data().map(Vec::as_slice).unwrap_or(&[]);
                let is_loading = sel_id.is_some_and(|id| app.loading_playlists.contains(id));
                let load_err = sel_id
                    .and_then(|id| app.playlist_errors.get(id))
                    .map(String::as_str);
                let lang = app.lang();
                let pal = app.theme_state.palette;
                let snap = app.player.snapshot();
                let playing = views::inspect_rows::PlayingRowCtx {
                    origin: app.play_queue.current_origin(),
                    video_id: app
                        .play_queue
                        .current_track()
                        .and_then(crate::media_source::PlayableItem::video_id),
                    is_playing: matches!(snap.state, crate::player::PlayerState::Playing { .. }),
                };
                let manifest = sel_id.and_then(|id| app.playlist_manifests.get(id));
                pending_actions = views::inspect::show(
                    ui,
                    lang,
                    &pal,
                    playing,
                    draft_active.as_ref(),
                    manifest,
                    &mut app.selected_playlist_id,
                    is_loading,
                    load_err,
                    playlists,
                    &app.library,
                    &mut app.loading_playlists,
                    &mut app.playlist_cache,
                    &mut app.draft_cache,
                    &mut app.sync_queue,
                    &mut app.inspect_sort,
                    &mut app.inspect_selected,
                    &mut app.inspect_last_clicked,
                    &mut app.inspect_focused_row,
                    &mut app.inspect_jump_input,
                    &mut app.inspect_search,
                    &mut app.ytm_query,
                    &app.search_results,
                    &mut app.export_dir,
                    &mut app.export_fmt,
                    &mut app.split_state,
                    &mut app.drop_prompt,
                    &mut app.meta_modal,
                    &mut app.artwork,
                    &mut app.toast,
                    app.focus_search_once,
                    &mut app.reveal,
                    &mut app.gui_config,
                    &app.cmd_tx,
                );
            }
        }
        GuiTab::Dedupe => {
            let lang = app.lang();
            let manifest = sel_id.and_then(|id| app.playlist_manifests.get(id));
            pending_actions = views::dedupe::show(
                ui,
                views::dedupe::DedupeViewCtx {
                    lang,
                    active_playlist: draft_active.as_deref(),
                    manifest,
                    selected_playlist_id: sel_id,
                    form: &mut app.dedupe_form,
                    plan_state: &mut app.dedupe_plan,
                    ui_state: &mut app.dedupe_ui,
                    sync_queue: &mut app.sync_queue,
                    toast: &mut app.toast,
                    cmd_tx: &app.cmd_tx,
                },
            );
        }
        GuiTab::SmartRoute => {
            let lang = app.lang();
            let manifest = sel_id.and_then(|id| app.playlist_manifests.get(id));
            pending_actions = views::smart_route::show(
                ui,
                views::smart_route::SmartRouteViewCtx {
                    lang,
                    active_playlist: draft_active.as_deref(),
                    manifest,
                    playlist_cache: &app.playlist_cache,
                    state: &mut app.smart_route_state,
                    sync_queue: &mut app.sync_queue,
                    toast: &mut app.toast,
                    cmd_tx: &app.cmd_tx,
                },
            );
        }
        GuiTab::Sort => {
            let manifest = sel_id.and_then(|id| app.playlist_manifests.get(id));
            views::sort::show(
                ui,
                draft_active.as_deref(),
                manifest,
                sel_id,
                &mut app.sort_form,
                &mut app.sort_plan,
                &app.playlist_cache,
                &mut app.sync_queue,
                &mut app.toast,
                &app.cmd_tx,
            );
        }
        GuiTab::SetOps => {
            let playlists = app.library.data().map(Vec::as_slice).unwrap_or(&[]);
            pending_actions = views::set_ops::show(
                ui,
                playlists,
                &app.playlist_manifests,
                &mut app.set_form,
                &mut app.set_plan,
                &mut app.sync_queue,
                &mut app.toast,
                &app.cmd_tx,
            );
        }
        GuiTab::Health => {
            let manifest = sel_id.and_then(|id| app.playlist_manifests.get(id));
            pending_actions = views::health::show(
                ui,
                draft_active.as_deref(),
                manifest,
                sel_id,
                &mut app.health_form,
                &mut app.health_report,
                &mut app.sync_queue,
                &mut app.toast,
                &app.cmd_tx,
            );
        }
        GuiTab::GenreSplit => {
            let playlists = app.library.data().map(Vec::as_slice).unwrap_or(&[]);
            views::genre_split::show_genre_split(
                ui,
                views::genre_split::GenreSplitViewCtx {
                    playlists,
                    selected_playlist_id: &mut app.selected_playlist_id,
                    form: &mut app.genre_form,
                    plan_state: &mut app.genre_plan,
                    batch_progress: app.batch_progress.as_ref(),
                    sync_queue: &mut app.sync_queue,
                    pending_modal: &mut app.pending_modal,
                    toast: &mut app.toast,
                    cmd_tx: &app.cmd_tx,
                },
            );
        }
        GuiTab::Snapshots => {
            // The list is local; ask for it on first visit instead of waiting for "Refresh".
            if matches!(app.snapshots, AsyncState::Idle) {
                app.snapshots = AsyncState::Loading(String::new());
                let _ = app.cmd_tx.send(WorkerCmd::RefreshSnapshots);
            }
            views::genres_snapshots::show_snapshots(
                ui,
                &app.snapshots,
                &mut app.snapshot_detail,
                &app.playlist_cache,
                &mut app.sync_queue,
                &mut app.toast,
                &app.cmd_tx,
            );
        }
        GuiTab::Sync => views::sync::show(
            ui,
            lang,
            &mut app.sync_queue,
            &mut app.pending_modal,
            &mut app.toast,
        ),
        GuiTab::Auth => {
            let lang = app.lang();
            let snap = app.player.snapshot();
            let pending_quality = snap
                .state
                .is_active()
                .then_some(snap.pending_configure)
                .flatten();
            let view = app.account_view();
            let (apply_now, account_action) = views::auth::show(
                ui,
                lang,
                (&app.session, view),
                views::auth::ImportFields {
                    raw_input: &mut app.auth_raw_input,
                    browser: &mut app.auth_browser,
                    import_error: &mut app.auth_import_error,
                },
                views::auth::AuthAudioConfig {
                    quality: &mut app.audio_quality,
                    cookie_bridge_active: app.cookie_bridge_active,
                    pending_quality,
                    pal: app.theme_state.palette,
                },
                &app.cmd_tx,
            );
            if apply_now {
                app.player.apply_pending_configure();
            }
            if let Some(action) = account_action {
                app.run_account_action(action);
            }
        }
        GuiTab::Settings => {
            let lang = app.lang();
            let pal = app.theme_state.palette;
            let mut open_mode_picker = false;
            if views::settings::show(
                ui,
                lang,
                &pal,
                &mut app.gui_config,
                &app.cmd_tx,
                &mut open_mode_picker,
                &mut app.ui_scale,
            ) {
                let _ = app.cmd_tx.send(crate::state::WorkerCmd::DetectDeps);
                app.system_check_open = true;
            }
            if open_mode_picker {
                app.mode_picker_open = true;
            }
            app.mutation_policy = app.gui_config.mutation_policy;
        }
    }

    if !pending_actions.is_empty() {
        dispatch_play_actions(pending_actions, app);
    }
}
