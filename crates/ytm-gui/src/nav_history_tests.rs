use std::sync::mpsc;

use ytm_core::{BrowsePage, BrowsePageKind};

use super::*;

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
        browse_id: browse_id.to_string(),
        kind: BrowsePageKind::Album,
        title: title.to_string(),
        subtitle: None,
        artists: Vec::new(),
        thumbnail_url: None,
        sections: Vec::new(),
        tracks: Vec::new(),
        continuation: None,
    }
}

#[test]
fn nav_history_records_back_and_forward_and_resets_forward_on_branch() {
    let mut nav = NavHistory::new(GuiTab::Inspector, None);
    nav.record(GuiTab::Inspector, Some("PL1".to_string()));
    nav.record(GuiTab::Dedupe, Some("PL1".to_string()));
    assert!(nav.can_back());
    assert!(!nav.can_forward());

    let b1 = nav.go_back().expect("back 1");
    assert_eq!(b1.tab, GuiTab::Inspector);
    assert_eq!(b1.playlist_id.as_deref(), Some("PL1"));
    assert!(nav.can_forward());

    let f1 = nav.go_forward().expect("forward 1");
    assert_eq!(f1.tab, GuiTab::Dedupe);

    let _ = nav.go_back();
    nav.record(GuiTab::Sync, Some("PL1".to_string()));
    assert!(!nav.can_forward());
}

#[test]
fn nav_history_steps_artist_album_home_and_restores_subviews_without_duplicates() {
    let home = NavEntry {
        tab: GuiTab::Browse,
        playlist_id: None,
        browse_target: ytm_core::BROWSE_HOME.to_string(),
        local_sub_view: LocalSubView::Songs,
        radio_sub_view: RadioSubView::Country,
        search_query: String::new(),
        search_filter: SearchFilter::Top,
        local_detail: None,
    };
    let album = NavEntry {
        browse_target: "MPRE-ALBUM".to_string(),
        ..home.clone()
    };
    let artist = NavEntry {
        browse_target: "UC-ARTIST".to_string(),
        ..home.clone()
    };
    let mut nav = NavHistory::new_entry(home.clone());
    nav.record_entry(album.clone());
    nav.record_entry(album.clone());
    nav.record_entry(artist.clone());
    assert_eq!(nav.go_back(), Some(album.clone()));
    assert_eq!(nav.go_back(), Some(home.clone()));
    assert_eq!(nav.go_back(), None);
    assert_eq!(nav.go_forward(), Some(album));
    assert_eq!(nav.go_forward(), Some(artist));

    let local_songs = NavEntry {
        tab: GuiTab::LocalLibrary,
        local_sub_view: LocalSubView::Songs,
        ..home.clone()
    };
    let local_favs = NavEntry {
        local_sub_view: LocalSubView::Favorites,
        ..local_songs.clone()
    };
    let radio_recent = NavEntry {
        tab: GuiTab::Radio,
        radio_sub_view: RadioSubView::Recent,
        ..home
    };
    nav.record_entry(local_songs);
    nav.record_entry(local_favs);
    nav.record_entry(radio_recent);
    assert_eq!(
        nav.go_back().map(|e| e.local_sub_view),
        Some(LocalSubView::Favorites)
    );
    assert_eq!(
        nav.go_back().map(|e| e.local_sub_view),
        Some(LocalSubView::Songs)
    );
}

#[test]
fn nav_history_bounds_back_and_forward_stacks() {
    let mut nav = NavHistory::new_entry(NavEntry::simple(GuiTab::Browse, None));
    for i in 0..100 {
        nav.record_entry(NavEntry {
            browse_target: format!("B-{i}"),
            ..NavEntry::simple(GuiTab::Browse, None)
        });
    }
    let mut steps_back = 0;
    while nav.go_back().is_some() {
        steps_back += 1;
    }
    assert_eq!(steps_back, 64);
}

#[test]
fn apply_nav_entry_reuses_cached_browse_pages_without_network_or_new_history() {
    let (mut app, rx) = app();
    let home = page(ytm_core::BROWSE_HOME, "Home");
    let album = page("MPRE-1", "Album");
    let artist = page("UC-1", "Artist");
    app.reveal.browse_cache.insert(home.clone());
    app.reveal.browse_cache.insert(album.clone());
    app.reveal.browse_cache.insert(artist.clone());

    app.browse_target = ytm_core::BROWSE_HOME.into();
    app.nav_history = NavHistory::new_entry(snapshot_nav_entry(&app));
    app.browse_target = "MPRE-1".into();
    record_current_view(&mut app);
    app.browse_target = "UC-1".into();
    record_current_view(&mut app);

    let back_to_album = app.nav_history.go_back().expect("album");
    apply_nav_entry(back_to_album, &mut app);
    assert_eq!(app.browse_target, "MPRE-1");
    assert_eq!(
        app.browse_state.data().map(|p| p.title.as_str()),
        Some("Album")
    );
    assert!(
        rx.try_recv().is_err(),
        "restored from cache without LoadBrowse"
    );

    record_current_view(&mut app); // must NOT push duplicate
    let back_to_home = app.nav_history.go_back().expect("home");
    apply_nav_entry(back_to_home, &mut app);
    assert_eq!(app.browse_target, ytm_core::BROWSE_HOME);
    assert_eq!(
        app.browse_state.data().map(|p| p.title.as_str()),
        Some("Home")
    );
    assert!(rx.try_recv().is_err());

    // Uncached page falls back to LoadBrowse.
    apply_nav_entry(
        NavEntry {
            browse_target: "UC-UNCACHED".into(),
            ..snapshot_nav_entry(&app)
        },
        &mut app,
    );
    assert!(matches!(
        rx.try_recv(),
        Ok(WorkerCmd::LoadBrowse { browse_id, .. }) if browse_id == "UC-UNCACHED"
    ));
}

#[test]
fn nav_history_restores_search_query_and_filter_without_duplicates_while_typing() {
    let (mut app, rx) = app();
    let page_a = SearchPage {
        tracks: Vec::new(),
        cards: Vec::new(),
        continuation: Some("a-next".into()),
    };
    let page_b = SearchPage {
        tracks: Vec::new(),
        cards: Vec::new(),
        continuation: Some("b-next".into()),
    };

    // Submit search A and receive its page.
    app.active_tab = GuiTab::Search;
    app.catalog_query = "alpha".into();
    app.catalog_filter = SearchFilter::Songs;
    app.search_controller
        .start_catalog("alpha", SearchFilter::Songs);
    app.nav_history = NavHistory::new_entry(snapshot_nav_entry(&app));
    app.apply_event(crate::state::WorkerEvent::CatalogSearchResults {
        query: "alpha".into(),
        filter: SearchFilter::Songs,
        append: false,
        result: Ok(page_a.clone()),
    });

    // Typing in the search bar does NOT create new history entries.
    app.search_controller.on_query_change("b", 10);
    record_current_view(&mut app);
    app.search_controller.on_query_change("be", 20);
    record_current_view(&mut app);
    assert!(!app.nav_history.can_back());

    // Submit search B (different query and filter).
    app.catalog_query = "beta".into();
    app.catalog_filter = SearchFilter::Albums;
    app.search_controller
        .start_catalog("beta", SearchFilter::Albums);
    record_current_view(&mut app);
    app.apply_event(crate::state::WorkerEvent::CatalogSearchResults {
        query: "beta".into(),
        filter: SearchFilter::Albums,
        append: false,
        result: Ok(page_b.clone()),
    });
    assert!(app.nav_history.can_back());

    // Back restores search A query, filter, and cached page with no network call.
    let back_a = app.nav_history.go_back().expect("back to alpha");
    apply_nav_entry(back_a, &mut app);
    assert_eq!(app.active_tab, GuiTab::Search);
    assert_eq!(app.catalog_query, "alpha");
    assert_eq!(app.search_controller.query, "alpha");
    assert_eq!(app.catalog_filter, SearchFilter::Songs);
    assert_eq!(
        app.catalog_results
            .data()
            .and_then(|p| p.continuation.as_deref()),
        Some("a-next")
    );
    assert!(rx.try_recv().is_err(), "restored from search history cache");

    // Forward restores search B.
    let fwd_b = app.nav_history.go_forward().expect("forward to beta");
    apply_nav_entry(fwd_b, &mut app);
    assert_eq!(app.catalog_query, "beta");
    assert_eq!(app.catalog_filter, SearchFilter::Albums);
    assert_eq!(
        app.catalog_results
            .data()
            .and_then(|p| p.continuation.as_deref()),
        Some("b-next")
    );

    // Uncached search clears old results immediately and starts the requested search.
    apply_nav_entry(
        NavEntry {
            tab: GuiTab::Search,
            search_query: "gamma".into(),
            search_filter: SearchFilter::Videos,
            ..NavEntry::simple(GuiTab::Search, None)
        },
        &mut app,
    );
    assert!(matches!(app.catalog_results, AsyncState::Loading(_)));
    assert!(matches!(
        rx.try_recv(),
        Ok(WorkerCmd::SearchCatalog { query, filter, .. })
            if query == "gamma" && filter == SearchFilter::Videos
    ));
}

#[test]
fn nav_history_restores_non_yt_search_without_sending_yt_commands() {
    let (mut app, rx) = app();
    app.gui_config.app_mode = Some(crate::state::AppMode::LocalMusic);
    app.active_tab = GuiTab::Search;
    app.catalog_query = "one".into();
    app.catalog_filter = SearchFilter::Top;
    app.nav_history = NavHistory::new_entry(snapshot_nav_entry(&app));

    app.catalog_query = "two".into();
    app.catalog_results = AsyncState::Ready(SearchPage {
        tracks: Vec::new(),
        cards: Vec::new(),
        continuation: Some("stale".into()),
    });
    record_current_view(&mut app);

    let back = app.nav_history.go_back().expect("back to one");
    apply_nav_entry(back, &mut app);
    assert_eq!(app.catalog_query, "one");
    assert_eq!(app.search_controller.query, "one");
    assert!(matches!(app.catalog_results, AsyncState::Idle));
    assert!(rx.try_recv().is_err());
}

#[test]
fn nav_history_restores_local_detail_pages_back_and_forward() {
    let ctx = egui::Context::default();
    let (mut app, _rx) = app();
    app.active_tab = GuiTab::LocalLibrary;
    app.local_lib.sub_view = LocalSubView::Albums;

    // Albums grid (no detail open).
    LocalDetail::clear(&ctx);
    app.nav_history = NavHistory::new_entry(snapshot_nav_entry_with_ctx(&app, Some(&ctx)));

    // Open Album 1.
    let album1 = LocalDetail::Album {
        album: "First".into(),
        artist: "A".into(),
    };
    LocalDetail::open(&ctx, album1.clone());
    record_current_view_with_ctx(&mut app, Some(&ctx));

    // Open Album 2.
    let album2 = LocalDetail::Album {
        album: "Second".into(),
        artist: "B".into(),
    };
    LocalDetail::open(&ctx, album2.clone());
    record_current_view_with_ctx(&mut app, Some(&ctx));

    // Back -> Album 1.
    let back1 = app.nav_history.go_back().expect("album 1");
    apply_nav_entry_with_ctx(back1, &mut app, Some(&ctx));
    assert_eq!(LocalDetail::load(&ctx), Some(album1));
    assert_eq!(app.local_lib.sub_view, LocalSubView::Albums);

    // Forward -> Album 2.
    let fwd = app.nav_history.go_forward().expect("album 2");
    apply_nav_entry_with_ctx(fwd, &mut app, Some(&ctx));
    assert_eq!(LocalDetail::load(&ctx), Some(album2));

    // Back twice -> Albums grid (detail cleared).
    let _ = app.nav_history.go_back();
    let grid = app.nav_history.go_back().expect("albums grid");
    apply_nav_entry_with_ctx(grid, &mut app, Some(&ctx));
    assert_eq!(LocalDetail::load(&ctx), None);
}

#[test]
fn nav_history_search_cache_is_bounded() {
    let mut nav = NavHistory::new_entry(NavEntry::simple(GuiTab::Search, None));
    for i in 0..(SEARCH_HISTORY_CACHE_CAP + 4) {
        nav.cache_search(
            &format!("q-{i}"),
            SearchFilter::Top,
            SearchPage {
                tracks: Vec::new(),
                cards: Vec::new(),
                continuation: Some(format!("tok-{i}")),
            },
        );
    }
    assert!(nav.cached_search("q-0", SearchFilter::Top).is_none());
    assert!(
        nav.cached_search(
            &format!("q-{}", SEARCH_HISTORY_CACHE_CAP + 3),
            SearchFilter::Top
        )
        .is_some()
    );

    // Oversized single page is never retained in cache.
    let huge_tracks: Vec<ytm_core::Track> = (0..=SEARCH_CACHE_MAX_ITEMS_PER_PAGE)
        .map(|i| ytm_core::Track {
            video_id: format!("v-{i}"),
            set_video_id: None,
            position: i,
            title: "t".into(),
            artists: Vec::new(),
            album: None,
            duration_sec: None,
            release_year: None,
            music_video_type: ytm_core::MusicVideoType::AudioTrack,
            availability: ytm_core::TrackAvailability::Available,
            thumbnail_url: None,
        })
        .collect();
    nav.cache_search(
        "huge",
        SearchFilter::Top,
        SearchPage {
            tracks: huge_tracks,
            cards: Vec::new(),
            continuation: None,
        },
    );
    assert!(nav.cached_search("huge", SearchFilter::Top).is_none());
}
