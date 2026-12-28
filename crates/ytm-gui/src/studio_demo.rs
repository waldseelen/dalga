//! Made-up playlists with finished Studio results, for tests and the screenshot harness.

use std::collections::HashMap;

use ytm_core::{
    AlbumRef, ArtistRef, FetchManifest, MusicVideoType, Playlist, PlaylistPrivacy, PlaylistSummary,
    SessionStatus, Track, TrackAvailability,
};
use ytm_enrich::{GenreBucket, GenreSplitPlan};
use ytm_ops::{
    DedupeConfig, MatchMode, SetAlgebraOp, SmartRouteConfig, plan_dedupe, plan_set_op,
    plan_smart_route, plan_sort, scan_playlist_health,
};

use crate::app::YtmGuiApp;
use crate::state::AsyncState;

pub(crate) const SOURCE_ID: &str = "PL_POOL";

fn track(pos: usize, video: &str, title: &str, artist: &str, album: &str) -> Track {
    Track {
        video_id: video.to_string(),
        set_video_id: Some(format!("set_{pos}")),
        title: title.to_string(),
        artists: vec![ArtistRef {
            name: artist.to_string(),
            browse_id: None,
        }],
        album: Some(AlbumRef {
            name: album.to_string(),
            browse_id: None,
        }),
        duration_sec: Some(200 + pos as u32),
        music_video_type: MusicVideoType::AudioTrack,
        availability: TrackAvailability::Available,
        position: pos,
        release_year: None,
        thumbnail_url: None,
    }
}

fn playlist(id: &str, title: &str, owned: bool, tracks: Vec<Track>) -> Playlist {
    Playlist {
        id: id.to_string(),
        title: title.to_string(),
        description: None,
        privacy: PlaylistPrivacy::Private,
        owned,
        track_count: tracks.len(),
        tracks,
    }
}

fn library() -> Vec<Playlist> {
    let mut pool = vec![
        track(0, "v1", "Midnight Harbor", "Nora Solis", "Coastal Echoes"),
        track(1, "v2", "Amber Frequency", "Kaito Wave", "Analog Tides"),
        track(2, "v1", "Midnight Harbor", "Nora Solis", "Coastal Echoes"),
        track(3, "v3", "Velvet Horizon", "Mina Kaya", "Nocturne IV"),
        track(4, "v4", "Amber Frequency", "Kaito Wave", "Analog Tides"),
        track(5, "v5", "Glass Currents", "Soren Lind", "Nordic Drift"),
        track(6, "v6", "Kayıp Şarkı", "Mina Kaya", "Nocturne IV"),
    ];
    pool[3].music_video_type = MusicVideoType::UserGenerated;
    pool[6].availability = TrackAvailability::Deleted;
    let calm = vec![
        track(0, "c1", "Low Tide", "Nora Solis", "Coastal Echoes"),
        track(1, "c2", "Sea Glass", "Nora Solis", "Coastal Echoes"),
        track(2, "v1", "Midnight Harbor", "Nora Solis", "Coastal Echoes"),
    ];
    let drive = vec![
        track(0, "d1", "Carrier Signal", "Kaito Wave", "Analog Tides"),
        track(1, "d2", "Tape Hiss", "Kaito Wave", "Analog Tides"),
    ];
    vec![
        playlist(SOURCE_ID, "Karışık Havuz", true, pool),
        playlist("PL_CALM", "Sakin Akşamlar", true, calm),
        playlist("PL_DRIVE", "Gece Sürüşü", true, drive.clone()),
        playlist("PL_FOREIGN", "Someone Else's Mix", false, drive),
    ]
}

/// Load the demo library and put a finished result into every Studio tool.
pub(crate) fn fill(app: &mut YtmGuiApp) {
    let library = library();
    let (pool, calm) = (&library[0], &library[1]);
    app.session = AsyncState::Ready(SessionStatus {
        authenticated: true,
        account_name: Some("Demo".to_string()),
        channel_handle: None,
        auth_user: "0".to_string(),
        brand_page_id: None,
    });
    app.library = AsyncState::Ready(
        library
            .iter()
            .map(|p| PlaylistSummary {
                id: p.id.clone(),
                title: p.title.clone(),
                track_count: Some(p.tracks.len()),
                owned: p.owned,
                is_liked_music: false,
            })
            .collect(),
    );
    app.selected_playlist_id = Some(SOURCE_ID.to_string());
    app.studio_playlist_id = app.selected_playlist_id.clone();

    app.dedupe_plan = plan_dedupe(pool, &DedupeConfig::default())
        .map_or_else(|e| AsyncState::Failed(e.to_string()), AsyncState::Ready);
    app.sort_plan = plan_sort(pool, &app.sort_form.to_spec(), None)
        .map_or_else(|e| AsyncState::Failed(e.to_string()), AsyncState::Ready);
    let route = plan_smart_route(pool, &library, &SmartRouteConfig::default());
    app.smart_route_state
        .on_plan(route.map_err(|e| e.to_string()));
    let mut official = track(0, "official", "Velvet Horizon", "Mina Kaya", "Nocturne IV");
    official.duration_sec = pool.tracks[3].duration_sec;
    let found = HashMap::from([("v3".to_string(), vec![official])]);
    app.health_report = AsyncState::Ready(scan_playlist_health(pool, &found, 0.88));
    app.set_form.playlist_a = pool.id.clone();
    app.set_form.playlist_b = calm.id.clone();
    app.set_plan = plan_set_op(
        SetAlgebraOp::Diff,
        MatchMode::FuzzyNormalized,
        pool,
        calm,
        None,
        0.90,
    )
    .map_or_else(|e| AsyncState::Failed(e.to_string()), AsyncState::Ready);
    let bucket = |genre: &str, existing: Option<&str>, tracks: &[Track]| GenreBucket {
        genre: genre.to_string(),
        target_playlist_title: format!("{} - {genre}", pool.title),
        existing_playlist_id: existing.map(str::to_string),
        tracks_to_add: tracks.to_vec(),
        already_present_count: 0,
    };
    app.genre_plan = AsyncState::Ready((
        pool.clone(),
        GenreSplitPlan {
            source_playlist_id: pool.id.clone(),
            source_playlist_title: pool.title.clone(),
            buckets: vec![
                bucket("Electronic", None, &pool.tracks[0..3]),
                bucket("Ambient", Some("PL_CALM"), &pool.tracks[3..6]),
            ],
            skipped_small_buckets: 1,
            skipped_buckets: vec![bucket("Folk", None, &pool.tracks[6..])],
            track_details: HashMap::new(),
        },
    ));
    for p in library {
        app.playlist_manifests
            .insert(p.id.clone(), FetchManifest::from_playlist_complete(&p));
        app.playlist_cache.insert(p.id.clone(), p);
    }
}
