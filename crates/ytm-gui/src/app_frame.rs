use chrono::Timelike;
use eframe::egui;

use crate::app::YtmGuiApp;
use crate::browser_launch::open_url_in_browser;
use crate::i18n::ResolvedLang;
use crate::navigation::apply_global_input;
use crate::playback_ops::{dispatch_play_actions, toggle_mute_state};
use crate::state::{AsyncState, InspectSortState, WorkerCmd};

pub(crate) fn sync_theme_and_input(
    ctx: &egui::Context,
    app: &mut YtmGuiApp,
    current_art_url: Option<&str>,
) -> bool {
    app.theme_state.dynamic_target = current_art_url.and_then(|url| app.artwork.accent_for(url));
    let dt = ctx.input(|i| i.unstable_dt);
    if app.theme_state.sync_and_apply(
        ctx,
        app.gui_config.theme_mode,
        app.gui_config.accent_palette,
        app.gui_config.dynamic_accent,
        app.gui_config.reduced_motion,
        dt,
        crate::theme::AccessibilityConfig {
            high_contrast: app.gui_config.high_contrast,
            font_scale: app.gui_config.font_scale,
        },
    ) {
        ctx.request_repaint();
    }
    app.status_bus.set_lang(app.lang());
    crate::views::tool_frame::stash_context(ctx, app.lang(), &app.theme_state.palette);
    // egui's own hover/collapse/scroll easing follows the same Reduced Motion switch.
    let anim = if app.gui_config.reduced_motion {
        0.0
    } else {
        1.0 / 12.0
    };
    if (ctx.style().animation_time - anim).abs() > f32::EPSILON {
        ctx.style_mut(|s| s.animation_time = anim);
    }
    let base_ppp = *app
        .base_pixels_per_point
        .get_or_insert_with(|| ctx.pixels_per_point());
    let modal_open = crate::overlays::has_blocking_modal(ctx, app);
    let overlay_blocking = modal_open
        || app.lightbox.is_open()
        || ctx.memory(|m| m.any_popup_open())
        || crate::interaction::context_menu_open_recently(ctx)
        || (app.search_controller.dropdown_open && app.search_bar_rect.is_positive());
    let space_reserved =
        !overlay_blocking && crate::views::inspect_actions::space_claims_inspect_row(ctx, app);
    crate::overlays::consume_top_escape_layer(ctx, app);
    let input_out = apply_global_input(
        ctx,
        base_ppp,
        &mut app.ui_scale,
        &mut app.active_tab,
        &mut app.selected_playlist_id,
        &mut app.focus_search_once,
        &mut app.sync_queue,
        &mut app.toast,
        &mut app.pending_modal,
        &mut app.nav_history,
    );
    persist_ui_scale(app);
    ytm_core::set_allow_lan_streams(app.gui_config.allow_lan_streams);
    if ctx.input(|i| (i.modifiers.ctrl || i.modifiers.mac_cmd) && i.key_pressed(egui::Key::Comma)) {
        app.active_tab = crate::state::GuiTab::Settings;
    }
    if input_out.toggle_palette {
        app.palette_open = !app.palette_open;
    }
    if input_out.toggle_sync_drawer {
        app.sync_drawer_open = !app.sync_drawer_open;
    }
    if input_out.trigger_sync {
        let lang = app.lang();
        crate::navigation::apply_sync_shortcut(
            overlay_blocking,
            app.active_tab,
            &mut app.sync_drawer_open,
            &app.sync_queue,
            &mut app.pending_modal,
            lang,
        );
    }
    if input_out.toggle_play_pause
        && !space_reserved
        && ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Space))
    {
        crate::transport::play_pause(app);
    }
    if input_out.toggle_mute {
        toggle_mute_state(app);
    }
    if input_out.toggle_mini_player {
        app.mini_player.open = !app.mini_player.open;
    }
    if input_out.open_ytm {
        app.open_current_track_in_youtube(false);
    }
    if input_out.open_ytm_at_time {
        app.open_current_track_in_youtube(true);
    }
    if let Some(entry) = input_out.nav_entry {
        crate::nav_history::apply_nav_entry_with_ctx(entry, app, Some(ctx));
    }
    if let Some(url) = app.pending_copy_url.take() {
        ctx.copy_text(url);
    }
    input_out.navigated_via_history
}

impl YtmGuiApp {
    pub(crate) fn render_player_bar_panel(
        &mut self,
        ctx: &egui::Context,
        lang: ResolvedLang,
        current_art: Option<&egui::TextureHandle>,
    ) -> Option<crate::views::player_bar::PlayerBarOutcome> {
        crate::views::player_bar::render_panel(self, ctx, lang, current_art)
    }

    pub(crate) fn drain_toast_to_bus(&mut self) {
        if let Some(t) = self.toast.take() {
            let now = self.now_ms();
            if t.offer_sync_link || t.undo_entry_id.is_some() {
                self.status_bus.push_staged(t.message, t.undo_entry_id, now);
            } else {
                self.status_bus.push_info(t.ok, t.message, now);
            }
        }
    }

    pub(crate) fn open_current_track_in_youtube(&mut self, with_timestamp: bool) {
        let Some(track) = self.play_queue.current_track() else {
            return;
        };
        let Some(vid) = track.video_id().filter(|v| !v.is_empty()) else {
            return;
        };
        let at_sec = with_timestamp.then(|| self.player.snapshot().position_sec.max(0.0) as u64);
        let url = crate::youtube_links::ytm_track_url(vid, at_sec);
        let browser = self.gui_config.preferred_external_browser.as_deref();
        if let Err(err) = open_url_in_browser(&url, browser) {
            let now = self.now_ms();
            self.status_bus
                .push_info(false, format!("Open browser failed: {err}"), now);
        }
    }
}

/// Renders dropdowns, modals, command palette, and schedules repaints.
pub(crate) fn finish_frame(
    app: &mut YtmGuiApp,
    ctx: &eframe::egui::Context,
    navigated_via_history: bool,
) {
    let palette = app.theme_state.palette;
    let lang = app.lang();
    let now_ms = app.now_ms();

    let prev_recent_len = app.gui_config.recent_searches.len();
    let prev_recent = app.gui_config.recent_searches.clone();
    let uses_youtube =
        crate::sidebar_mode::SourceScope::from_app_mode(app.gui_config.app_mode).uses_youtube();
    let playlists_for_dd = app.library.data().map(Vec::as_slice).unwrap_or(&[]);
    let dd_actions = crate::views::search_dropdown::show_search_dropdown(
        ctx,
        crate::views::search_dropdown::SearchDropdownCtx {
            anchor_rect: app.search_bar_rect,
            ctrl: &mut app.search_controller,
            palette: &palette,
            lang,
            catalog_query: &mut app.catalog_query,
            catalog_filter: app.catalog_filter,
            active_tab: &mut app.active_tab,
            recent_persisted: &mut app.gui_config.recent_searches,
            local_tracks: &app.local_lib.tracks,
            playlists: playlists_for_dd,
            playlist_cache: &app.playlist_cache,
            sync_queue: &app.sync_queue,
            radio: &app.radio,
            uses_youtube,
            no_account: app.no_account,
            offline_mode: app.offline_mode,
            selected_playlist_id: &mut app.selected_playlist_id,
            loading_playlists: &mut app.loading_playlists,
            now_ms,
            cmd_tx: &app.cmd_tx,
        },
    );
    if app.gui_config.recent_searches.len() != prev_recent_len
        || app.gui_config.recent_searches != prev_recent
    {
        let _ = app
            .cmd_tx
            .send(WorkerCmd::UpdateGuiConfig(app.gui_config.clone()));
    }
    if !dd_actions.is_empty() {
        dispatch_play_actions(dd_actions, app);
    }

    let playlists_slice = app.library.data().map(Vec::as_slice).unwrap_or(&[]);
    let pos_sec = app.player.snapshot().position_sec.max(0.0) as u64;
    let current_track_info = app.play_queue.current_track().map(|t| (t, pos_sec));
    crate::command_palette::show_command_palette(
        ctx,
        &mut app.palette_open,
        &mut app.palette_query,
        playlists_slice,
        &mut app.active_tab,
        &mut app.selected_playlist_id,
        &mut app.sync_drawer_open,
        &mut app.loading_playlists,
        &app.playlist_cache,
        app.export_fmt,
        &app.export_dir,
        current_track_info,
        app.gui_config.preferred_external_browser.as_deref(),
        &app.cmd_tx,
    );
    app.focus_search_once = false;
    if !navigated_via_history {
        crate::nav_history::record_current_view_with_ctx(app, Some(ctx));
    }

    crate::overlays::show_drop_prompt(
        ctx,
        &mut app.drop_prompt,
        &app.playlist_cache,
        &app.library,
        &mut app.sync_queue,
        &mut app.toast,
    );
    let lang = app.lang();
    crate::confirm_modal::show(ctx, lang, &mut app.pending_modal, &app.cmd_tx);
    crate::playlist_meta_modal::show_playlist_meta_modal(
        ctx,
        &mut app.meta_modal,
        &mut app.sync_queue,
        &mut app.toast,
    );
    let harvest_playlists = app.library.data().map(Vec::as_slice).unwrap_or(&[]);
    crate::views::artist_harvest::show_artist_harvest_modal(
        ctx,
        &mut app.artist_harvest_modal,
        harvest_playlists,
        &app.playlist_cache,
        &mut app.sync_queue,
        &mut app.toast,
    );
    crate::lightbox::show_lightbox(ctx, &mut app.lightbox, &mut app.artwork, &palette, lang);
    // Mode picker first: the first-run system check waits until a mode is chosen.
    crate::views::mode_picker::show(ctx, app);
    crate::views::system_check::show_modal(ctx, app);
    crate::views::splash::show_startup_splash(ctx, &palette, now_ms, app.gui_config.reduced_motion);

    // Drag-and-drop file/folder open (Task 28.4).
    let dropped: Vec<std::path::PathBuf> = ctx.input(|i| {
        i.raw
            .dropped_files
            .iter()
            .filter_map(|f| f.path.clone())
            .collect()
    });
    if !dropped.is_empty() {
        app.open_paths(dropped);
    }

    app.drain_toast_to_bus();
    app.open_youtube_if_shown();
    app.search_controller.send_catalog(&app.cmd_tx);
    crate::window_lifecycle::process_tray_and_close(ctx, app);
    crate::views::mini_player_view::show_mini_player_viewport(ctx, app);
    // After every list has marked its rows.
    crate::play_ahead::run(app, ctx);
    crate::last_view::remember(app, ctx);
    #[cfg(feature = "screenshot-harness")]
    if (!app.mini_player.open || ctx.embed_viewports())
        && crate::screenshot_seed::maybe_capture_screenshot(ctx, ctx)
    {
        app.explicit_quit = true;
    }

    if app.sync_queue.revision() != app.last_persisted_rev {
        app.mark_staged_persisted();
        let _ = app
            .cmd_tx
            .send(WorkerCmd::SaveStagedOps(app.sync_queue.entries().to_vec()));
    }

    let window_active =
        ctx.input(|i| i.viewport().minimized != Some(true) && i.viewport().focused != Some(false));
    app.player.set_window_active(window_active);

    let snap = app.player.snapshot();
    let is_playing = matches!(snap.state, crate::player::PlayerState::Playing { .. });
    if app.status_bus.current(now_ms).is_none()
        && let Some(phrase) = app
            .greeting_scheduler
            .maybe_pick(crate::greetings::GreetingContext {
                enabled: app.gui_config.greetings_enabled,
                is_playing,
                window_focused: window_active,
                now_ms,
                local_hour: chrono::Local::now().hour(),
                lang,
                rng_index: (now_ms / 1000) as usize,
            })
    {
        app.status_bus.push_greeting(phrase, now_ms);
    }

    // Paused playback and a message that stays up are not work: nothing on screen changes.
    let playing =
        snap.state.is_active() && !matches!(snap.state, crate::player::PlayerState::Paused { .. });
    let busy = app.batch_progress.is_some()
        || app.session.is_loading()
        || app.library.is_loading()
        || crate::account_view::in_progress(app.connect_stage)
        || !app.loading_playlists.is_empty()
        || playing;
    // Sent here, not by the Radio view: after a tab switch inside the debounce window the overdue
    // search would otherwise ask for a new frame forever. Every deadline below needs a consumer
    // that runs on every frame.
    if let Some((req_id, query)) = app.radio.take_due_global_search(std::time::Instant::now()) {
        let _ = app
            .cmd_tx
            .send(WorkerCmd::RadioSearchGlobal { req_id, query });
    }

    let now = std::time::Instant::now();
    let until = |at: std::time::Instant| at.saturating_duration_since(now);
    let search_due = [
        (uses_youtube && !app.no_account)
            .then(|| app.search_controller.due_in(now_ms))
            .flatten(),
        app.radio.pending_search_at.map(until),
    ];
    let wake = crate::frame_schedule::WakeUps {
        busy,
        // The Mini Player's clock is on screen even when the main window is not.
        window_active: window_active || (app.mini_player.open && playing),
        status_expiry: app.status_bus.next_expiry_in(now_ms),
        stream_retry: snap.retry_at.map(until),
        search_due: search_due.into_iter().flatten().min(),
    };
    if let Some(after) = wake.next() {
        crate::win_hidden_pump::repaint_after(ctx, after);
    }
    crate::win_hidden_pump::end_frame(ctx);
}

/// Another playlist was opened: selection and sorting belong to the old one.
pub(crate) fn reset_playlist_tools(app: &mut YtmGuiApp) {
    app.reveal
        .clear_unless_playlist(app.selected_playlist_id.as_deref());
    app.inspect_selected.clear();
    app.inspect_last_clicked = None;
    app.inspect_focused_row = None;
    app.inspect_sort = InspectSortState::default();
}

/// Clear Studio results whenever the selected playlist differs from the one they belong to, however
/// it was changed. A result still on its way is dropped, so no tool may stay in its loading state.
pub(crate) fn sync_studio_playlist(app: &mut YtmGuiApp) {
    if app.studio_playlist_id == app.selected_playlist_id {
        return;
    }
    app.studio_playlist_id = app.selected_playlist_id.clone();
    app.dedupe_plan = AsyncState::Idle;
    app.dedupe_ui.reset_for_new_plan();
    app.smart_route_state.plan_state = AsyncState::Idle;
    app.sort_plan = AsyncState::Idle;
    app.health_report = AsyncState::Idle;
    app.genre_plan = AsyncState::Idle;
}

/// Write a changed interface scale (keyboard zoom or Settings) to `config.toml` through the worker.
fn persist_ui_scale(app: &mut YtmGuiApp) {
    if (app.ui_scale - app.gui_config.ui_scale).abs() > 0.001 {
        app.gui_config.ui_scale = app.ui_scale;
        let _ = app
            .cmd_tx
            .send(WorkerCmd::UpdateGuiConfig(app.gui_config.clone()));
    }
}
