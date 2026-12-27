//! Which lyrics command each kind of track sends, and which answers it accepts.

use std::path::Path;
use std::sync::mpsc;

use ytm_core::{LyricsPayload, LyricsProvider};

use super::*;
use crate::media_source::PlayableItem;

fn app_playing(item: PlayableItem) -> (YtmGuiApp, mpsc::Receiver<WorkerCmd>) {
    let (cmd_tx, cmd_rx) = mpsc::channel();
    let (_, evt_rx) = mpsc::channel();
    let mut app = YtmGuiApp::init_with_channels(cmd_tx, evt_rx, "./backups".into(), None);
    app.play_queue.start_with_items(vec![item], 0, 1);
    while cmd_rx.try_recv().is_ok() {}
    (app, cmd_rx)
}

#[test]
fn local_file_asks_its_own_lookup_once_and_shows_the_answer() {
    let (mut app, cmds) = app_playing(PlayableItem::from_local_path(Path::new("/music/Song.mp3")));
    // Left over from an earlier YouTube track: must not lead to a YouTube request.
    app.lyrics_browse_id = Some("MPLYt_old".into());
    for _ in 0..3 {
        request_providers(&mut app, ResolvedLang::En);
    }
    let sent: Vec<WorkerCmd> = cmds.try_iter().collect();
    let [
        WorkerCmd::LoadLocalFileLyrics {
            track_key, path, ..
        },
    ] = sent.as_slice()
    else {
        panic!("expected exactly one local lookup, got {}", sent.len());
    };
    assert_eq!(path, Path::new("/music/Song.mp3"));

    let key = track_key.clone();
    let words = || LyricsPayload::Plain("words".into());
    payload_loaded(
        &mut app,
        "file:/music/Other.mp3",
        LyricsProvider::LocalFile,
        Ok(Some(words())),
    );
    assert!(matches!(app.lyrics_payload, AsyncState::Loading(_)));
    payload_loaded(&mut app, &key, LyricsProvider::LocalFile, Ok(Some(words())));
    assert!(matches!(&app.lyrics_payload, AsyncState::Ready(Some(p)) if *p == words()));
    meta_loaded(&mut app, &key, 250, None);
    assert_eq!(app.lyrics_ui.offset_ms, 250);
}

#[test]
fn lyrics_keys_identify_their_own_source_only() {
    let local = MediaSource::LocalFile {
        path: "a.mp3".into(),
    };
    assert!(local.has_lyrics_key(&local.lyrics_key().expect("key")));
    let yt = MediaSource::YouTube {
        video_id: "abc".into(),
    };
    assert_eq!(yt.lyrics_key().as_deref(), Some("abc"));
    assert!(yt.has_lyrics_key("abc") && !yt.has_lyrics_key("file:abc"));
}
