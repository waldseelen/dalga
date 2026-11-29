use std::time::Instant;

use ytm_core::{
    AlbumRef, ArtistRef, MusicVideoType, Playlist, PlaylistPrivacy, Track, TrackAvailability,
};
use ytm_ops::{
    DedupeConfig, RouteActionKind, RouteGroupBy, SmartRouteConfig, TitleMatchMode,
    group_route_tracks, plan_dedupe, plan_route_transfer, plan_smart_route,
};

fn mk_track(
    video_id: &str,
    set_id: Option<&str>,
    pos: usize,
    title: &str,
    artist: &str,
    album: Option<&str>,
    duration_sec: Option<u32>,
) -> Track {
    Track {
        video_id: video_id.to_string(),
        set_video_id: set_id.map(str::to_string),
        title: title.to_string(),
        artists: if artist.is_empty() {
            Vec::new()
        } else {
            vec![ArtistRef {
                name: artist.to_string(),
                browse_id: None,
            }]
        },
        album: album.map(|name| AlbumRef {
            name: name.to_string(),
            browse_id: None,
        }),
        duration_sec,
        music_video_type: MusicVideoType::AudioTrack,
        availability: TrackAvailability::Available,
        position: pos,
        release_year: None,
        thumbnail_url: None,
    }
}

fn mk_playlist(id: &str, title: &str, tracks: Vec<Track>) -> Playlist {
    Playlist {
        id: id.to_string(),
        title: title.to_string(),
        description: None,
        privacy: PlaylistPrivacy::Private,
        track_count: tracks.len(),
        owned: true,
        tracks,
    }
}

#[test]
fn smart_route_respects_threshold_axes_and_title_modes() {
    let source = mk_playlist(
        "PL_POOL",
        "Big Pool",
        vec![
            mk_track(
                "DP1",
                Some("S1"),
                0,
                "Instant Crush",
                "Daft Punk",
                Some("Random Access Memories"),
                Some(337),
            ),
            mk_track(
                "DP2",
                Some("S2"),
                1,
                "Get Lucky",
                "Daft Punk",
                Some("Random Access Memories"),
                Some(248),
            ),
            mk_track(
                "T1",
                Some("S3"),
                2,
                "Midnight City Night Drive",
                "Unknown Indie",
                None,
                Some(240),
            ),
        ],
    );

    let pop = mk_playlist(
        "PL_POP",
        "Pop",
        vec![
            mk_track(
                "DP_A",
                Some("P1"),
                0,
                "One More Time",
                "Daft Punk",
                Some("Discovery"),
                Some(320),
            ),
            mk_track(
                "DP_B",
                Some("P2"),
                1,
                "Get Lucky",
                "Daft Punk",
                Some("Random Access Memories"),
                Some(248),
            ),
            mk_track(
                "DP_C",
                Some("P3"),
                2,
                "Harder Better Faster Stronger",
                "Daft Punk",
                Some("Discovery"),
                Some(224),
            ),
        ],
    );

    let synth = mk_playlist(
        "PL_SYNTH",
        "Synthwave",
        vec![
            mk_track(
                "S_A",
                Some("Y1"),
                0,
                "Aerodynamic",
                "Daft Punk",
                Some("Discovery"),
                Some(212),
            ),
            mk_track(
                "S_B",
                Some("Y2"),
                1,
                "Midnight City Night Lights",
                "M83",
                None,
                Some(243),
            ),
        ],
    );

    // Threshold 2: DP1 matches Pop (3 artist tracks), NOT Synthwave (only 1 Daft Punk).
    let cfg_t2 = SmartRouteConfig {
        min_matches: 2,
        ..SmartRouteConfig::default()
    };
    let plan_t2 = plan_smart_route(&source, &[pop.clone(), synth.clone()], &cfg_t2).unwrap();
    assert_eq!(plan_t2.target_playlists_scanned, 2);
    assert_eq!(plan_t2.tracks[0].candidates.len(), 1);
    assert_eq!(plan_t2.tracks[0].candidates[0].target_playlist_id, "PL_POP");
    assert_eq!(plan_t2.tracks[0].candidates[0].artist_matches, 3);
    assert!(!plan_t2.tracks[0].candidates[0].already_in_target);

    // DP2 ("Get Lucky") is already in Pop by canonical artist::title.
    assert!(plan_t2.tracks[1].candidates[0].already_in_target);

    // Threshold 1 + LooseFuzzy title mode: Synthwave now appears for DP1 (1 match) and T1 (loose title).
    let cfg_t1_loose = SmartRouteConfig {
        min_matches: 1,
        title_mode: TitleMatchMode::LooseFuzzy,
        ..SmartRouteConfig::default()
    };
    let plan_t1 = plan_smart_route(&source, &[pop.clone(), synth.clone()], &cfg_t1_loose).unwrap();
    assert_eq!(plan_t1.tracks[0].candidates.len(), 2);
    assert_eq!(plan_t1.tracks[2].candidates.len(), 1);
    assert_eq!(
        plan_t1.tracks[2].candidates[0].target_playlist_id,
        "PL_SYNTH"
    );

    // Grouping by Artist groups DP1 + DP2 under "Daft Punk" pointing to Pop.
    let groups = group_route_tracks(&plan_t2, RouteGroupBy::Artist);
    let dp_group = groups.iter().find(|g| g.label == "Daft Punk").unwrap();
    assert_eq!(dp_group.source_indices, vec![0, 1]);
    assert_eq!(dp_group.top_target_id.as_deref(), Some("PL_POP"));
    assert_eq!(dp_group.already_in_top_target_count, 1);
}

#[test]
fn route_transfer_dedupe_on_move_skips_readd_and_removes_from_source() {
    let target = mk_playlist(
        "PL_POP",
        "Pop",
        vec![mk_track(
            "V_EXIST",
            Some("T1"),
            0,
            "Get Lucky",
            "Daft Punk",
            None,
            Some(248),
        )],
    );
    let selected = vec![
        mk_track(
            "V_NEW",
            Some("S1"),
            0,
            "Instant Crush",
            "Daft Punk",
            None,
            Some(337),
        ),
        mk_track(
            "V_EXIST",
            Some("S2"),
            1,
            "Get Lucky",
            "Daft Punk",
            None,
            Some(248),
        ),
    ];

    let move_plan =
        plan_route_transfer("PL_POOL", "Pool", &target, &selected, RouteActionKind::Move);
    assert_eq!(move_plan.tracks_to_add.len(), 1);
    assert_eq!(move_plan.tracks_to_add[0].video_id, "V_NEW");
    assert_eq!(move_plan.tracks_to_remove_from_source.len(), 2);
    assert_eq!(move_plan.already_in_target_removed.len(), 1);
    assert_eq!(move_plan.already_in_target_removed[0].video_id, "V_EXIST");

    let copy_plan =
        plan_route_transfer("PL_POOL", "Pool", &target, &selected, RouteActionKind::Copy);
    assert_eq!(copy_plan.tracks_to_add.len(), 1);
    assert!(copy_plan.tracks_to_remove_from_source.is_empty());
}

#[test]
fn dedupe_v2_preserves_variants_and_is_order_independent() {
    let tracks = vec![
        mk_track(
            "V_STUDIO",
            Some("S1"),
            0,
            "Hotel California",
            "Eagles",
            Some("Hotel California"),
            Some(391),
        ),
        mk_track(
            "V_LIVE",
            Some("S2"),
            1,
            "Hotel California (Live)",
            "Eagles",
            None,
            Some(395),
        ),
        mk_track(
            "V_ACOUSTIC",
            Some("S3"),
            2,
            "Hotel California (Acoustic)",
            "Eagles",
            None,
            Some(392),
        ),
        mk_track(
            "V_DUP",
            Some("S4"),
            3,
            "Hotel California (Official Audio)",
            "Eagles",
            None,
            Some(391),
        ),
    ];
    let playlist = mk_playlist("PL_VAR", "Variants", tracks.clone());

    // Default preserve_variants = true: Studio + Official Audio collapse; Live & Acoustic survive!
    let plan = plan_dedupe(&playlist, &DedupeConfig::default()).unwrap();
    assert_eq!(plan.clusters.len(), 1);
    assert_eq!(plan.clusters[0].keeper.video_id, "V_STUDIO");
    assert_eq!(plan.clusters[0].removals.len(), 1);
    assert_eq!(plan.clusters[0].removals[0].video_id, "V_DUP");

    // preserve_variants = false: all 4 collapse into 1 cluster.
    let collapse_cfg = DedupeConfig {
        preserve_variants: false,
        ..DedupeConfig::default()
    };
    let collapsed = plan_dedupe(&playlist, &collapse_cfg).unwrap();
    assert_eq!(collapsed.clusters.len(), 1);
    assert_eq!(collapsed.clusters[0].removals.len(), 3);

    // Order independence check (reversed input yields identical cluster count & removals).
    let mut rev_tracks = tracks;
    rev_tracks.reverse();
    let rev_plan = plan_dedupe(
        &mk_playlist("PL_VAR_R", "Rev", rev_tracks),
        &DedupeConfig::default(),
    )
    .unwrap();
    assert_eq!(rev_plan.clusters.len(), 1);
    assert_eq!(rev_plan.total_removals, 1);
}

#[test]
fn smart_route_and_dedupe_scale_smoothly_on_2000_tracks() {
    let source_tracks: Vec<Track> = (0..2000)
        .map(|i| {
            mk_track(
                &format!("VID_{i}"),
                Some(&format!("SET_{i}")),
                i,
                &format!("Track Number {i}"),
                &format!("Artist {}", i % 120),
                Some(&format!("Album {}", i % 250)),
                Some(200 + (i as u32 % 60)),
            )
        })
        .collect();
    let source = mk_playlist("PL_2000", "Big 2000", source_tracks);

    let targets: Vec<Playlist> = (0..30)
        .map(|p| {
            let tks = (0..80)
                .map(|j| {
                    mk_track(
                        &format!("T_{p}_{j}"),
                        Some(&format!("TS_{p}_{j}")),
                        j,
                        &format!("Target Song {p} {j}"),
                        &format!("Artist {}", (p * 4 + j) % 120),
                        Some(&format!("Album {}", (p * 7 + j) % 250)),
                        Some(210),
                    )
                })
                .collect();
            mk_playlist(&format!("PL_T_{p}"), &format!("Target {p}"), tks)
        })
        .collect();

    let t0 = Instant::now();
    let route_plan = plan_smart_route(&source, &targets, &SmartRouteConfig::default()).unwrap();
    let route_ms = t0.elapsed().as_millis();
    assert_eq!(route_plan.tracks.len(), 2000);
    assert!(route_plan.matched_track_count > 0);
    // Release-mode target is < 50 ms (TASKS.md Task 39.1); debug CI runners are
    // unoptimized and far slower, so this guard only catches gross regressions.
    assert!(route_ms < 5000, "SmartRoute took too long: {route_ms}ms");

    let t1 = Instant::now();
    let dedupe_plan = plan_dedupe(&source, &DedupeConfig::default()).unwrap();
    let dedupe_ms = t1.elapsed().as_millis();
    assert_eq!(dedupe_plan.total_removals, 0);
    assert!(dedupe_ms < 5000, "Dedupe v2 took too long: {dedupe_ms}ms");
}
