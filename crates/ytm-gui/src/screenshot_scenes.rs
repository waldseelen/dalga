//! Scene selection helpers for the offline screenshot harness (`DALGA_PREVIEW_SCENE=tab_<name>`).
//! Only compiled with `--features screenshot-harness`; reads no account data.

use crate::app::YtmGuiApp;
use crate::state::{AsyncState, GuiTab};

/// `tab_radio`, `tab_settings`, ... select a workspace tab with the shared demo data.
pub(crate) fn tab_for_scene(scene: &str) -> Option<GuiTab> {
    Some(match scene.strip_prefix("tab_")? {
        "browse" => GuiTab::Browse,
        "radio" => GuiTab::Radio,
        "local" => GuiTab::LocalLibrary,
        "watch" => GuiTab::Watch,
        "download" => GuiTab::Download,
        "search" => GuiTab::Search,
        "queue" => GuiTab::QueueLyrics,
        "inspector" => GuiTab::Inspector,
        "dedupe" => GuiTab::Dedupe,
        "smart" => GuiTab::SmartRoute,
        "sort" => GuiTab::Sort,
        "setops" => GuiTab::SetOps,
        "health" => GuiTab::Health,
        "genre" => GuiTab::GenreSplit,
        "snapshots" => GuiTab::Snapshots,
        "sync" => GuiTab::Sync,
        "auth" => GuiTab::Auth,
        "settings" => GuiTab::Settings,
        _ => return None,
    })
}

/// `DALGA_PREVIEW_SCALE=1.25`, `DALGA_PREVIEW_LANG=tr` and `DALGA_PREVIEW_THEME=light` apply on
/// top of any scene. `DALGA_PREVIEW_STATE=empty|loading|error|results` swaps the demo
/// data out; `results` fills every Studio tool.
pub(crate) fn apply_env_overrides(app: &mut YtmGuiApp) {
    if std::env::var("DALGA_PREVIEW_THEME").is_ok_and(|v| v.eq_ignore_ascii_case("light")) {
        app.gui_config.theme_mode = crate::contracts::ThemeMode::Light;
    }
    match std::env::var("DALGA_PREVIEW_STATE").as_deref() {
        Ok("empty") => {
            app.library = AsyncState::Ready(Vec::new());
            app.selected_playlist_id = None;
            app.playlist_cache.clear();
            app.playlist_manifests.clear();
            app.browse_state = AsyncState::Idle;
            app.play_queue = Default::default();
            app.sync_queue = Default::default();
        }
        Ok("results") => crate::studio_demo::fill(app),
        Ok("loading") => {
            app.library = AsyncState::Loading("Loading".into());
            app.browse_state = AsyncState::Loading("Loading".into());
            app.catalog_results = AsyncState::Loading("Loading".into());
            app.playlist_cache.clear();
        }
        Ok("error") => {
            let msg = "network unreachable: error sending request for url".to_string();
            app.library = AsyncState::Failed(msg.clone());
            app.browse_state = AsyncState::Failed(msg.clone());
            app.catalog_results = AsyncState::Failed(msg);
            app.playlist_cache.clear();
        }
        _ => {}
    }
    if let Some(scale) = std::env::var("DALGA_PREVIEW_SCALE")
        .ok()
        .and_then(|v| v.parse::<f32>().ok())
    {
        app.ui_scale = scale.clamp(0.8, 2.0);
        app.gui_config.ui_scale = app.ui_scale; // keep the harness from writing config.toml
    }
    if std::env::var("DALGA_PREVIEW_LANG").is_ok_and(|v| v.eq_ignore_ascii_case("tr")) {
        app.gui_config.ui_lang = crate::contracts::UiLang::Tr;
    }
}
