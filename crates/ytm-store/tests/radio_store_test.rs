use ytm_core::{RadioCountry, RadioStation};
use ytm_store::{
    CacheFreshness, MAX_RADIO_RECENT, RADIO_COUNTRY_TTL_SECS, RADIO_DIRECTORY_TTL_SECS,
    SqliteStore, export_radio_m3u8, export_radio_xspf, import_radio_m3u8, import_radio_xspf,
};

fn sample_station(id: &str, cc: &str, clicks: i64) -> RadioStation {
    RadioStation {
        stationuuid: id.to_string(),
        name: format!("Station {id}"),
        url: format!("https://stream.example/{id}.mp3"),
        url_resolved: format!("https://cdn.example/{id}.mp3"),
        homepage: format!("https://radio.example/{id}"),
        favicon: format!("https://cdn.example/{id}.png"),
        countrycode: cc.to_string(),
        country: "Turkey".to_string(),
        tags: "jazz, lounge".to_string(),
        codec: "MP3".to_string(),
        bitrate: 192,
        votes: 10,
        clickcount: clicks,
        hls: false,
    }
}

#[test]
fn radio_store_roundtrip_ttl_atomic_replace_and_caps() {
    let store = SqliteStore::open_in_memory(None).expect("open memory store");
    let t0 = 1_700_000_000_i64;

    assert_eq!(
        store
            .radio_cache_freshness("countries", t0, RADIO_DIRECTORY_TTL_SECS)
            .expect("freshness"),
        CacheFreshness::Missing
    );

    let countries = vec![
        RadioCountry {
            code: "tr".to_string(),
            name: "Turkey".to_string(),
            station_count: 420,
        },
        RadioCountry {
            code: "de".to_string(),
            name: "Germany".to_string(),
            station_count: 3000,
        },
    ];
    store
        .replace_radio_countries(&countries, t0)
        .expect("save countries");
    let loaded_c = store.load_radio_countries().expect("load countries");
    assert_eq!(loaded_c.len(), 2);
    assert_eq!(loaded_c[0].code, "DE");
    assert_eq!(loaded_c[1].code, "TR");
    assert_eq!(
        store
            .radio_cache_freshness("countries", t0 + 3600, RADIO_DIRECTORY_TTL_SECS)
            .expect("fresh"),
        CacheFreshness::Fresh
    );
    assert_eq!(
        store
            .radio_cache_freshness(
                "countries",
                t0 + RADIO_DIRECTORY_TTL_SECS + 1,
                RADIO_DIRECTORY_TTL_SECS
            )
            .expect("stale"),
        CacheFreshness::Stale
    );

    // Atomic per-country replace: TR stations replaced without touching DE stations.
    store
        .replace_radio_stations_for_country(
            "TR",
            &[sample_station("a", "TR", 50), sample_station("b", "TR", 90)],
            t0,
        )
        .expect("replace TR");
    store
        .replace_radio_stations_for_country("DE", &[sample_station("d1", "DE", 120)], t0)
        .expect("replace DE");

    let tr = store
        .load_radio_stations_for_country("tr")
        .expect("load TR");
    assert_eq!(tr.len(), 2);
    assert_eq!(tr[0].stationuuid, "b");

    // Replace TR with a single station: old TR rows gone, DE untouched.
    store
        .replace_radio_stations_for_country("TR", &[sample_station("c", "TR", 10)], t0 + 100)
        .expect("replace TR again");
    let tr2 = store
        .load_radio_stations_for_country("TR")
        .expect("load TR2");
    assert_eq!(tr2.len(), 1);
    assert_eq!(tr2[0].stationuuid, "c");
    assert_eq!(
        store
            .load_radio_stations_for_country("DE")
            .expect("DE")
            .len(),
        1
    );
    assert_eq!(
        store
            .radio_cache_freshness(
                "country:TR",
                t0 + 100 + RADIO_COUNTRY_TTL_SECS,
                RADIO_COUNTRY_TTL_SECS
            )
            .expect("TR stale"),
        CacheFreshness::Stale
    );

    // Favorites toggle + recent cap enforcement.
    let fav_st = sample_station("fav1", "TR", 10);
    assert!(store.toggle_radio_favorite(&fav_st, t0).expect("add fav"));
    assert_eq!(store.load_radio_favorites().expect("favs").len(), 1);
    assert!(
        !store
            .toggle_radio_favorite(&fav_st, t0 + 1)
            .expect("rm fav")
    );
    assert!(store.load_radio_favorites().expect("favs empty").is_empty());

    for i in 0..(MAX_RADIO_RECENT + 15) {
        let st = sample_station(&format!("r{i}"), "TR", i as i64);
        store
            .record_radio_recent(&st, t0 + i as i64)
            .expect("record recent");
    }
    let recent = store.load_radio_recent().expect("load recent");
    assert_eq!(recent.len(), MAX_RADIO_RECENT);
    assert_eq!(recent[0].stationuuid, format!("r{}", MAX_RADIO_RECENT + 14));

    // Daily click counter deduplication (R7).
    assert!(store.claim_daily_radio_click("c", t0).expect("first click"));
    assert!(
        !store
            .claim_daily_radio_click("c", t0 + 3600)
            .expect("second click same day")
    );
    assert!(
        store
            .claim_daily_radio_click("c", t0 + 86_401)
            .expect("next day click")
    );
}

#[test]
fn radio_m3u8_and_xspf_roundtrip_merges_duplicates_and_reports_malformed_lines() {
    let stations = vec![
        sample_station("s1", "TR", 100),
        sample_station("s2", "TR", 200),
    ];

    let m3u8 = export_radio_m3u8(&stations);
    let m3u8_with_dupes_and_bad = format!(
        "{m3u8}#EXTINF:-1,Dup S1\nhttps://cdn.example/s1.mp3\n#EXTINF:broken_no_comma\nhttp://127.0.0.1/ssrf.mp3\n"
    );
    let m3u_report = import_radio_m3u8(&m3u8_with_dupes_and_bad);
    assert_eq!(m3u_report.stations.len(), 2);
    assert_eq!(m3u_report.duplicates_merged, 1);
    assert_eq!(m3u_report.warnings.len(), 2);
    assert_eq!(m3u_report.stations[0].name, "Station s1");

    let xspf = export_radio_xspf(&stations);
    let xspf_report = import_radio_xspf(&xspf);
    assert_eq!(xspf_report.stations.len(), 2);
    assert!(xspf_report.warnings.is_empty());
    assert_eq!(xspf_report.stations[1].name, "Station s2");
    assert_eq!(
        xspf_report.stations[1].effective_stream_url(),
        "https://cdn.example/s2.mp3"
    );
}
