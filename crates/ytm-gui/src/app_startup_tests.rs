//! Startup hand-over on the UI side: cached Home refresh, restored queue, stale pages.

use std::sync::mpsc;

use ytm_core::{BROWSE_HOME, BrowsePage, SessionStatus};

use crate::app::YtmGuiApp;
use crate::media_source::PlayableItem;
use crate::play_queue::PlayQueue;
use crate::state::{WorkerCmd, WorkerEvent};

fn app() -> (YtmGuiApp, mpsc::Receiver<WorkerCmd>) {
    let (cmd_tx, cmd_rx) = mpsc::channel();
    let (_evt_tx, evt_rx) = mpsc::channel();
    (
        YtmGuiApp::init_with_channels(cmd_tx, evt_rx, "./backups".to_string(), None),
        cmd_rx,
    )
}

fn page(browse_id: &str, title: &str) -> BrowsePage {
    BrowsePage {
        browse_id: browse_id.into(),
        kind: ytm_core::BrowsePageKind::Home,
        title: title.into(),
        subtitle: None,
        artists: Vec::new(),
        thumbnail_url: None,
        sections: Vec::new(),
        tracks: Vec::new(),
        continuation: None,
    }
}

fn item(name: &str) -> PlayableItem {
    PlayableItem::from_local_path(std::path::Path::new(name))
}

#[test]
fn cached_home_is_refreshed_once_the_session_is_verified() {
    let (mut app, rx) = app();
    app.browse_target = BROWSE_HOME.into();
    app.apply_event(WorkerEvent::BrowseCacheHydrated(page(BROWSE_HOME, "old")));
    assert!(app.browse_from_cache);
    app.apply_event(WorkerEvent::SessionLoaded(Ok(SessionStatus {
        authenticated: true,
        account_name: None,
        channel_handle: None,
        auth_user: "0".into(),
        brand_page_id: None,
    })));
    let loads = rx
        .try_iter()
        .filter(
            |c| matches!(c, WorkerCmd::LoadBrowse { browse_id, .. } if browse_id == BROWSE_HOME),
        )
        .count();
    assert_eq!(loads, 1);
}

#[test]
fn a_late_page_never_replaces_the_one_being_opened() {
    let (mut app, _rx) = app();
    app.browse_target = "ALBUM_B".into();
    app.browse_state = crate::state::AsyncState::Loading("...".into());
    app.apply_event(WorkerEvent::BrowseLoaded {
        browse_id: "ALBUM_A".into(),
        result: Ok(page("ALBUM_A", "A")),
    });
    assert!(app.browse_state.is_loading());
}

#[test]
fn a_restored_session_does_not_replace_a_queue_in_use() {
    let mut saved = PlayQueue::default();
    saved.start_with_items(vec![item("saved.mp3")], 0, 1);
    let json = serde_json::to_string(&saved.to_snapshot(40.0)).expect("json");

    let (mut app, _rx) = app();
    app.play_queue
        .start_with_items(vec![item("opened.mp3")], 0, 1);
    app.apply_event(WorkerEvent::PlaybackSessionLoaded(json));
    assert_eq!(
        app.play_queue.current_track().map(|t| t.source.stable_id()),
        Some(item("opened.mp3").source.stable_id())
    );
}

#[test]
fn only_the_latest_catalog_search_is_shown_and_a_failed_next_page_keeps_it() {
    use ytm_core::SearchFilter::{Songs, Top};
    let (mut app, _rx) = app();
    let answer = |query: &str, filter, append, result| WorkerEvent::CatalogSearchResults {
        query: query.into(),
        filter,
        append,
        result,
    };
    let empty = || ytm_core::SearchPage {
        tracks: Vec::new(),
        cards: Vec::new(),
        continuation: Some("next".into()),
    };
    let tx = app.cmd_tx.clone();
    app.search_controller.start_catalog("daft", Top, &tx);
    app.search_controller.start_catalog("daft", Songs, &tx);
    app.apply_event(answer("daft", Top, false, Ok(empty())));
    assert!(app.catalog_results.data().is_none());
    app.apply_event(answer("daft", Songs, false, Ok(empty())));
    assert!(app.catalog_results.data().is_some());

    app.search_controller.load_more_catalog("next", &tx);
    app.apply_event(answer("daft", Songs, true, Err("offline".into())));
    assert!(app.catalog_results.data().is_some());
    assert!(!app.search_controller.catalog_more, "can be pressed again");
}
