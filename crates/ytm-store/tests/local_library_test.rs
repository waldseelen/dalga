use std::fs;
use std::path::Path;

use lofty::prelude::{Accessor, TagExt};
use lofty::tag::{Tag, TagType};
use tempfile::TempDir;
use ytm_store::{
    LocalPlaylist, SqliteStore, expand_drop_paths, export_local_playlist_m3u8,
    import_local_playlist_m3u8,
};

fn write_tagged_wav(path: &Path, title: &str, artist: &str, album: &str) {
    // Minimal 1-second 8000Hz 8-bit mono PCM WAV header + silence.
    let data_len: u32 = 8000;
    let riff_len: u32 = 36 + data_len;
    let mut wav = Vec::with_capacity((44 + data_len) as usize);
    wav.extend_from_slice(b"RIFF");
    wav.extend_from_slice(&riff_len.to_le_bytes());
    wav.extend_from_slice(b"WAVE");
    wav.extend_from_slice(b"fmt ");
    wav.extend_from_slice(&16u32.to_le_bytes());
    wav.extend_from_slice(&1u16.to_le_bytes()); // PCM
    wav.extend_from_slice(&1u16.to_le_bytes()); // mono
    wav.extend_from_slice(&8000u32.to_le_bytes()); // sample rate
    wav.extend_from_slice(&8000u32.to_le_bytes()); // byte rate
    wav.extend_from_slice(&1u16.to_le_bytes()); // block align
    wav.extend_from_slice(&8u16.to_le_bytes()); // bits/sample
    wav.extend_from_slice(b"data");
    wav.extend_from_slice(&data_len.to_le_bytes());
    wav.resize((44 + data_len) as usize, 128);
    fs::write(path, &wav).expect("write wav");

    let mut tag = Tag::new(TagType::Id3v2);
    tag.set_title(title.to_string());
    tag.set_artist(artist.to_string());
    tag.set_album(album.to_string());
    tag.save_to_path(path, lofty::config::WriteOptions::default())
        .expect("save id3v2 tag onto wav");
}

#[test]
fn local_scanner_indexes_updates_prunes_and_reports_corrupt_files_non_fatally() {
    let dir = TempDir::new().expect("temp dir");
    let music_dir = dir.path().join("music");
    let art_dir = dir.path().join("art");
    fs::create_dir_all(&music_dir).expect("mkdir");

    let track_a = music_dir.join("a.wav");
    let track_b = music_dir.join("b.wav");
    let corrupt = music_dir.join("broken.mp3");
    write_tagged_wav(&track_a, "Solar Flare", "Dalga Band", "Horizon");
    write_tagged_wav(&track_b, "Night Tide", "Dalga Band", "Horizon");
    fs::write(&corrupt, b"not valid mp3 bytes").expect("write corrupt");

    let store = SqliteStore::open_in_memory(None).expect("open store");
    let rep1 = store
        .sync_local_folders(std::slice::from_ref(&music_dir), Some(&art_dir))
        .expect("initial scan");
    assert_eq!(rep1.scanned, 3);
    assert_eq!(rep1.updated, 2);
    assert_eq!(rep1.pruned, 0);
    assert_eq!(rep1.errors.len(), 1);

    let tracks = store.load_local_tracks().expect("load tracks");
    assert_eq!(tracks.len(), 2);
    assert_eq!(tracks[0].artist, "Dalga Band");
    assert!(tracks.iter().any(|t| t.title == "Solar Flare"));

    // Search without network.
    let hits = store.search_local_tracks("Solar", 10).expect("search");
    assert_eq!(hits.len(), 1);
    assert_eq!(hits[0].title, "Solar Flare");

    // Modify track_a with a bumped mtime and delete track_b.
    write_tagged_wav(&track_a, "Solar Flare (Edit)", "Dalga Band", "Horizon");
    let future = std::time::SystemTime::now() + std::time::Duration::from_secs(5);
    let _ = fs::OpenOptions::new()
        .write(true)
        .open(&track_a)
        .expect("open")
        .set_modified(future);
    fs::remove_file(&track_b).expect("remove b");

    let rep2 = store
        .sync_local_folders(std::slice::from_ref(&music_dir), Some(&art_dir))
        .expect("rescan");
    assert_eq!(rep2.updated, 1);
    assert_eq!(rep2.pruned, 1);
    let tracks2 = store.load_local_tracks().expect("load after rescan");
    assert_eq!(tracks2.len(), 1);
    assert_eq!(tracks2[0].title, "Solar Flare (Edit)");
}

#[test]
fn drop_path_expansion_and_local_m3u8_roundtrip() {
    let dir = TempDir::new().expect("temp dir");
    let sub = dir.path().join("nested");
    fs::create_dir_all(&sub).expect("mkdir");
    let f1 = dir.path().join("song.flac");
    let f2 = sub.join("clip.mkv");
    let ignored = sub.join("notes.txt");
    fs::write(&f1, b"x").expect("f1");
    fs::write(&f2, b"x").expect("f2");
    fs::write(&ignored, b"x").expect("txt");

    let expanded = expand_drop_paths(&[dir.path().to_path_buf(), f1.clone()]);
    assert_eq!(expanded.len(), 2);
    assert!(expanded.contains(&f1));
    assert!(expanded.contains(&f2));

    let store = SqliteStore::open_in_memory(None).expect("open store");
    let paths = vec![
        f1.to_string_lossy().to_string(),
        f2.to_string_lossy().to_string(),
    ];
    let pl = LocalPlaylist {
        id: "lp-1".to_string(),
        name: "Roadtrip".to_string(),
        track_paths: paths.clone(),
    };
    store.save_local_playlist(&pl).expect("save local playlist");
    let loaded = store.load_local_playlists().expect("load local playlists");
    assert_eq!(loaded, vec![pl]);

    let m3u8 = export_local_playlist_m3u8(&paths, &[]);
    let back = import_local_playlist_m3u8(&m3u8);
    assert_eq!(back, paths);
}
