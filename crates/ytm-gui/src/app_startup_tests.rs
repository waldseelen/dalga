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
    app.search_controller.start_catalog("daft", Top);
    app.search_controller.start_catalog("daft", Songs);
    app.apply_event(answer("daft", Top, false, Ok(empty())));
    assert!(app.catalog_results.data().is_none());
    app.apply_event(answer("daft", Songs, false, Ok(empty())));
    assert!(app.catalog_results.data().is_some());

    app.search_controller.load_more_catalog("next", &tx);
    app.apply_event(answer("daft", Songs, true, Err("offline".into())));
    assert!(app.catalog_results.data().is_some());
    assert!(!app.search_controller.catalog_more, "can be pressed again");
}

#[test]
fn a_radio_start_opens_on_the_radio_tab_and_stays_where_the_user_goes() {
    let (mut app, _rx) = app();
    let cfg = crate::gui_config::GuiAppConfig {
        app_mode: Some(crate::state::AppMode::Radio),
        ..Default::default()
    };
    app.apply_event(WorkerEvent::GuiConfigLoaded(cfg.clone()));
    assert_eq!(app.active_tab, crate::state::GuiTab::Radio);
    // A later `Bootstrap` sends the config again; it must not move the user.
    app.active_tab = crate::state::GuiTab::Browse;
    app.apply_event(WorkerEvent::GuiConfigLoaded(cfg));
    assert_eq!(app.active_tab, crate::state::GuiTab::Browse);
}

#[test]
fn a_failed_session_without_saved_lists_stops_the_library_spinner() {
    let (mut app, _rx) = app();
    assert!(app.library.is_loading());
    app.apply_event(WorkerEvent::SessionLoaded(Err(
        crate::account_state::signed_out(),
    )));
    assert!(matches!(app.library, crate::state::AsyncState::Failed(_)));
}

fn playlist_of(id: &str, tracks: usize) -> ytm_core::Playlist {
    ytm_core::Playlist {
        id: id.into(),
        title: id.into(),
        description: None,
        privacy: ytm_core::PlaylistPrivacy::Private,
        owned: true,
        track_count: tracks,
        tracks: (0..tracks)
            .map(|n| ytm_core::Track {
                video_id: format!("v{n}"),
                set_video_id: None,
                position: n,
                title: format!("t{n}"),
                artists: Vec::new(),
                album: None,
                duration_sec: None,
                release_year: None,
                music_video_type: ytm_core::MusicVideoType::AudioTrack,
                availability: ytm_core::TrackAvailability::Available,
                thumbnail_url: None,
            })
            .collect(),
    }
}

#[test]
fn a_first_page_is_only_a_preview_and_the_rest_joins_the_queue() {
    let (mut app, _rx) = app();
    let first_page = || WorkerEvent::PlaylistFirstPage {
        playlist_id: "PL1".into(),
        playlist: playlist_of("PL1", 2),
    };
    // Not asked for (or already finished): ignored.
    app.apply_event(first_page());
    assert!(app.draft_cache.preview("PL1").is_none());

    app.loading_playlists.insert("PL1".into());
    app.apply_event(first_page());
    let page = app.draft_cache.preview("PL1").expect("preview");
    assert!(app.playlist_cache.is_empty(), "edits must not see it");

    // Played from the preview.
    let tracks = page.playlist.tracks.clone();
    app.play_queue.start_with(tracks, 1, 1);
    let list = app.play_queue.list_id();
    app.draft_cache.preview_played("PL1", list);
    app.apply_event(WorkerEvent::PlaylistLoaded {
        playlist_id: "PL1".into(),
        result: Ok(playlist_of("PL1", 5)),
    });
    assert!(app.draft_cache.preview("PL1").is_none());
    assert_eq!(app.play_queue.tracks().len(), 5);
    assert_eq!(app.play_queue.current_index(), Some(1));
}

/// Play the first page of "PL1", let `change` touch the queue, then deliver `full`.
fn preview_then(
    change: impl FnOnce(&mut YtmGuiApp),
    full: ytm_core::Playlist,
) -> (YtmGuiApp, Vec<String>) {
    let (mut app, _rx) = app();
    app.loading_playlists.insert("PL1".into());
    app.apply_event(WorkerEvent::PlaylistFirstPage {
        playlist_id: "PL1".into(),
        playlist: playlist_of("PL1", 2),
    });
    let tracks = app
        .draft_cache
        .preview("PL1")
        .expect("preview")
        .playlist
        .tracks
        .clone();
    app.play_queue.start_with(tracks, 0, 1);
    let list = app.play_queue.list_id();
    app.draft_cache.preview_played("PL1", list);
    change(&mut app);
    app.apply_event(WorkerEvent::PlaylistLoaded {
        playlist_id: "PL1".into(),
        result: Ok(full),
    });
    let queued = app
        .play_queue
        .tracks()
        .iter()
        .filter_map(|t| t.video_id().map(str::to_string))
        .collect();
    (app, queued)
}

#[test]
fn the_rest_of_a_preview_never_joins_another_queue() {
    let other = || {
        let mut track = playlist_of("OTHER", 1).tracks[0].clone();
        track.video_id = "other".into();
        track
    };
    let full = || playlist_of("PL1", 4);
    let (_, queued) = preview_then(
        |app| {
            app.play_queue.clear();
            app.play_queue.append(other());
        },
        full(),
    );
    assert_eq!(queued, [other().video_id], "cleared, then one song added");

    let (_, queued) = preview_then(|app| app.play_queue.replace_upcoming(vec![other()]), full());
    assert_eq!(queued.len(), 2, "radio queue: {queued:?}");
}

#[test]
fn a_full_list_that_changed_under_its_first_page_adds_each_song_once() {
    let mut full = playlist_of("PL1", 3);
    // A new song went to the top, and one of the page's songs is in the list twice.
    full.tracks
        .insert(0, playlist_of("NEW", 1).tracks[0].clone());
    full.tracks.push(full.tracks[1].clone());
    let mut wanted: Vec<String> = full.tracks.iter().map(|t| t.video_id.clone()).collect();
    let (_, mut queued) = preview_then(|_| {}, full);
    wanted.sort();
    queued.sort();
    assert_eq!(queued, wanted);
}
