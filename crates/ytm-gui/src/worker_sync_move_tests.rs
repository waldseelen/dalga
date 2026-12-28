use std::sync::mpsc;

use ytm_core::{FetchCompleteness, TrackAvailability};
use ytm_store::SnapshotStore as _;

use super::*;
use crate::state::ConfirmedMutation;
use crate::sync_queue::{StagedEntry, StagedOp};
use crate::worker_exec::mock::{MockClient, mk_playlist, mk_track};
use crate::worker_exec::run_confirmed_mutation;

/// Run a move of `tracks` from SRC to an empty DST and return the calls the client saw.
async fn move_calls(tracks: Vec<Track>, refuse: Option<&str>) -> Vec<String> {
    let client = MockClient::default();
    let source = mk_playlist("SRC", tracks.clone());
    let target = mk_playlist("DST", Vec::new());
    client.insert(source.clone(), FetchCompleteness::Complete);
    client.insert(target.clone(), FetchCompleteness::Complete);
    *client.refuse_video.lock().unwrap() = refuse.map(str::to_string);
    let (tx, _rx) = mpsc::channel();
    let report = (&tx, ResolvedLang::En);
    let _ = execute_move_tracks(&client, ("SRC", &source), ("DST", &target), &tracks, report).await;
    client.calls.lock().unwrap().clone()
}

#[tokio::test]
async fn a_refused_song_stays_in_the_source() {
    let tracks = vec![
        mk_track("OK", Some("S1"), 0),
        mk_track("REFUSED", Some("S2"), 1),
    ];
    let calls = move_calls(tracks, Some("REFUSED")).await;
    assert_eq!(calls.last().map(String::as_str), Some("remove:SRC:1"));
}

#[tokio::test]
async fn an_unavailable_song_is_neither_added_nor_removed() {
    let mut dead = mk_track("DEAD", Some("S1"), 0);
    dead.availability = TrackAvailability::Deleted;
    let calls = move_calls(vec![dead, mk_track("OK", Some("S2"), 1)], None).await;
    assert_eq!(calls, ["add:DST:1", "remove:SRC:1"]);
}

#[tokio::test]
async fn a_partial_move_succeeds_through_the_queue_and_says_what_stayed() {
    let tracks = vec![
        mk_track("OK", Some("S1"), 0),
        mk_track("REFUSED", Some("S2"), 1),
    ];
    let client = MockClient::default();
    client.insert(
        mk_playlist("SRC", tracks.clone()),
        FetchCompleteness::Complete,
    );
    client.insert(mk_playlist("DST", Vec::new()), FetchCompleteness::Complete);
    *client.refuse_video.lock().unwrap() = Some("REFUSED".to_string());
    let store = ytm_store::SqliteStore::open_in_memory(None).expect("store");
    let (tx, rx) = mpsc::channel();
    let entries = vec![StagedEntry {
        id: 1,
        op: StagedOp::MoveTracks {
            source_playlist_id: "SRC".to_string(),
            source_playlist_title: "Src".to_string(),
            target_playlist_id: "DST".to_string(),
            target_playlist_title: "Dst".to_string(),
            tracks,
        },
        selected: true,
    }];
    let result = run_confirmed_mutation(
        &client,
        &store,
        ConfirmedMutation::ExecuteSync { entries },
        &tx,
        &eframe::egui::Context::default(),
        ResolvedLang::En,
    )
    .await;
    assert!(result.is_ok(), "{result:?}");
    let calls = client.calls.lock().unwrap().clone();
    assert!(calls.contains(&"remove:SRC:1".to_string()), "{calls:?}");
    let events: Vec<WorkerEvent> = rx.try_iter().collect();
    assert!(events.iter().any(|e| matches!(
        e,
        WorkerEvent::StatusToast { message, .. } if message.starts_with("1 song(s) could not be moved")
    )));
    assert!(events.iter().any(|e| matches!(
        e,
        WorkerEvent::SyncEntryFinished {
            outcome: crate::state::DispatchEntryOutcome::Succeeded { .. },
            ..
        }
    )));
}

/// Apply a move of OK and REFUSED into a new playlist that ends up holding `arrived`.
async fn new_playlist_calls(arrived: Option<Vec<Track>>) -> Vec<String> {
    let tracks = vec![
        mk_track("OK", Some("S1"), 0),
        mk_track("REFUSED", Some("S2"), 1),
    ];
    let client = MockClient::default();
    client.insert(
        mk_playlist("SRC", tracks.clone()),
        FetchCompleteness::Complete,
    );
    if let Some(arrived) = arrived {
        client.insert(
            mk_playlist("NEW_Rock", arrived),
            FetchCompleteness::Complete,
        );
    }
    let store = ytm_store::SqliteStore::open_in_memory(None).expect("store");
    let (tx, _rx) = mpsc::channel();
    let entries = vec![StagedEntry {
        id: 1,
        op: StagedOp::MoveToNewPlaylist {
            source_playlist_id: "SRC".to_string(),
            source_playlist_title: "Src".to_string(),
            title: "Rock".to_string(),
            description: String::new(),
            privacy: ytm_core::PlaylistPrivacy::Private,
            tracks,
        },
        selected: true,
    }];
    let (_, touched) = run_confirmed_mutation(
        &client,
        &store,
        ConfirmedMutation::ExecuteSync { entries },
        &tx,
        &eframe::egui::Context::default(),
        ResolvedLang::En,
    )
    .await
    .expect("applied");
    assert!(touched.contains(&"NEW_Rock".to_string()));
    let backups = store.list_snapshots(None).await.expect("snapshots");
    assert_eq!(backups.len(), 1, "the source is backed up first");
    client.calls.lock().unwrap().clone()
}

#[tokio::test]
async fn a_move_to_a_new_playlist_removes_only_what_arrived() {
    let calls = new_playlist_calls(Some(vec![mk_track("OK", Some("N1"), 0)])).await;
    assert_eq!(calls, ["create:Rock", "remove:SRC:1"]);
}

#[tokio::test]
async fn a_new_playlist_that_cannot_be_read_removes_nothing() {
    assert_eq!(new_playlist_calls(None).await, ["create:Rock"]);
}
