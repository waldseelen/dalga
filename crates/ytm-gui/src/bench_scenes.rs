//! Frames of the real views over synthetic data, for `frame_budget` (no window, no network).

use std::sync::mpsc::{self, Receiver, Sender};

use eframe::egui;
use ytm_core::{
    ArtistRef, BrowsePage, BrowsePageKind, BrowseSection, MusicVideoType, Playlist,
    PlaylistPrivacy, SearchPage, Track, TrackAvailability,
};
use ytm_store::LocalTrack;

use crate::app::YtmGuiApp;
use crate::artwork::ArtworkCache;
use crate::local_state::LocalSubView;
use crate::state::{AsyncState, GuiTab, InspectColumn, WorkerCmd, WorkerEvent};
use crate::views::local_library_detail::LocalDetail;

/// One measured screen; the number is the list length.
#[derive(Debug, Clone, Copy)]
pub enum Scene {
    BrowseList(usize),
    SearchResults(usize),
    /// Unified Search page filtering over `n` local tracks.
    SearchLocal(usize),
    Inspector(usize),
    /// Sorted by title with half of the rows selected.
    InspectorSorted(usize),
    Queue(usize),
    LocalSongs(usize),
    /// Songs with text in the filter box.
    LocalSongsFiltered(usize),
    LocalFavorites(usize),
    LocalArtists(usize),
    /// An open local playlist holding every tenth library track.
    LocalPlaylist(usize),
    /// Lyrics panel displaying `n` word-timed lines.
    LyricsWordTimed(usize),
}

pub struct BenchApp {
    app: YtmGuiApp,
    ctx: egui::Context,
    scene: Scene,
    // Keeps both worker channels open, as in the running app.
    _worker: (Receiver<WorkerCmd>, Sender<WorkerEvent>),
}

fn track(i: usize) -> Track {
    Track {
        video_id: format!("video{i:06}"),
        set_video_id: Some(format!("set{i:06}")),
        position: i,
        title: format!("Track title number {}", (i * 7919) % 10_007),
        artists: vec![ArtistRef {
            name: format!("Artist {}", i % 200),
            browse_id: Some(format!("UC{}", i % 200)),
        }],
        album: None,
        duration_sec: Some(180),
        release_year: None,
        music_video_type: MusicVideoType::AudioTrack,
        availability: TrackAvailability::Available,
        thumbnail_url: None,
    }
}

fn tracks(n: usize) -> Vec<Track> {
    (0..n).map(track).collect()
}

fn local_tracks(n: usize) -> Vec<LocalTrack> {
    (0..n)
        .map(|i| LocalTrack {
            path: format!("/music/{i}.flac"),
            mtime: 1,
            title: format!("Track {i}"),
            artist: format!("Artist {}", i % 200),
            album: format!("Album {}", i % 500),
            duration_sec: Some(200),
            track_number: Some(1),
            cover_path: None,
        })
        .collect()
}

impl BenchApp {
    #[must_use]
    pub fn new(scene: Scene) -> Self {
        let (cmd_tx, cmd_rx) = mpsc::channel();
        let (evt_tx, evt_rx) = mpsc::channel();
        let mut app = YtmGuiApp::init_with_channels(cmd_tx, evt_rx, String::new(), None);
        app.artwork = ArtworkCache::offline();
        apply(&mut app, scene);
        let ctx = egui::Context::default();
        egui_extras::install_image_loaders(&ctx);
        crate::fonts::install(&ctx);
        if matches!(scene, Scene::LocalPlaylist(_)) {
            LocalDetail::open(
                &ctx,
                LocalDetail::Playlist {
                    id: "bench".to_string(),
                    name: "Bench".to_string(),
                },
            );
        }
        Self {
            app,
            ctx,
            scene,
            _worker: (cmd_rx, evt_tx),
        }
    }

    /// Run one 1280x820 frame of the central panel.
    pub fn frame(&mut self) {
        let input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(1280.0, 820.0),
            )),
            ..Default::default()
        };
        let app = &mut self.app;
        let scene = self.scene;
        let _ = self.ctx.run(input, |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| {
                if matches!(scene, Scene::LyricsWordTimed(_)) {
                    crate::views::lyrics_panel::show_lyrics_section(ui, app);
                } else {
                    crate::tab_router::show_central_panel(ui, app);
                }
            });
        });
    }
}

fn apply(app: &mut YtmGuiApp, scene: Scene) {
    match scene {
        Scene::BrowseList(n) => {
            app.active_tab = GuiTab::Browse;
            app.browse_state = AsyncState::Ready(BrowsePage {
                browse_id: app.browse_target.clone(),
                kind: BrowsePageKind::Home,
                title: "Home".to_string(),
                subtitle: None,
                artists: Vec::new(),
                thumbnail_url: None,
                sections: vec![BrowseSection {
                    title: "Tracks".to_string(),
                    cards: Vec::new(),
                    tracks: tracks(n),
                    browse_id: None,
                    browse_params: None,
                }],
                tracks: Vec::new(),
                continuation: None,
            });
        }
        Scene::SearchResults(n) => {
            app.active_tab = GuiTab::Search;
            app.catalog_results = AsyncState::Ready(SearchPage {
                tracks: tracks(n),
                cards: Vec::new(),
                continuation: None,
            });
            // The results belong to the typed query, or the page would not show them.
            app.search_controller.query = "bench".to_string();
            app.search_controller.catalog_request = Some(("bench".to_string(), app.catalog_filter));
        }
        Scene::SearchLocal(n) => {
            app.active_tab = GuiTab::Search;
            app.gui_config.app_mode = Some(crate::state::AppMode::LocalMusic);
            app.local_lib.tracks = local_tracks(n).into();
            app.search_controller.query = "album 4".to_string();
            app.catalog_query = "album 4".to_string();
        }
        Scene::Inspector(n) | Scene::InspectorSorted(n) => {
            app.active_tab = GuiTab::Inspector;
            app.selected_playlist_id = Some("PL".to_string());
            app.playlist_cache.insert(
                "PL".to_string(),
                Playlist {
                    id: "PL".to_string(),
                    title: "Bench".to_string(),
                    description: None,
                    privacy: PlaylistPrivacy::Private,
                    owned: true,
                    track_count: n,
                    tracks: tracks(n),
                },
            );
            if matches!(scene, Scene::InspectorSorted(_)) {
                app.inspect_sort.column = InspectColumn::Title;
                app.inspect_selected = (0..n / 2).collect();
            }
        }
        Scene::Queue(n) => {
            app.active_tab = GuiTab::QueueLyrics;
            app.play_queue.start_with(tracks(n), 0, 1);
        }
        Scene::LocalSongs(n) => local(app, n, LocalSubView::Songs),
        Scene::LocalSongsFiltered(n) => {
            local(app, n, LocalSubView::Songs);
            app.local_lib.filter = "album 4".to_string();
        }
        Scene::LocalFavorites(n) => {
            local(app, n, LocalSubView::Favorites);
            app.favorite_ids = (0..n)
                .step_by(10)
                .map(|i| format!("file:/music/{i}.flac"))
                .collect();
        }
        Scene::LocalArtists(n) => local(app, n, LocalSubView::Artists),
        Scene::LocalPlaylist(n) => {
            local(app, n, LocalSubView::Playlists);
            app.local_lib.playlists = vec![ytm_store::LocalPlaylist {
                id: "bench".to_string(),
                name: "Bench".to_string(),
                track_paths: (0..n)
                    .step_by(10)
                    .map(|i| format!("/music/{i}.flac"))
                    .collect(),
            }];
        }
        Scene::LyricsWordTimed(n) => {
            app.active_tab = GuiTab::QueueLyrics;
            let t = track(0);
            app.play_queue.start_with(vec![t], 0, 1);
            let lines: Vec<ytm_core::RichLine> = (0..n)
                .map(|i| {
                    let start = (i as u64) * 3_000;
                    let words = (0..6)
                        .map(|w| ytm_core::TimedWord {
                            start_ms: start + w * 400,
                            end_ms: start + w * 400 + 380,
                            text: format!("word{w} "),
                        })
                        .collect();
                    ytm_core::RichLine {
                        start_ms: start,
                        end_ms: start + 2_800,
                        text: format!("Line {i} word0 word1 word2 word3 word4 word5"),
                        words,
                        kind: ytm_core::LineKind::Lyric,
                    }
                })
                .collect();
            let payload = ytm_core::LyricsPayload::Rich(ytm_core::RichLyrics {
                lines,
                is_instrumental: false,
                source_provider: Some(ytm_core::LyricsProvider::Lrclib),
            });
            app.lyrics_ui.seed_loaded(
                "video000000",
                ytm_core::LyricsProvider::Lrclib,
                payload.clone(),
            );
            app.lyrics_payload = AsyncState::Ready(Some(payload));
            app.player.seek_absolute(300.0);
        }
    }
}

fn local(app: &mut YtmGuiApp, n: usize, view: LocalSubView) {
    app.active_tab = GuiTab::LocalLibrary;
    app.local_lib.tracks = local_tracks(n).into();
    app.local_lib.sub_view = view;
    app.local_lib.loaded_once = true;
}

/// Saving an `n`-item queue on a track change: the copy the UI makes, then the JSON the worker
/// writes. Returns the JSON length.
pub fn queue_save_steps(n: usize) -> (impl FnMut(), impl FnMut() -> usize) {
    let items: Vec<_> = tracks(n)
        .iter()
        .map(crate::media_source::PlayableItem::from)
        .collect();
    let mut queue = crate::play_queue::PlayQueue::default();
    queue.start_with_items(items, 0, 1);
    let snap = queue.to_snapshot(80.0);
    (
        move || {
            std::hint::black_box(queue.to_snapshot(80.0));
        },
        move || serde_json::to_string(&snap).map_or(0, |json| json.len()),
    )
}
