use ytm_media::{Container, Preset, parse_probe_json, presets_for};

#[test]
fn parses_single_video_and_playlist_fixtures() {
    let vid_raw = include_str!("fixtures/video.json");
    let vid = parse_probe_json(vid_raw).expect("parse video fixture");
    assert_eq!(vid.title, "Daft Punk - Voyager (Official Audio)");
    assert_eq!(vid.uploader.as_deref(), Some("Daft Punk"));
    assert_eq!(vid.duration_sec, Some(227));
    assert!(!vid.is_playlist);
    assert_eq!(vid.heights, vec![1080, 720, 480]);
    let presets = presets_for(&vid);
    assert!(presets.contains(&Preset::Video {
        max_height: Some(1080),
        container: Container::Mp4,
    }));
    assert!(!presets.contains(&Preset::Video {
        max_height: Some(2160),
        container: Container::Mp4,
    }));

    let pl_raw = include_str!("fixtures/playlist.json");
    let pl = parse_probe_json(pl_raw).expect("parse playlist fixture");
    assert!(pl.is_playlist);
    assert_eq!(pl.entries.len(), 2);
    assert_eq!(pl.entries[0].url, "https://www.youtube.com/watch?v=vid001");
    assert_eq!(pl.entries[1].title, "Track Two");
}

#[cfg(unix)]
#[tokio::test]
async fn fake_runner_streams_progress_and_returns_final_path() {
    use std::os::unix::fs::PermissionsExt;
    use std::path::PathBuf;
    use std::sync::Arc;
    use std::sync::atomic::AtomicBool;
    use ytm_media::{AudioFormat, DownloadSpec, run_download};

    let tmp = tempfile::tempdir().expect("tempdir");
    let fake_bin = tmp.path().join("fake-yt-dlp.sh");
    let out_file = tmp.path().join("song.mp3");
    let script = format!(
        "#!/bin/sh\n\
         echo 'DALGA_PROGRESS downloading|250|1000|NA|500|2'\n\
         echo 'DALGA_PROGRESS downloading|1000|1000|NA|500|0'\n\
         echo '{}'\n",
        out_file.display()
    );
    std::fs::write(&fake_bin, script).expect("write fake script");
    std::fs::set_permissions(&fake_bin, std::fs::Permissions::from_mode(0o755)).expect("chmod");

    let spec = DownloadSpec {
        url: "https://example.com/watch?v=123".into(),
        out_dir: tmp.path().to_path_buf(),
        preset: Preset::Audio {
            format: AudioFormat::Mp3,
        },
        embed_metadata: false,
        archive: None,
        no_playlist: true,
    };
    let mut updates = Vec::new();
    let res = run_download(
        &fake_bin,
        &PathBuf::from("/usr/bin/ffmpeg"),
        &spec,
        Arc::new(AtomicBool::new(false)),
        |p| updates.push(p),
    )
    .await
    .expect("fake download ok");

    assert_eq!(res, out_file);
    assert_eq!(updates.len(), 2);
    assert_eq!(updates[0].downloaded, 250);
    assert_eq!(updates[1].downloaded, 1000);
}
