pub mod account_state;
mod account_view;
pub mod app;
pub mod app_events;
pub mod app_events_browse;
pub mod app_events_media;
pub mod app_frame;
mod app_shell;
pub mod artwork;
pub mod artwork_hires;
pub mod audio_fx;
pub mod auth_store;
pub mod bar_layout;
#[doc(hidden)]
pub mod bench_scenes;
pub mod brand;
pub mod browser_launch;
pub mod command_palette;
pub mod contracts;
mod cookie_errors;
pub mod dep_check;
pub mod dep_installer;
pub mod dep_paths;
mod dep_probe;
pub mod draft_cache;
mod ext_bridge;
pub mod flags;
mod fonts;
pub mod greetings;
pub mod gui_config;
pub mod i18n;
pub mod icons;
pub mod interaction;
pub mod lastfm;
pub mod lightbox;
pub mod local_state;
// Only the stderr sink uses it (Linux and Windows debug builds); the file sink redacts itself.
#[cfg(test)]
mod app_idle_tests;
#[cfg(test)]
mod app_startup_tests;
mod browser_import;
mod confirm_modal;
mod frame_schedule;
mod last_view;
#[cfg(any(test, debug_assertions, not(target_os = "windows")))]
mod log_redact;
mod log_ring;
pub mod logging;
pub mod media_controls;
pub mod media_dl_state;
pub mod media_source;
pub mod mini_player;
mod nav_history;
pub mod navigation;
mod notices;
pub mod notifications;
pub mod overlays;
mod play_ahead;
mod play_intent;
pub mod play_latency;
pub mod play_origin;
pub mod play_queue;
pub mod play_queue_types;
pub mod playback_favorites;
pub mod playback_ops;
pub mod playback_retry;
pub mod player;
pub mod player_ipc;
mod player_ipc_channel;
pub mod player_preload;
mod player_resolve;
mod player_target;
pub mod playlist_meta_modal;
pub mod process_util;
pub mod radio_context;
pub mod radio_state;
mod radio_vet;
pub mod reveal;
pub mod right_drawer;
#[cfg(feature = "screenshot-harness")]
pub mod screenshot_scenes;
#[cfg(feature = "screenshot-harness")]
pub mod screenshot_seed;
pub mod search_controller;
mod shell_icons;
#[cfg(test)]
mod shell_layout_tests;
pub mod shortcuts;
pub mod shutdown_guard;
pub mod sidebar;
mod sidebar_controls;
pub mod sidebar_mode;
mod sidebar_nav;
mod sidebar_playlist_menu;
pub mod sidebar_playlists;
mod sidebar_row;
pub mod single_instance;
pub mod state;
pub mod status_bus;
pub mod status_ribbon;
mod status_ribbon_popup;
#[cfg(any(test, feature = "screenshot-harness"))]
mod studio_demo;
pub mod studio_menu;
mod studio_router;
mod sync_op_text;
pub mod sync_queue;
mod system_status;
pub mod tab_bar;
pub mod tab_router;
mod text_match;
pub mod theme;
pub mod theme_accent;
pub mod theme_detect;
mod theme_palette;
pub mod tokens;
pub mod top_bar;
mod transport;
pub mod tray;
#[cfg(target_os = "linux")]
mod tray_linux;
#[cfg(windows)]
mod tray_windows;
pub mod views;
mod win_audio_session;
#[cfg(windows)]
pub mod win_clipboard;
mod win_hidden_pump;
pub mod win_reveal;
pub mod window_lifecycle;
pub mod worker;
pub mod worker_auth;
mod worker_auth_finish;
mod worker_bootstrap;
mod worker_config;
pub mod worker_events;
pub mod worker_exec;
pub mod worker_index;
pub mod worker_local;
mod worker_lyrics;
pub mod worker_media;
pub mod worker_media_dl;
pub mod worker_msgs;
pub mod worker_plans;
pub mod worker_radio;
mod worker_radio_vet;
pub mod worker_torrent;
pub mod youtube_links;

use std::ffi::OsStr;
use std::sync::Arc;

use anyhow::Result;
use eframe::egui;

use crate::app::YtmGuiApp;

/// Wayland Mesa EGL `eglSwapBuffers` with `vsync: true` blocks the main thread on `wl_surface.frame`
/// whenever the window is hidden/occluded on another workspace, triggering compositor ANR dialogs.
fn should_enable_vsync(wayland_display: Option<&OsStr>) -> bool {
    !(cfg!(target_os = "linux") && wayland_display.is_some_and(|v| !v.is_empty()))
}

/// Launch the Dalga desktop GUI application.
pub fn run() -> Result<()> {
    // Demo scenes save their fake queue and staged edits like real ones: never into a real profile.
    #[cfg(feature = "screenshot-harness")]
    if std::env::var_os("DALGA_PREVIEW_SCENE").is_some()
        && std::env::var_os("DALGA_DATA_ROOT").is_none_or(|v| v.is_empty())
    {
        anyhow::bail!("DALGA_PREVIEW_SCENE needs DALGA_DATA_ROOT set to a scratch folder");
    }
    let mut viewport = egui::ViewportBuilder::default()
        .with_app_id("dalga")
        .with_visible(true)
        .with_inner_size([1280.0, 820.0])
        .with_min_inner_size([560.0, 480.0])
        .with_title(brand::WINDOW_TITLE);
    // Screenshot/preview harness only: fixed viewport size so captures are deterministic.
    #[cfg(feature = "screenshot-harness")]
    if let Ok(size) = std::env::var("DALGA_PREVIEW_SIZE") {
        if let Some((w, h)) = size
            .split_once('x')
            .and_then(|(w, h)| Some((w.trim().parse::<f32>().ok()?, h.trim().parse::<f32>().ok()?)))
        {
            viewport = viewport.with_inner_size([w, h]);
        }
    }
    if let Some(icon) = brand::load_window_icon() {
        viewport = viewport.with_icon(Arc::new(icon));
    }

    let options = eframe::NativeOptions {
        vsync: should_enable_vsync(std::env::var_os("WAYLAND_DISPLAY").as_deref()),
        viewport,
        // Without a position the OS cascades the window to an arbitrary spot on each launch.
        centered: true,
        ..Default::default()
    };

    if let Ok(paths) = ytm_store::AppPaths::from_project_dirs() {
        tracing::info!(
            config_dir = %paths.config_dir().display(),
            data_dir = %paths.data_dir().display(),
            bin_dir = %paths.bin_dir().display(),
            db_path = %paths.db_file().display(),
            "Resolved Dalga paths"
        );
    }
    tracing::info!("eframe::run_native starting");
    eframe::run_native(
        brand::WINDOW_TITLE,
        options,
        Box::new(|cc| {
            tracing::info!("eframe CreationContext ready");
            egui_extras::install_image_loaders(&cc.egui_ctx);
            fonts::install(&cc.egui_ctx);
            theme::apply_theme(&cc.egui_ctx, false, 1.0);
            // Guarantee initial Win32 WS_VISIBLE / SW_SHOW presentation on Windows 11 + winit 0.30.
            cc.egui_ctx
                .send_viewport_cmd(egui::ViewportCommand::Visible(true));
            cc.egui_ctx.request_repaint();
            win_reveal::spawn_windows_visibility_watchdog(cc);
            #[cfg(feature = "screenshot-harness")]
            let app = {
                let mut a = YtmGuiApp::new(cc);
                screenshot_seed::apply_preview_scene(&mut a);
                a
            };
            #[cfg(not(feature = "screenshot-harness"))]
            let mut app = YtmGuiApp::new(cc);
            #[cfg(not(feature = "screenshot-harness"))]
            {
                let cli_paths: Vec<std::path::PathBuf> = std::env::args_os()
                    .skip(1)
                    .map(std::path::PathBuf::from)
                    .filter(|p| p.exists())
                    .collect();
                // Same path as a drop: folders are walked on the worker, not before the first frame.
                if !cli_paths.is_empty() {
                    app.open_paths(cli_paths);
                }
            }
            Ok(Box::new(app))
        }),
    )
    .map_err(|e| anyhow::anyhow!("eframe launch failed: {e}"))?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn vsync_disabled_on_linux_wayland_only() {
        assert!(should_enable_vsync(None));
        assert!(should_enable_vsync(Some(OsStr::new(""))));
        assert_eq!(
            should_enable_vsync(Some(OsStr::new("wayland-1"))),
            !cfg!(target_os = "linux")
        );
    }
}
