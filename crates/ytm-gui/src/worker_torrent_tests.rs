use super::*;

const MAGNET: &str = "magnet:?xt=urn:btih:c9e15763f722f23e98a29decdfae341b98d53056&dn=Demo+Album";

#[test]
fn a_valid_magnet_is_queued_with_its_name_and_the_download_folder() {
    let dir = tempfile::tempdir().expect("tempdir");
    let (title, spec) = plan_enqueue(MAGNET, dir.path(), Some("aria2c")).expect("accepted");
    assert_eq!(title, "Demo Album");
    assert_eq!(spec.url, MAGNET);
    assert_eq!(spec.out_dir, dir.path());
    assert!(spec.no_playlist && !spec.embed_metadata);
}

#[test]
fn bad_input_is_rejected_before_the_tool_check_and_without_touching_the_queue() {
    let dir = tempfile::tempdir().expect("tempdir");
    for bad in [
        "",
        "https://example.org/a.torrent",
        "magnet:?dn=x",
        "-x.torrent",
        "a.torrent",
    ] {
        assert_eq!(
            plan_enqueue(bad, dir.path(), None).unwrap_err(),
            TorrentRejection::Invalid,
            "{bad}"
        );
    }
}

#[test]
fn a_missing_aria2c_is_reported_plainly_and_a_missing_folder_is_refused() {
    let dir = tempfile::tempdir().expect("tempdir");
    assert_eq!(
        plan_enqueue(MAGNET, dir.path(), None).unwrap_err(),
        TorrentRejection::Aria2Missing
    );
    let missing = dir.path().join("does-not-exist");
    assert_eq!(
        plan_enqueue(MAGNET, &missing, Some("aria2c")).unwrap_err(),
        TorrentRejection::FolderMissing
    );
}

#[test]
fn a_torrent_file_is_queued_by_its_absolute_path() {
    let dir = tempfile::tempdir().expect("tempdir");
    let file = dir.path().join("album.torrent");
    std::fs::write(&file, b"d8:announce0:e").expect("write");
    let (title, spec) =
        plan_enqueue(&file.to_string_lossy(), dir.path(), Some("aria2c")).expect("accepted");
    assert_eq!(title, "album.torrent");
    assert_eq!(PathBuf::from(&spec.url), file);
}
