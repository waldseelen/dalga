use std::collections::VecDeque;
use std::sync::Mutex;

use async_trait::async_trait;
use ytm_core::{RadioBrowserClient, RadioClientError, RadioTransport, validate_public_http_url};

struct FakeRadioTransport {
    responses: Mutex<VecDeque<Result<String, RadioClientError>>>,
}

impl FakeRadioTransport {
    fn new(responses: Vec<Result<String, RadioClientError>>) -> Self {
        Self {
            responses: Mutex::new(responses.into()),
        }
    }
}

#[async_trait]
impl RadioTransport for FakeRadioTransport {
    async fn get_text(&self, _url: &str) -> Result<String, RadioClientError> {
        self.responses
            .lock()
            .expect("resp lock")
            .pop_front()
            .unwrap_or_else(|| Err(RadioClientError::Network("no queued response".to_string())))
    }
}

#[tokio::test]
async fn parses_countries_stations_and_tags_from_radio_browser_fixtures() {
    let countries_json = r#"[
        {"iso_3166_1":"tr","name":"Turkey","stationcount":412},
        {"iso_3166_1":"DE","name":"Germany","stationcount":3200},
        {"iso_3166_1":"EMPTY","name":"Invalid","stationcount":5},
        {"iso_3166_1":"AQ","name":"Zero","stationcount":0}
    ]"#;
    let stations_json = r#"[
        {
            "stationuuid":"st-1",
            "name":"TRT Radyo 3",
            "url":"http://orig.example/r3",
            "url_resolved":"https://cdn.example/r3.m3u8",
            "homepage":"https://radyo.trt.net.tr",
            "favicon":"https://cdn.example/trt.png",
            "countrycode":"TR",
            "country":"Turkey",
            "tags":"classical, jazz, public radio",
            "codec":"AAC",
            "bitrate":128,
            "votes":99,
            "clickcount":4500,
            "hls":1
        },
        {
            "stationuuid":"st-2",
            "name":"Fallback URL FM",
            "url":"https://stream.example/mp3",
            "url_resolved":"",
            "countrycode":"TR",
            "tags":"pop",
            "codec":"MP3",
            "bitrate":192,
            "hls":0
        }
    ]"#;
    let tags_json = r#"[{"name":"jazz","stationcount":900},{"name":"rock","stationcount":1500}]"#;

    let transport = FakeRadioTransport::new(vec![
        Ok(countries_json.to_string()),
        Ok(stations_json.to_string()),
        Ok(tags_json.to_string()),
        Ok(r#"{"ok":"true"}"#.to_string()),
    ]);
    let client = RadioBrowserClient::with_mirrors(
        transport,
        vec![
            "https://m1.example".to_string(),
            "https://m2.example".to_string(),
        ],
    )
    .with_backoff_ms(0);

    let countries = client.get_countries().await.expect("countries");
    assert_eq!(countries.len(), 2);
    assert_eq!(countries[0].code, "TR");
    assert_eq!(countries[0].station_count, 412);

    let stations = client
        .get_stations_by_country("tr", 500)
        .await
        .expect("stations");
    assert_eq!(stations.len(), 2);
    assert_eq!(
        stations[0].effective_stream_url(),
        "https://cdn.example/r3.m3u8"
    );
    assert!(stations[0].hls);
    assert_eq!(
        stations[0].tag_list(),
        vec!["classical", "jazz", "public radio"]
    );
    assert_eq!(
        stations[1].effective_stream_url(),
        "https://stream.example/mp3"
    );
    assert!(!stations[1].hls);

    let tags = client.get_top_tags(100).await.expect("tags");
    assert_eq!(tags.len(), 2);
    assert_eq!(tags[0].name, "jazz");

    client.register_click("st-1").await.expect("click");
}

#[tokio::test]
async fn fails_over_to_second_mirror_on_timeout_and_429_and_5xx() {
    let transport = FakeRadioTransport::new(vec![
        Err(RadioClientError::Timeout("timed out".to_string())),
        Ok(r#"[{"name":"ambient","stationcount":42}]"#.to_string()),
        Err(RadioClientError::HttpStatus {
            status: 429,
            message: "Too Many Requests".to_string(),
        }),
        Ok(r#"[]"#.to_string()),
        Err(RadioClientError::HttpStatus {
            status: 503,
            message: "Service Unavailable".to_string(),
        }),
        Err(RadioClientError::HttpStatus {
            status: 502,
            message: "Bad Gateway".to_string(),
        }),
    ]);
    let client = RadioBrowserClient::with_mirrors(
        transport,
        vec![
            "https://m1.example".to_string(),
            "https://m2.example".to_string(),
        ],
    )
    .with_backoff_ms(0);

    let tags = client.get_top_tags(10).await.expect("failover succeeded");
    assert_eq!(tags.len(), 1);

    let found = client
        .search_stations("jazz radio", 50)
        .await
        .expect("429 failover succeeded");
    assert!(found.is_empty());

    let err = client
        .get_countries()
        .await
        .expect_err("both mirrors failed");
    assert!(matches!(
        err,
        RadioClientError::HttpStatus { status: 502, .. }
    ));
}

#[test]
fn ssrf_guard_blocks_private_loopback_metadata_and_non_http_schemes() {
    assert!(validate_public_http_url("https://stream.example.com/live.mp3").is_ok());
    assert!(validate_public_http_url("http://radio.example.org:8000/stream").is_ok());

    for bad in [
        "",
        "file:///etc/passwd",
        "ftp://example.com/file",
        "http://localhost:8080/a",
        "https://sub.localhost/a",
        "http://printer.local/a",
        "http://127.0.0.1/stream",
        "http://10.0.0.5/stream",
        "http://172.16.1.2/stream",
        "http://192.168.1.10/stream",
        "http://169.254.169.254/latest/meta-data/",
        "http://[::1]/stream",
        "http://[::ffff:127.0.0.1]/stream",
        "http://[fe80::1]/stream",
    ] {
        assert!(
            validate_public_http_url(bad).is_err(),
            "expected SSRF guard to reject {bad}"
        );
    }
}
