use std::path::PathBuf;

use ytm_core::{BrowsePage, SessionStatus, WatchNextResult};

use crate::account_state::SessionError;
use crate::app::YtmGuiApp;
use crate::auth_store::AudioQuality;
use crate::i18n::{Key, tr};
use crate::state::{AsyncState, BrowserKind};

/// Cache hydration: show a cached Home page only while the live load has not produced data.
pub(crate) fn browse_cache_hydrated(app: &mut YtmGuiApp, page: BrowsePage) {
    if page.browse_id == app.browse_target && !matches!(app.browse_state, AsyncState::Ready(_)) {
        app.browse_from_cache = true;
        app.browse_state = AsyncState::Ready(page);
    }
}

/// Live browse result: keeps cached data on failure and flags offline mode instead of erroring.
pub(crate) fn browse_loaded(
    app: &mut YtmGuiApp,
    browse_id: String,
    result: Result<BrowsePage, String>,
) {
    if browse_id != app.browse_target {
        return;
    }
    match result {
        Ok(page) => {
            app.browse_from_cache = false;
            crate::reveal::on_browse_loaded(app, &browse_id, Ok(&page));
            app.browse_state = AsyncState::Ready(page);
            app.status_bus
                .clear_category(crate::contracts::StatusCategory::Network);
        }
        Err(e) => {
            crate::reveal::on_browse_loaded(app, &browse_id, Err(&e));
            if app.browse_state.data().is_some() && browse_id == app.browse_target {
                app.offline_mode = true;
                let now = app.now_ms();
                let msg = tr(app.lang(), Key::OfflineUsingCache).to_string();
                app.status_bus.push_hint(msg, now);
            } else {
                app.browse_from_cache = false;
                app.browse_state = AsyncState::Failed(e);
            }
        }
    }
}

/// Watch-next payload: optionally seed the queue and arm lazy lyrics loading.
pub(crate) fn watch_next_loaded(
    app: &mut YtmGuiApp,
    video_id: &str,
    seed_radio: bool,
    result: Result<WatchNextResult, String>,
) {
    // A late answer for a track that was skipped must not seed the queue or name its lyrics.
    let current = app.play_queue.current_track().and_then(|t| t.video_id());
    if current != Some(video_id) {
        return;
    }
    if let Ok(wn) = result {
        app.lyrics_browse_id = wn.lyrics_browse_id.clone();
        if seed_radio && !wn.tracks.is_empty() {
            let cnt = wn.tracks.len();
            app.play_queue.replace_upcoming(wn.tracks);
            let now = app.now_ms();
            app.status_bus
                .push_info(true, format!("Radio seeded with {cnt} track(s)."), now);
        }
        // Lyrics are fetched lazily by `views::lyrics_panel` when visible (no wasted POSTs); a
        // payload that already arrived from another provider stays on screen.
    } else if seed_radio && let Err(err) = result {
        let now = app.now_ms();
        app.status_bus
            .push_info(false, format!("Radio load failed: {err}"), now);
    }
}

pub(crate) fn lyrics_loaded(app: &mut YtmGuiApp, res: Result<Option<String>, String>) {
    app.lyrics_state = res.map_or_else(AsyncState::Failed, AsyncState::Ready);
}

pub(crate) fn audio_config_updated(
    app: &mut YtmGuiApp,
    cookie_jar: Option<PathBuf>,
    quality: AudioQuality,
    preferred_browser: Option<BrowserKind>,
) {
    app.cookie_bridge_active = cookie_jar.is_some();
    app.audio_quality = quality;
    // Kept in step, or the next settings change would write the old values back.
    app.gui_config.audio_quality = quality;
    app.gui_config.preferred_browser = preferred_browser;
    if let Some(browser) = preferred_browser {
        app.auth_browser = browser;
    }
    app.player.configure(cookie_jar, quality);
}

/// Session verified successfully: a later auth import must clear the no-account state.
pub(crate) fn session_loaded(app: &mut YtmGuiApp, res: Result<SessionStatus, SessionError>) {
    if res.is_ok() {
        app.offline_mode = false;
        app.no_account = false;
        app.auth_import_error = None;
        app.status_bus
            .clear_category(crate::contracts::StatusCategory::Auth);
        // The cached Home page was shown first; now it can be refreshed.
        if app.browse_from_cache {
            let _ = app.cmd_tx.send(crate::state::WorkerCmd::LoadBrowse {
                browse_id: app.browse_target.clone(),
                params: None,
            });
        }
    }
    // Without saved lists no library answer follows a failed session: end the spinner.
    if let Err(e) = &res
        && app.library.is_loading()
    {
        app.library = AsyncState::Failed(e.detail().to_string());
    }
    app.session = res.map_or_else(AsyncState::Failed, AsyncState::Ready);
}

/// A worker result or progress message; `category` overrides the text-based guess.
pub(crate) fn status_message(
    app: &mut YtmGuiApp,
    ok: bool,
    message: String,
    category: Option<crate::contracts::StatusCategory>,
) {
    let now = app.now_ms();
    match category {
        // A failed connect is a result, not a state: it expires instead of staying up.
        Some(category) if !ok => app.status_bus.push_passing_error(category, message, now),
        Some(category) => app.status_bus.push_info_in(category, ok, message, now),
        None => app.status_bus.push_info(ok, message, now),
    };
}

/// Apply a catalog search response, keeping history cache and pending reveals in sync.
pub(crate) fn catalog_search_loaded(
    app: &mut YtmGuiApp,
    query: String,
    filter: ytm_core::SearchFilter,
    append: bool,
    result: Result<ytm_core::SearchPage, String>,
) {
    if !app.search_controller.is_current_catalog(&query, filter) {
        return;
    }
    match result {
        Ok(page) => {
            app.search_controller.catalog_started = false;
            app.search_controller.catalog_more = false;
            app.search_controller.catalog_more_error = None;
            if append && let AsyncState::Ready(existing) = &mut app.catalog_results {
                existing.tracks.extend(page.tracks);
                existing.cards.extend(page.cards);
                existing.continuation = page.continuation;
                if crate::nav_history::search_page_within_item_cap(existing) {
                    app.nav_history
                        .cache_search(&query, filter, existing.clone());
                }
            } else {
                app.nav_history.cache_search(&query, filter, page.clone());
                app.catalog_results = AsyncState::Ready(page);
                crate::reveal::on_catalog_loaded(app, &query, filter);
            }
        }
        // The page on screen stays; error stays inside the YouTube section with Retry (V8).
        Err(e) if append => {
            app.search_controller.catalog_more = false;
            app.search_controller.catalog_more_error = Some(e);
        }
        Err(e) => {
            app.search_controller.catalog_started = false;
            app.catalog_results = AsyncState::Failed(e);
            crate::reveal::on_catalog_loaded(app, &query, filter);
        }
    }
}
