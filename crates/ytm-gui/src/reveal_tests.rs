use std::sync::mpsc;

use ytm_core::{
    AlbumRef, ArtistRef, BrowsePage, BrowsePageKind, MusicVideoType, Playlist, PlaylistPrivacy,
    RadioStation, Track, TrackAvailability,
};
use ytm_store::LocalTrack;

use super::*;

fn app() -> (YtmGuiApp, mpsc::Receiver<WorkerCmd>) {
    let (cmd_tx, cmd_rx) = mpsc::channel();
    let (_evt_tx, evt_rx) = mpsc::channel();
    (
        YtmGuiApp::init_with_channels(cmd_tx, evt_rx, "./backups".to_string(), None),
        cmd_rx,
    )
}

fn mk_track(
    vid: &str,
    svid: Option<&str>,
    pos: usize,
    artist: Option<ArtistRef>,
    album: Option<AlbumRef>,
) -> Track {
    Track {
        video_id: vid.to_string(),
        set_video_id: svid.map(str::to_string),
        position: pos,
        title: format!("Song {vid}"),
        artists: artist.into_iter().collect(),
        album,
        duration_sec: Some(200),
        release_year: None,
        music_video_type: MusicVideoType::AudioTrack,
        availability: TrackAvailability::Available,
        thumbnail_url: None,
    }
}

fn mk_playlist(id: &str, tracks: Vec<Track>) -> Playlist {
    let track_count = tracks.len();
    Playlist {
        id: id.to_string(),
        title: id.to_string(),
        description: None,
        privacy: PlaylistPrivacy::Private,
        owned: true,
        track_count,
        tracks,
    }
}

fn mk_artist(name: &str, bid: Option<&str>) -> ArtistRef {
    ArtistRef {
        name: name.to_string(),
        browse_id: bid.map(str::to_string),
    }
}

fn mk_station(uuid: &str, name: &str) -> RadioStation {
    RadioStation {
        stationuuid: uuid.to_string(),
        name: name.to_string(),
        url: format!("https://stream.example/{uuid}.mp3"),
        url_resolved: String::new(),
        homepage: String::new(),
        favicon: String::new(),
        countrycode: "TR".to_string(),
        country: "Turkey".to_string(),
        tags: String::new(),
        codec: "MP3".to_string(),
        bitrate: 128,
        votes: 0,
        clickcount: 0,
        hls: false,
    }
}

#[test]
fn reveal_playlist_consumes_once_highlights_briefly_and_is_idle_after_expiry() {
    let (mut app, _rx) = app();
    let t0 = mk_track("dup", Some("sv-1"), 0, None, None);
    let t1 = mk_track("mid", Some("sv-2"), 1, None, None);
    let t2 = mk_track("dup", Some("sv-3"), 2, None, None);
    let pl = mk_playlist("PL1", vec![t0.clone(), t1.clone(), t2.clone()]);
    app.playlist_cache.insert("PL1".into(), pl);
    app.inspect_search = "stale filter".into();
    app.play_queue.start_with_from(
        vec![t0.clone(), t1.clone(), t2.clone()],
        ListOrigin::YouTubePlaylist {
            playlist_id: "PL1".into(),
        },
        2,
        1,
    );

    reveal_playing_entry(&mut app);
    assert_eq!(app.active_tab, GuiTab::Inspector);
    assert_eq!(app.selected_playlist_id.as_deref(), Some("PL1"));
    assert!(app.inspect_search.is_empty());

    let visible = vec![&t2, &t1, &t0];
    let now = Instant::now();
    let first = app.reveal.consume_for_playlist("PL1", &visible, now);
    assert_eq!(first.scroll_to, Some(0), "finds moved sv-3 copy");
    assert_eq!(first.highlight_row, Some(0));
    assert!(first.repaint_after.is_some());

    // Subsequent frame does NOT scroll again, only keeps the highlight until expiry.
    let second = app
        .reveal
        .consume_for_playlist("PL1", &visible, now + Duration::from_millis(500));
    assert_eq!(second.scroll_to, None);
    assert_eq!(second.highlight_row, Some(0));

    // After highlight expires, repaint_after is None (zero idle repaints).
    let expired = app
        .reveal
        .consume_for_playlist("PL1", &visible, now + REVEAL_HIGHLIGHT_DURATION);
    assert_eq!(expired, RevealRowEffect::default());
}

#[test]
fn reveal_unloaded_playlist_loads_it_and_waits_for_arrival() {
    let (mut app, rx) = app();
    let artist = mk_artist("Synth", Some("UC-SYNTH"));
    let t0 = mk_track("a", Some("sv-a"), 0, Some(artist), None);
    app.play_queue.start_with_from(
        vec![t0.clone()],
        ListOrigin::YouTubePlaylist {
            playlist_id: "PL-COLD".into(),
        },
        0,
        1,
    );

    reveal_playing_entry(&mut app);
    assert_eq!(app.active_tab, GuiTab::Inspector);
    assert_eq!(app.selected_playlist_id.as_deref(), Some("PL-COLD"));
    assert!(app.reveal.target.as_ref().is_some_and(|t| t.awaiting_load));
    assert!(matches!(
        rx.try_recv(),
        Ok(WorkerCmd::LoadPlaylist(id)) if id == "PL-COLD"
    ));

    // Before arrival, nothing is consumed.
    let eff = app
        .reveal
        .consume_for_playlist("PL-COLD", &[&t0], Instant::now());
    assert_eq!(eff, RevealRowEffect::default());

    // Once loaded with the track present, awaiting_load clears and next frame scrolls.
    let pl = mk_playlist("PL-COLD", vec![t0.clone()]);
    on_playlist_loaded(&mut app, "PL-COLD", Ok(&pl));
    assert!(app.reveal.target.as_ref().is_some_and(|t| !t.awaiting_load));
    let eff = app
        .reveal
        .consume_for_playlist("PL-COLD", &[&t0], Instant::now());
    assert_eq!(eff.scroll_to, Some(0));
}

#[test]
fn reveal_deleted_copy_falls_back_to_artist_or_search_when_no_artist_id() {
    let (mut app, rx) = app();
    let dup0 = mk_track(
        "dup",
        Some("sv-1"),
        0,
        Some(mk_artist("No Id Artist", None)),
        None,
    );
    let dup1 = mk_track(
        "dup",
        Some("sv-2"),
        1,
        Some(mk_artist("No Id Artist", None)),
        None,
    );
    // Only sv-1 remains in cache; sv-2 is gone!
    app.playlist_cache
        .insert("PL1".into(), mk_playlist("PL1", vec![dup0.clone()]));
    app.play_queue.start_with_from(
        vec![dup0, dup1],
        ListOrigin::YouTubePlaylist {
            playlist_id: "PL1".into(),
        },
        1,
        1,
    );

    reveal_playing_entry(&mut app);
    assert_eq!(app.active_tab, GuiTab::Search);
    assert_eq!(app.catalog_query, "No Id Artist");
    assert!(matches!(
        rx.try_recv(),
        Ok(WorkerCmd::SearchCatalog { query, .. }) if query == "No Id Artist"
    ));
}

#[test]
fn reveal_stale_target_is_dropped_when_user_navigates_away_or_ttl_expires() {
    let (mut app, _rx) = app();
    let t0 = mk_track(
        "a",
        Some("sv-a"),
        0,
        Some(mk_artist("A", Some("UC1"))),
        None,
    );
    app.play_queue.start_with_from(
        vec![t0.clone()],
        ListOrigin::YouTubePlaylist {
            playlist_id: "PL-WAIT".into(),
        },
        0,
        1,
    );
    reveal_playing_entry(&mut app);
    // User switches to another playlist before PL-WAIT arrives.
    app.selected_playlist_id = Some("PL-OTHER".into());
    app.reveal
        .clear_unless_playlist(app.selected_playlist_id.as_deref());
    assert!(app.reveal.target.is_none());

    // Expired target does not jump on a later visit.
    app.reveal.target = Some(RevealTarget {
        list: ListOrigin::YouTubePlaylist {
            playlist_id: "PL-WAIT".into(),
        },
        entry: EntryKey::from_track(&t0, 0),
        requested_at: Instant::now() - REVEAL_TARGET_TTL - Duration::from_secs(1),
        awaiting_load: false,
        fallback_artist: None,
        fallback_title: "a".into(),
    });
    let eff = app
        .reveal
        .consume_for_playlist("PL-WAIT", &[&t0], Instant::now());
    assert_eq!(eff, RevealRowEffect::default());
    assert!(app.reveal.target.is_none());
}

#[test]
fn open_track_link_supports_artist_index_album_and_search_fallback() {
    let (mut app, rx) = app();
    let item = PlayableItem::from(&Track {
        artists: vec![
            mk_artist("First", Some("UC-1")),
            mk_artist("Second No Id", None),
        ],
        album: Some(AlbumRef {
            name: "Night Album".into(),
            browse_id: Some("MPRE-1".into()),
        }),
        ..mk_track("v1", None, 0, None, None)
    });

    open_track_link(&item, MetadataLinkTarget::Artist(0), &mut app);
    assert_eq!(app.active_tab, GuiTab::Browse);
    assert_eq!(app.browse_target, "UC-1");

    open_track_link(&item, MetadataLinkTarget::Album, &mut app);
    assert_eq!(app.active_tab, GuiTab::Browse);
    assert_eq!(app.browse_target, "MPRE-1");

    open_track_link(&item, MetadataLinkTarget::Artist(1), &mut app);
    assert_eq!(app.active_tab, GuiTab::Search);
    assert_eq!(app.catalog_query, "Second No Id");
    let cmds: Vec<WorkerCmd> = rx.try_iter().collect();
    assert!(
        cmds.iter().any(
            |c| matches!(c, WorkerCmd::SearchCatalog { query, .. } if query == "Second No Id")
        )
    );
}

#[test]
fn reveal_local_and_radio_route_to_matching_subview_and_artist() {
    let (mut app, _rx) = app();
    let lt = LocalTrack {
        path: "/m/one.flac".into(),
        mtime: 1,
        title: "One".into(),
        artist: "Local Hero".into(),
        album: "Tape".into(),
        duration_sec: Some(120),
        track_number: Some(1),
        cover_path: None,
    };
    app.local_lib.tracks = std::sync::Arc::from(vec![lt.clone()]);
    let local_item = PlayableItem::from_local_track(&lt);
    app.play_queue.start_with_items_from(
        vec![local_item.clone()],
        ListOrigin::LocalFavorites,
        0,
        1,
    );
    reveal_playing_entry(&mut app);
    assert_eq!(app.active_tab, GuiTab::LocalLibrary);
    assert_eq!(app.local_lib.sub_view, LocalSubView::Favorites);

    open_track_link(&local_item, MetadataLinkTarget::Artist(0), &mut app);
    assert_eq!(app.active_tab, GuiTab::LocalLibrary);
    assert_eq!(app.local_lib.sub_view, LocalSubView::Artists);
    assert_eq!(app.local_lib.filter, "Local Hero");

    let fav_st = mk_station("u-fav", "Jazz FM");
    app.radio.favorites.push(fav_st.clone());
    let radio_item = crate::radio_state::station_to_playable(&fav_st);
    app.play_queue.start_with_items(vec![radio_item], 0, 1);
    reveal_playing_entry(&mut app);
    assert_eq!(app.active_tab, GuiTab::Radio);
    assert_eq!(app.radio.sub_view, RadioSubView::Favorites);
    assert_eq!(
        app.radio
            .selected_station
            .as_ref()
            .map(|s| s.stationuuid.as_str()),
        Some("u-fav")
    );
}

#[test]
fn browse_history_cache_is_bounded() {
    let mut cache = BrowseHistoryCache::default();
    for i in 0..(BROWSE_HISTORY_CACHE_CAP + 4) {
        cache.insert(BrowsePage {
            browse_id: format!("B-{i}"),
            kind: BrowsePageKind::Album,
            title: format!("Title {i}"),
            subtitle: None,
            artists: Vec::new(),
            thumbnail_url: None,
            sections: Vec::new(),
            tracks: Vec::new(),
            continuation: None,
        });
    }
    assert!(cache.get("B-0").is_none());
    assert!(
        cache
            .get(&format!("B-{}", BROWSE_HISTORY_CACHE_CAP + 3))
            .is_some()
    );
}

#[path = "reveal_search_tests.rs"]
mod search_tests;
