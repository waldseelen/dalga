use ytm_core::{SearchFilter, SearchPage};

use crate::state::WorkerEvent;

use super::*;

#[test]
fn reveal_search_clears_awaiting_load_on_catalog_completion_and_ignores_stale() {
    let (mut app, rx) = app();
    let artist = mk_artist("Daft", Some("UC-DAFT"));
    let t0 = mk_track("yt-1", None, 0, Some(artist), None);
    app.play_queue.start_with_from(
        vec![t0.clone()],
        ListOrigin::Search {
            query: "daft".into(),
        },
        0,
        1,
    );

    reveal_playing_entry(&mut app);
    assert_eq!(app.active_tab, GuiTab::Search);
    assert!(app.reveal.target.as_ref().is_some_and(|t| t.awaiting_load));
    assert!(matches!(
        rx.try_recv(),
        Ok(WorkerCmd::SearchCatalog { query, .. }) if query == "daft"
    ));

    // Stale answer for a different query or filter must NOT resolve or clear awaiting_load.
    let stale_page = SearchPage {
        tracks: vec![t0.clone()],
        cards: Vec::new(),
        continuation: None,
    };
    app.apply_event(WorkerEvent::CatalogSearchResults {
        query: "other".into(),
        filter: app.catalog_filter,
        append: false,
        result: Ok(stale_page.clone()),
    });
    assert!(app.reveal.target.as_ref().is_some_and(|t| t.awaiting_load));

    app.apply_event(WorkerEvent::CatalogSearchResults {
        query: "daft".into(),
        filter: SearchFilter::Albums,
        append: false,
        result: Ok(stale_page),
    });
    assert!(app.reveal.target.as_ref().is_some_and(|t| t.awaiting_load));

    // Matching catalog response clears awaiting_load so the Search view consumes and scrolls.
    let page = SearchPage {
        tracks: vec![mk_track("other", None, 0, None, None), t0],
        cards: Vec::new(),
        continuation: None,
    };
    app.apply_event(WorkerEvent::CatalogSearchResults {
        query: "daft".into(),
        filter: app.catalog_filter,
        append: false,
        result: Ok(page),
    });
    assert!(
        app.reveal.target.as_ref().is_some_and(|t| !t.awaiting_load),
        "matching catalog load must clear awaiting_load"
    );
    let consumed = app.reveal.consume_matching(
        Instant::now(),
        |o| matches!(o, ListOrigin::Search { query } if query == "daft"),
    );
    assert!(consumed.is_some());
}

#[test]
fn reveal_search_falls_back_to_artist_when_catalog_fails_or_misses_track() {
    // Case 1: catalog failure falls back to artist browse ID.
    let (mut app, rx) = app();
    let t0 = mk_track(
        "yt-miss",
        None,
        0,
        Some(mk_artist("Daft", Some("UC-DAFT"))),
        None,
    );
    app.play_queue.start_with_from(
        vec![t0],
        ListOrigin::Search {
            query: "daft".into(),
        },
        0,
        1,
    );
    reveal_playing_entry(&mut app);
    let _ = rx.try_recv();

    app.apply_event(WorkerEvent::CatalogSearchResults {
        query: "daft".into(),
        filter: app.catalog_filter,
        append: false,
        result: Err("timed out".into()),
    });
    assert!(app.reveal.target.is_none());
    assert_eq!(app.active_tab, GuiTab::Browse);
    assert_eq!(app.browse_target, "UC-DAFT");

    // Case 2: catalog succeeds without the track -> falls back to artist search (no browse ID).
    let (mut app2, rx2) = super::app();
    let t1 = mk_track(
        "yt-gone",
        None,
        0,
        Some(mk_artist("No Id Artist", None)),
        None,
    );
    app2.play_queue.start_with_from(
        vec![t1],
        ListOrigin::Search {
            query: "gone query".into(),
        },
        0,
        1,
    );
    reveal_playing_entry(&mut app2);
    let _ = rx2.try_recv();

    app2.apply_event(WorkerEvent::CatalogSearchResults {
        query: "gone query".into(),
        filter: app2.catalog_filter,
        append: false,
        result: Ok(SearchPage {
            tracks: vec![mk_track("different", None, 0, None, None)],
            cards: Vec::new(),
            continuation: None,
        }),
    });
    assert!(app2.reveal.target.is_none());
    assert_eq!(app2.active_tab, GuiTab::Search);
    assert_eq!(app2.catalog_query, "No Id Artist");
    assert!(matches!(
        rx2.try_recv(),
        Ok(WorkerCmd::SearchCatalog { query, .. }) if query == "No Id Artist"
    ));
}

#[test]
fn reveal_search_syncs_query_on_ready_catalog_and_skips_send_without_youtube() {
    // Ready catalog reveal must sync `search_controller.query` when user edited the input box.
    let (mut app, rx) = app();
    let t0 = mk_track("yt-ready", None, 0, Some(mk_artist("Daft", None)), None);
    app.search_controller
        .restore_catalog("daft", app.catalog_filter);
    app.catalog_results = AsyncState::Ready(SearchPage {
        tracks: vec![t0.clone()],
        cards: Vec::new(),
        continuation: None,
    });
    app.search_controller.query = "typed something else".into();
    app.play_queue.start_with_from(
        vec![t0.clone()],
        ListOrigin::Search {
            query: "daft".into(),
        },
        0,
        1,
    );
    reveal_playing_entry(&mut app);
    assert_eq!(app.active_tab, GuiTab::Search);
    assert_eq!(app.catalog_query, "daft");
    assert_eq!(app.search_controller.query, "daft");
    assert!(app.reveal.target.as_ref().is_some_and(|t| !t.awaiting_load));
    assert!(rx.try_recv().is_err());

    // Non-YouTube mode must send no SearchCatalog and must not leave awaiting_load = true.
    let (mut app2, rx2) = super::app();
    app2.gui_config.app_mode = Some(crate::state::AppMode::LocalMusic);
    app2.play_queue.start_with_from(
        vec![t0],
        ListOrigin::Search {
            query: "daft".into(),
        },
        0,
        1,
    );
    reveal_playing_entry(&mut app2);
    assert_eq!(app2.active_tab, GuiTab::Search);
    assert!(app2.reveal.target.is_none());
    assert!(rx2.try_recv().is_err());

    // YouTube mode with no_account also sends no SearchCatalog and leaves no stuck target.
    let (mut app3, rx3) = super::app();
    app3.gui_config.app_mode = Some(crate::state::AppMode::YouTubeMusic);
    app3.no_account = true;
    app3.play_queue.start_with_from(
        vec![mk_track("yt-na", None, 0, None, None)],
        ListOrigin::Search {
            query: "daft".into(),
        },
        0,
        1,
    );
    reveal_playing_entry(&mut app3);
    assert!(app3.reveal.target.is_none());
    assert!(rx3.try_recv().is_err());
}
