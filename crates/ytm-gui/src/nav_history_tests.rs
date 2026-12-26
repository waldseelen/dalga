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
