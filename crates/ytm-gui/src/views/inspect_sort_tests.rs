use super::*;

fn playlist(titles: &[&str]) -> Arc<Playlist> {
    let tracks: Vec<serde_json::Value> = titles
        .iter()
        .enumerate()
        .map(|(i, title)| {
            serde_json::json!({
                "video_id": format!("v{i}"), "set_video_id": null, "position": i, "title": title,
                "artists": [], "album": null, "duration_sec": 1, "release_year": null,
                "music_video_type": "AudioTrack", "availability": "Available"
            })
        })
        .collect();
    Arc::new(Playlist {
        id: "PL".into(),
        title: "T".into(),
        description: None,
        privacy: ytm_core::PlaylistPrivacy::Private,
        owned: true,
        track_count: titles.len(),
        tracks: serde_json::from_value(serde_json::Value::Array(tracks)).expect("tracks"),
    })
}

fn by_title(asc: bool) -> InspectSortState {
    InspectSortState {
        column: InspectColumn::Title,
        asc,
    }
}

#[test]
fn visible_rows_follow_filter_sort_and_a_replaced_draft() {
    let ctx = egui::Context::default();
    let first = playlist(&["beta", "Alpha", "gamma"]);
    assert_eq!(&*visible_rows(&ctx, &first, "", by_title(true)), [1, 0, 2]);
    assert_eq!(&*visible_rows(&ctx, &first, "", by_title(false)), [2, 0, 1]);
    assert_eq!(&*visible_rows(&ctx, &first, "ALPHA", by_title(true)), [1]);

    // Same id, filter and sort, new content (a reload): the old rows must not be reused.
    let reloaded = playlist(&["alpha", "alpha two"]);
    assert_eq!(
        &*visible_rows(&ctx, &reloaded, "alpha", by_title(true)),
        [0, 1]
    );
}

#[test]
fn unchanged_input_reuses_the_computed_rows() {
    let ctx = egui::Context::default();
    let pl = playlist(&["b", "a"]);
    let one = visible_rows(&ctx, &pl, "", by_title(true));
    let two = visible_rows(&ctx, &pl, "", by_title(true));
    assert!(Arc::ptr_eq(&one, &two));
}
