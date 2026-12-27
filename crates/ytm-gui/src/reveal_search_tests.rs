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
