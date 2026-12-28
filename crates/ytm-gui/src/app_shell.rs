//! V2 application shell layout (`eframe::App::update` extracted from `app.rs`).
//! Enforces the player contract: top bar, side panels, and central panel are laid out first,
//! and `render_player_bar_panel` is invoked strictly afterward.

use eframe::egui;

use crate::app::YtmGuiApp;
use crate::command_palette::FocusPane;
use crate::navigation::show_status_bar;
use crate::playback_ops::{
    PlayAction, apply_player_bar_outcome, dispatch_play_actions, poll_track_end_advance,
};
use crate::sidebar::{self, SidebarCtx, SidebarOutcome};
use crate::sidebar_mode::{
    SIDEBAR_DRAWER_WIDTH, SIDEBAR_RESIZE_MAX, SIDEBAR_RESIZE_MIN, SidebarMode, SourceScope,
    running_downloads_count, sidebar_mode_for,
};
use crate::tab_router::show_central_panel;
use crate::tokens;
use crate::top_bar::{TopBarCtx, show_top_bar};
use crate::views;

/// Render one full application frame with the V2 calm navigation shell.
pub(crate) fn update(app: &mut YtmGuiApp, ctx: &egui::Context) {
    if !app.first_frame_logged {
        app.first_frame_logged = true;
        tracing::info!("First egui frame rendered");
        ctx.send_viewport_cmd(egui::ViewportCommand::Visible(true));
        ctx.send_viewport_cmd(egui::ViewportCommand::Focus);
        ctx.request_repaint();
    }
    app.drain_events();
    poll_track_end_advance(app);

    let current_art_url = app.play_queue.current_art_url();
    let current_art = current_art_url
        .as_deref()
        .and_then(|url| app.artwork.texture_for(ctx, url).cloned());
    let navigated_via_history =
        crate::app_frame::sync_theme_and_input(ctx, app, current_art_url.as_deref());
    let lang = app.lang();
    crate::transport::poll_os_media_bridge(app);
    // Keep the hidden-window early return intact (Windows tray/minimized pump).
    if crate::win_hidden_pump::hidden() {
        crate::app_events::finish_frame(app, ctx, navigated_via_history);
        return;
    }

    let now_ms = app.now_ms();
    let palette = app.theme_state.palette;
    let screen_w = ctx.screen_rect().width();
    let sidebar_mode = sidebar_mode_for(screen_w, app.gui_config.nav_collapsed);
    if sidebar_mode != SidebarMode::Drawer && app.sidebar_ui.drawer_open {
        app.sidebar_ui.drawer_open = false;
    }
    let scope = SourceScope::from_app_mode(app.gui_config.app_mode);
    let uses_youtube = scope.uses_youtube() || app.active_tab.requires_account();

    let mut account_click = None;
    let mut pending_nav = None;
    let account = app.account_view();
    let system = crate::system_status::for_frame(app, ctx);
    let top_frame = egui::Frame::NONE
        .fill(palette.bg_canvas)
        .inner_margin(egui::Margin::symmetric(12, 8));
    egui::TopBottomPanel::top("top_bar")
        .exact_height(tokens::TOP_BAR_HEIGHT)
        .frame(top_frame)
        .show_separator_line(false)
        .show(ctx, |ui| {
            app.search_bar_rect = show_top_bar(
                ui,
                TopBarCtx {
                    lang,
                    palette: &palette,
                    sidebar_mode,
                    sidebar_drawer_open: &mut app.sidebar_ui.drawer_open,
                    uses_youtube,
                    search_youtube: scope.uses_youtube() && !app.no_account,
                    account,
                    account_click: &mut account_click,
                    session: &app.session,
                    active_tab: &mut app.active_tab,
                    selected_playlist_id: &mut app.selected_playlist_id,
                    nav_history: &mut app.nav_history,
                    pending_nav: &mut pending_nav,
                    ui_scale: &mut app.ui_scale,
                    gui_config: &mut app.gui_config,
                    search_controller: &mut app.search_controller,
                    catalog_query: &mut app.catalog_query,
                    catalog_filter: app.catalog_filter,
                    focus_search_once: app.focus_search_once,
                    status_bus: &mut app.status_bus,
                    sync_queue: &mut app.sync_queue,
                    sync_drawer_open: &mut app.sync_drawer_open,
                    system: &system,
                    now_ms,
                    cmd_tx: &app.cmd_tx,
                },
            );
        });
    app.on_account_click(account_click);
    let nav_hit = crate::nav_history::finish_top_bar_nav(app, pending_nav, navigated_via_history);

    if app.batch_progress.is_some() {
        egui::TopBottomPanel::bottom("status_bar").show(ctx, |ui| {
            show_status_bar(
                ui,
                app.batch_progress.as_ref(),
                app.active_job_id,
                &app.cmd_tx,
            );
        });
    }

    app.focus_pane = if app.pending_modal.is_some()
        || app.meta_modal.is_some()
        || app.artist_harvest_modal.is_some()
        || app.palette_open
        || app.lightbox.is_open()
    {
        FocusPane::Modal
    } else if app.sync_drawer_open || app.right_drawer.is_open() {
        FocusPane::Drawer
    } else {
        FocusPane::MainTable
    };

    let prev_selected = app.selected_playlist_id.clone();
    // Ctrl+F and `/` focus the single top-bar search field instead of stealing focus to the sidebar.
    let focus_sidebar = false;
    let running_dl = running_downloads_count(&app.media_dl.jobs);
    let mut sidebar_out = SidebarOutcome::default();

    // Expanded or Rail sidebar: borderless, transparent/canvas-matched, full height beside player.
    match sidebar_mode {
        SidebarMode::Expanded => {
            let side_frame = egui::Frame::NONE
                .fill(palette.bg_canvas)
                .inner_margin(egui::Margin {
                    left: 8,
                    right: 6,
                    top: 8,
                    bottom: 0,
                });
            egui::SidePanel::left("library_sidebar_v2")
                .frame(side_frame)
                .show_separator_line(false)
                .default_width(tokens::SIDEBAR_V2_WIDTH)
                .width_range(SIDEBAR_RESIZE_MIN..=SIDEBAR_RESIZE_MAX)
                .show(ctx, |ui| {
                    sidebar_out = render_sidebar(
                        app,
                        ui,
                        SidebarMode::Expanded,
                        scope,
                        &palette,
                        focus_sidebar,
                        running_dl,
                    );
                });
        }
        SidebarMode::Rail => {
            let rail_frame = egui::Frame::NONE
                .fill(palette.bg_canvas)
                .inner_margin(egui::Margin {
                    left: 8,
                    right: 8,
                    top: 8,
                    bottom: 0,
                });
            egui::SidePanel::left("library_sidebar_v2")
                .frame(rail_frame)
                .show_separator_line(false)
                .resizable(false)
                .exact_width(tokens::SIDEBAR_RAIL)
                .show(ctx, |ui| {
                    sidebar_out = render_sidebar(
                        app,
                        ui,
                        SidebarMode::Rail,
                        scope,
                        &palette,
                        focus_sidebar,
                        running_dl,
                    );
                });
        }
        SidebarMode::Drawer => {}
    }

    if app.sync_drawer_open {
        egui::SidePanel::right("sync_staging_drawer")
            .default_width(360.0)
            .min_width(280.0)
            .max_width(520.0)
            .show(ctx, |ui| {
                views::sync::show(
                    ui,
                    lang,
                    &mut app.sync_queue,
                    &mut app.pending_modal,
                    &mut app.toast,
                );
            });
    } else {
        crate::right_drawer::show_right_drawer(ctx, app, lang);
    }

    let central_frame = egui::Frame::NONE
        .fill(palette.bg_canvas)
        .inner_margin(egui::Margin {
            left: 16,
            right: 16,
            top: 8,
            bottom: 0,
        });
    egui::CentralPanel::default()
        .frame(central_frame)
        .show(ctx, |ui| {
            show_central_panel(ui, app);
        });

    // Player contract: invoke render_player_bar_panel strictly AFTER all side panels and
    // CentralPanel so lane 2B's floating player centers itself over ctx.available_rect().
    if let Some(out) = app.render_player_bar_panel(ctx, lang, current_art.as_ref()) {
        apply_player_bar_outcome(out, app);
    }

    // Narrow-window (< 700 pt) floating sidebar drawer overlay.
    if sidebar_mode == SidebarMode::Drawer && app.sidebar_ui.drawer_open {
        let drawer_out = show_drawer_overlay(app, ctx, scope, &palette, focus_sidebar, running_dl);
        if drawer_out.picked_destination {
            app.sidebar_ui.drawer_open = false;
        }
        if drawer_out.shuffle_playlist_id.is_some() || drawer_out.open_browse.is_some() {
            sidebar_out = drawer_out;
        }
    }

    if let Some(browse_id) = sidebar_out.open_browse {
        dispatch_play_actions(vec![PlayAction::OpenBrowse(browse_id)], app);
    }
    if let Some(pl_id) = sidebar_out.shuffle_playlist_id {
        crate::playback_favorites::handle_sidebar_shuffle_play(pl_id, app);
    }
    if prev_selected != app.selected_playlist_id {
        crate::app_frame::reset_playlist_tools(app);
    }
    crate::app_frame::sync_studio_playlist(app);

    crate::app_events::finish_frame(app, ctx, nav_hit);
}

fn render_sidebar(
    app: &mut YtmGuiApp,
    ui: &mut egui::Ui,
    mode: SidebarMode,
    scope: SourceScope,
    palette: &crate::theme::Palette,
    focus_filter: bool,
    running_downloads: usize,
) -> SidebarOutcome {
    let lang = app.lang();
    sidebar::show(
        ui,
        &mut SidebarCtx {
            lang,
            palette,
            mode,
            scope,
            ui_state: &mut app.sidebar_ui,
            library: &app.library,
            sidebar_filter: &mut app.sidebar_filter,
            search_mode: &mut app.sidebar_search_mode,
            drag_mode: app.drag_mode,
            new_playlist_title: &mut app.new_playlist_title,
            browse_target: &mut app.browse_target,
            local_sub_view: &mut app.local_lib.sub_view,
            selected_playlist_id: &mut app.selected_playlist_id,
            loading_playlists: &mut app.loading_playlists,
            playlist_cache: &mut app.playlist_cache,
            draft_cache: &mut app.draft_cache,
            sync_queue: &mut app.sync_queue,
            split_state: &mut app.split_state,
            set_form: &mut app.set_form,
            active_tab: &mut app.active_tab,
            sync_drawer_open: &mut app.sync_drawer_open,
            drop_prompt: &mut app.drop_prompt,
            meta_modal: &mut app.meta_modal,
            pending_modal: &mut app.pending_modal,
            toast: &mut app.toast,
            focus_filter,
            focused_idx: &mut app.sidebar_focused_idx,
            running_downloads,
            mode_picker_open: &mut app.mode_picker_open,
            cfg: &app.gui_config,
            no_account: app.no_account,
            cmd_tx: &app.cmd_tx,
        },
    )
}

fn show_drawer_overlay(
    app: &mut YtmGuiApp,
    ctx: &egui::Context,
    scope: SourceScope,
    palette: &crate::theme::Palette,
    focus_filter: bool,
    running_downloads: usize,
) -> SidebarOutcome {
    if !crate::interaction::escape_reserved_for_menu(ctx)
        && ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Escape))
    {
        app.sidebar_ui.drawer_open = false;
        return SidebarOutcome::default();
    }
    let screen = ctx.screen_rect();
    let top = screen.top() + tokens::TOP_BAR_HEIGHT;
    let body_rect = egui::Rect::from_min_max(egui::pos2(screen.left(), top), screen.max);
    let mut close_backdrop = false;
    egui::Area::new(egui::Id::new("sidebar_drawer_backdrop"))
        .order(egui::Order::Middle)
        .fixed_pos(body_rect.min)
        .show(ctx, |ui| {
            let resp = ui.allocate_response(body_rect.size(), egui::Sense::click());
            ui.painter()
                .rect_filled(body_rect, 0.0, egui::Color32::from_black_alpha(120));
            if resp.clicked() {
                close_backdrop = true;
            }
        });

    let drawer_w = SIDEBAR_DRAWER_WIDTH.min(screen.width() - 32.0).max(160.0);
    let mut out = SidebarOutcome::default();
    egui::Area::new(egui::Id::new("sidebar_drawer_overlay"))
        .order(egui::Order::Foreground)
        .fixed_pos(body_rect.min)
        .show(ctx, |ui| {
            egui::Frame::NONE
                .fill(palette.bg_elevated)
                .stroke(egui::Stroke::new(1.0_f32, palette.border_subtle))
                .inner_margin(egui::Margin::symmetric(8, 8))
                .show(ui, |ui| {
                    ui.set_width(drawer_w);
                    ui.set_height((body_rect.height() - 16.0).max(120.0));
                    out = render_sidebar(
                        app,
                        ui,
                        SidebarMode::Drawer,
                        scope,
                        palette,
                        focus_filter,
                        running_downloads,
                    );
                });
        });

    if close_backdrop {
        app.sidebar_ui.drawer_open = false;
    }
    out
}
