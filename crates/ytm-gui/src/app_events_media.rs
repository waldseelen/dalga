use crate::app::YtmGuiApp;
use crate::state::{AsyncState, WorkerEvent};

/// Apply multi-source worker events (Radio, Local Library) without growing `app_events.rs` past 400 lines.
pub(crate) fn apply_media_event(app: &mut YtmGuiApp, ev: WorkerEvent) {
    match ev {
        WorkerEvent::RadioCountriesLoaded(res) => {
            app.radio.countries = res.map_or_else(AsyncState::Failed, AsyncState::Ready);
        }
        WorkerEvent::RadioTopTagsLoaded(res) => {
            app.radio.top_tags = res.map_or_else(AsyncState::Failed, AsyncState::Ready);
        }
        WorkerEvent::RadioCountryStationsLoaded {
            req_id,
            country_code,
            result,
        } => {
            app.radio
                .apply_country_stations(req_id, &country_code, result);
        }
        WorkerEvent::RadioGlobalSearchLoaded { req_id, result } => {
            app.radio.apply_global_search(req_id, result);
        }
        WorkerEvent::RadioFavoritesLoaded(favs) => {
            app.radio.favorites = favs;
        }
        WorkerEvent::RadioRecentLoaded(recent) => {
            app.radio.recent = recent;
        }
        WorkerEvent::LocalLibraryLoaded { tracks, playlists } => {
            app.local_lib.tracks = std::sync::Arc::from(tracks);
            app.local_lib.playlists = playlists;
            app.local_lib.scanning = false;
        }
        WorkerEvent::LocalScanFinished(summary) => {
            app.local_lib.scanning = false;
            app.local_lib.last_report = Some(summary.clone());
            let now = app.now_ms();
            app.status_bus.push_info(true, summary, now);
        }
        WorkerEvent::DependencyInstalled { kind, result } => {
            app.dep_installing = None;
            app.dep_statuses = crate::dep_check::detect_all_dependencies();
            let now = app.now_ms();
            match result {
                Ok(path) => {
                    app.status_bus.push_info(
                        true,
                        format!("Installed {} into {path}", kind.binary_name()),
                        now,
                    );
                }
                Err(err) => {
                    app.status_bus.push_info(
                        false,
                        format!("{} install failed: {err}", kind.binary_name()),
                        now,
                    );
                }
            }
        }
        _ => {}
    }
}
