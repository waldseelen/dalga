use super::*;

const EN: ResolvedLang = ResolvedLang::En;

fn drain(rx: &std::sync::mpsc::Receiver<WorkerEvent>) -> Vec<WorkerEvent> {
    rx.try_iter().collect()
}

#[tokio::test]
async fn oversized_radio_import_is_rejected_without_reading_it() {
    let dir = tempfile::tempdir().expect("tmp");
    let path = dir.path().join("big.m3u8");
    std::fs::write(&path, vec![b'#'; (MAX_RADIO_IMPORT_BYTES + 1) as usize]).expect("write");
    let store = Arc::new(ytm_store::SqliteStore::open_in_memory(None).expect("store"));
    let (tx, rx) = std::sync::mpsc::channel();
    import_radio_file_inner(store, path, EN, tx, egui::Context::default()).await;
    let events = drain(&rx);
    assert!(events.iter().any(|e| matches!(
        e,
        WorkerEvent::StatusToast { ok: false, message } if message.contains("5 MiB")
    )));
}

#[tokio::test]
async fn radio_import_dedupes_against_existing_favorites_in_one_pass() {
    let dir = tempfile::tempdir().expect("tmp");
    let path = dir.path().join("two.m3u8");
    std::fs::write(
        &path,
        "#EXTM3U\n#EXTINF:-1,One\nhttp://a.example/1\n#EXTINF:-1,Two\nhttp://b.example/2\n",
    )
    .expect("write");
    let store = Arc::new(ytm_store::SqliteStore::open_in_memory(None).expect("store"));
    for _ in 0..2 {
        let (tx, rx) = std::sync::mpsc::channel();
        import_radio_file_inner(
            Arc::clone(&store),
            path.clone(),
            EN,
            tx,
            egui::Context::default(),
        )
        .await;
        drain(&rx);
    }
    assert_eq!(store.load_radio_favorites().expect("favs").len(), 2);
}

#[tokio::test]
async fn radio_import_over_the_limit_reports_imported_count_and_the_limit() {
    let dir = tempfile::tempdir().expect("tmp");
    let path = dir.path().join("many.m3u8");
    let mut body = String::from("#EXTM3U\n");
    for i in 0..(MAX_RADIO_IMPORT_STATIONS + 100) {
        body.push_str(&format!("http://s{i}.example/live\n"));
    }
    std::fs::write(&path, body).expect("write");
    let store = Arc::new(ytm_store::SqliteStore::open_in_memory(None).expect("store"));
    let (tx, rx) = std::sync::mpsc::channel();
    import_radio_file_inner(Arc::clone(&store), path, EN, tx, egui::Context::default()).await;
    let toast = drain(&rx)
        .into_iter()
        .find_map(|e| match e {
            WorkerEvent::StatusToast { message, .. } => Some(message),
            _ => None,
        })
        .expect("toast");
    assert!(toast.starts_with("Imported 500 radio stations"), "{toast}");
    assert!(
        toast.contains("4500 not imported: favorites are limited to 500"),
        "{toast}"
    );
    assert!(toast.contains("5000-station limit"), "{toast}");
    assert_eq!(
        store.load_radio_favorites().expect("favs").len(),
        MAX_RADIO_FAVORITES
    );
}

#[test]
fn summary_counts_only_new_stations_and_all_warnings() {
    let mut report = ytm_store::import_radio_m3u8(
        "http://a.example/1\nhttp://b.example/2\nhttp://c.example/3\nhttp://c.example/3\nhttp://c.example/3\n",
    );
    assert_eq!((report.stations.len(), report.duplicates_merged), (3, 2));
    report.warnings_dropped = 7;
    let msg = import_summary(EN, 1, 0, &report);
    assert_eq!(
        msg,
        "Imported 1 radio stations (2 already in favorites, 2 duplicates merged, 7 warnings)."
    );
}
