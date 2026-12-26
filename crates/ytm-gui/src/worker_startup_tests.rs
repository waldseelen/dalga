use std::collections::HashMap;
use std::path::Path;
use std::sync::mpsc;

use chrono::Utc;
use ytm_core::{FetchCompleteness, FetchManifest, Playlist, PlaylistPrivacy};
use ytm_store::CachedPlaylistRecord;

use super::*;
use crate::state::AppMode;

const WITH_MANIFEST: usize = 5;

fn playlist(id: &str) -> Playlist {
    Playlist {
        id: id.to_string(),
        title: id.to_string(),
        description: None,
        privacy: PlaylistPrivacy::Private,
        owned: true,
        track_count: 0,
        tracks: Vec::new(),
    }
}

/// `WITH_MANIFEST` cached playlists carrying a manifest, plus one without.
fn seeded_store() -> SqliteStore {
    let store = SqliteStore::open_in_memory(None).expect("open memory store");
    for n in 0..=WITH_MANIFEST {
        let manifest = (n < WITH_MANIFEST).then(|| FetchManifest {
            declared_track_count: Some(0),
            fetched_tracks: 0,
            available_tracks: 0,
            unavailable_tracks: 0,
            missing_set_video_id: 0,
            pages_fetched: 1,
            completeness: FetchCompleteness::Complete,
            fetched_at: Utc::now(),
        });
        store
            .upsert_cached_playlist_record(&CachedPlaylistRecord {
                playlist: playlist(&format!("PL_{n}")),
                manifest,
                fetched_at: 1_700_000_000,
            })
            .expect("seed cached record");
    }
    store
}

/// State without a client: `Bootstrap` never reaches the network.
fn state(root: &Path, app_mode: Option<AppMode>, store: SqliteStore) -> BackendState {
    let paths = AppPaths::from_root(root);
    paths.ensure_dirs().expect("ensure dirs");
    BackendState {
        paths,
        config: GuiAppConfig {
            app_mode,
            ..Default::default()
        },
        store: Arc::new(store),
        client: None,
        mutation_lock: Arc::new(AsyncMutex::new(())),
        active_jobs: HashMap::new(),
        next_job_id: 0,
        folder_watcher_stop: None,
        media_dl: Default::default(),
    }
}

async fn bootstrap(state: &mut BackendState) -> Vec<WorkerEvent> {
    let (tx, rx) = mpsc::channel();
    handle_cmd(state, WorkerCmd::Bootstrap, &tx, &egui::Context::default()).await;
    drop(tx);
    rx.into_iter().collect()
}

fn manifest_counts(events: &[WorkerEvent]) -> HashMap<String, usize> {
    let mut counts = HashMap::new();
    for event in events {
        if let WorkerEvent::PlaylistManifestLoaded { playlist_id, .. } = event {
            *counts.entry(playlist_id.clone()).or_insert(0) += 1;
        }
    }
    counts
}

fn cache_hydrations(events: &[WorkerEvent]) -> usize {
    events
        .iter()
        .filter(|e| matches!(e, WorkerEvent::PlaylistCacheHydrated(_)))
        .count()
}

fn each_manifest_once() -> HashMap<String, usize> {
    (0..WITH_MANIFEST).map(|n| (format!("PL_{n}"), 1)).collect()
}

#[tokio::test]
async fn bootstrap_without_credentials_hydrates_each_playlist_once() {
    let temp = tempfile::tempdir().expect("temp dir");
    let mut state = state(temp.path(), None, seeded_store());

    // The mode picker sends `Bootstrap` again: "once" holds per command.
    for _ in 0..2 {
        let events = bootstrap(&mut state).await;
        assert_eq!(manifest_counts(&events), each_manifest_once());
        assert_eq!(cache_hydrations(&events), 1);
        assert!(events.iter().any(|e| matches!(e, WorkerEvent::AuthMissing)));
    }
}

#[tokio::test]
async fn radio_start_reads_no_playlist_cache_until_youtube_is_picked() {
    let temp = tempfile::tempdir().expect("temp dir");
    let mut state = state(temp.path(), Some(AppMode::Radio), seeded_store());

    let events = bootstrap(&mut state).await;
    assert!(
        events
            .iter()
            .any(|e| matches!(e, WorkerEvent::YtStartupSkipped))
    );
    assert!(manifest_counts(&events).is_empty());
    assert_eq!(cache_hydrations(&events), 0);

    // The mode picker switches to YouTube and sends `Bootstrap` again.
    state.config.app_mode = Some(AppMode::YouTubeMusic);
    let events = bootstrap(&mut state).await;
    assert_eq!(manifest_counts(&events), each_manifest_once());
    assert_eq!(cache_hydrations(&events), 1);
}

async fn save_config_cmd(state: &mut BackendState, cfg: GuiAppConfig) -> Vec<WorkerEvent> {
    let (tx, rx) = mpsc::channel();
    let cmd = WorkerCmd::UpdateGuiConfig(cfg);
    handle_cmd(state, cmd, &tx, &egui::Context::default()).await;
    drop(tx);
    rx.into_iter().collect()
}

fn toasts(events: &[WorkerEvent]) -> usize {
    events
        .iter()
        .filter(|e| matches!(e, WorkerEvent::StatusToast { .. }))
        .count()
}

#[tokio::test]
async fn a_zoom_change_is_saved_quietly_without_echo_or_library_reload() {
    let temp = tempfile::tempdir().expect("temp dir");
    let mut state = state(temp.path(), Some(AppMode::Radio), seeded_store());
    state.config.watched_folders = vec!["C:/music".into()];

    let zoomed = GuiAppConfig {
        ui_scale: 1.25,
        ..state.config.clone()
    };
    let events = save_config_cmd(&mut state, zoomed.clone()).await;
    assert!((state.config.ui_scale - 1.25).abs() < 1e-6);
    assert_eq!(toasts(&events), 0, "{events:?}");
    assert!(
        !events
            .iter()
            .any(|e| matches!(e, WorkerEvent::GuiConfigLoaded(_)))
    );
    let folders_changed = |events: &[WorkerEvent]| {
        events.iter().any(|e| {
            matches!(
                e,
                WorkerEvent::GuiConfigSaved {
                    folders_changed: true
                }
            )
        })
    };
    assert!(!folders_changed(&events));

    let changed = GuiAppConfig {
        reduced_motion: true,
        watched_folders: Vec::new(),
        ..zoomed.clone()
    };
    let events = save_config_cmd(&mut state, changed.clone()).await;
    assert_eq!(toasts(&events), 1);
    assert!(folders_changed(&events));
    // Pressing Save with nothing changed still answers.
    assert_eq!(toasts(&save_config_cmd(&mut state, changed).await), 1);
}

#[tokio::test]
async fn switching_from_radio_to_youtube_loads_the_saved_session() {
    let temp = tempfile::tempdir().expect("temp dir");
    let mut state = state(temp.path(), Some(AppMode::Radio), seeded_store());
    let creds = ytm_core::AuthCredentials {
        cookie: "SAPISID=test".into(),
        user_agent: "test".into(),
        x_goog_authuser: None,
        x_goog_page_id: None,
        x_goog_visitor_id: None,
    };
    std::fs::write(
        state.paths.auth_file(),
        serde_json::to_vec(&creds).expect("json"),
    )
    .expect("write auth");
    let next = GuiAppConfig {
        app_mode: Some(AppMode::YouTubeMusic),
        ..state.config.clone()
    };
    save_config_cmd(&mut state, next).await;
    assert!(state.client.is_some());
}

#[tokio::test]
async fn commands_without_an_account_are_answered_instead_of_dropped() {
    let temp = tempfile::tempdir().expect("temp dir");
    let mut state = state(temp.path(), None, seeded_store());
    let (tx, rx) = mpsc::channel();
    let ctx = egui::Context::default();
    for cmd in [
        WorkerCmd::LoadPlaylist("PL".into()),
        WorkerCmd::FetchSearchSuggestions {
            req_id: 1,
            query: "a".into(),
        },
        WorkerCmd::LoadWatchNext {
            video_id: "V".into(),
            playlist_id: None,
            seed_radio: false,
        },
    ] {
        handle_cmd(&mut state, cmd, &tx, &ctx).await;
    }
    let events: Vec<WorkerEvent> = rx.try_iter().collect();
    assert!(matches!(
        events.as_slice(),
        [
            WorkerEvent::PlaylistLoaded { result: Err(_), .. },
            WorkerEvent::SearchSuggestionsLoaded { result: Err(_), .. },
            WorkerEvent::WatchNextLoaded { result: Err(_), .. },
        ]
    ));
}

#[tokio::test]
async fn opening_a_youtube_tab_after_a_radio_start_loads_the_saved_lists() {
    let temp = tempfile::tempdir().expect("temp dir");
    let mut state = state(temp.path(), Some(AppMode::Radio), seeded_store());
    let (tx, rx) = mpsc::channel();
    let ctx = egui::Context::default();
    handle_cmd(&mut state, WorkerCmd::OpenYouTube, &tx, &ctx).await;
    let events: Vec<WorkerEvent> = rx.try_iter().collect();
    assert_eq!(manifest_counts(&events), each_manifest_once());
    assert_eq!(cache_hydrations(&events), 1);
    assert!(events.iter().any(|e| matches!(e, WorkerEvent::AuthMissing)));
}
