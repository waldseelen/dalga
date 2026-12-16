use super::*;

#[path = "ext_bridge_hello_tests.rs"]
mod hello;

const KEY: &str = "00112233445566778899aabbccddeeff";

fn head(method: &str, path: &str, origin: &str, len: &str) -> String {
    format!(
        "{method} {path} HTTP/1.1\r\nHost: 127.0.0.1\r\nOrigin: {origin}\r\nContent-Length: {len}"
    )
}

#[test]
fn only_a_keyed_extension_post_with_a_bounded_body_is_accepted() {
    let ext = "chrome-extension://abcdefghijklmnop";
    let good = format!("/import/{KEY}");
    assert_eq!(
        check_head(&head("POST", &good, ext, "120"), KEY),
        Ok((Route::Import, 120))
    );
    assert_eq!(
        check_head(&head("POST", &good, "moz-extension://x", "1"), KEY),
        Ok((Route::Import, 1))
    );
    assert_eq!(check_head(&head("GET", &good, ext, "120"), KEY), Err(405));
    assert_eq!(check_head(&head("OPTIONS", &good, ext, "0"), KEY), Err(405));
    assert_eq!(check_head(&head("POST", "/other", ext, "1"), KEY), Err(404));
    let wrong = "/import/00112233445566778899aabbccddeef0";
    assert_eq!(check_head(&head("POST", wrong, ext, "1"), KEY), Err(403));
    assert_eq!(
        check_head(&head("POST", "/import/", ext, "1"), KEY),
        Err(403)
    );
    // A web page (any http/https origin) or a tool without Origin is refused even with the key.
    for origin in ["https://music.youtube.com", "https://evil.example", "null"] {
        assert_eq!(check_head(&head("POST", &good, origin, "1"), KEY), Err(403));
    }
    let cancel = format!("/cancel/{KEY}");
    assert_eq!(
        check_head(&head("POST", &cancel, ext, "17"), KEY),
        Ok((Route::Cancel, 17))
    );
    for path in [&good, &cancel] {
        let no_origin = format!("POST {path} HTTP/1.1\r\nContent-Length: 5");
        assert_eq!(check_head(&no_origin, KEY), Err(403));
    }
    let too_big = (MAX_BODY_BYTES + 1).to_string();
    assert_eq!(
        check_head(&head("POST", &good, ext, &too_big), KEY),
        Err(413)
    );
    assert_eq!(check_head(&head("POST", &good, ext, "0"), KEY), Err(413));
    assert_eq!(check_head(&head("POST", &good, ext, "abc"), KEY), Err(411));
}

#[test]
fn keys_are_unique_hex_and_the_url_keeps_them_in_the_fragment() {
    let (a, b) = (new_key(), new_key());
    assert_eq!(a.len(), 32);
    assert!(a.bytes().all(|c| c.is_ascii_hexdigit()));
    assert_ne!(a, b);
    let url = connect_url(49152, &a);
    assert!(url.starts_with("https://music.youtube.com/#dalga-connect=49152."));
    assert!(!url.split('#').next().unwrap_or_default().contains(&a));
}

async fn send(port: u16, request: String) -> String {
    let mut s = TcpStream::connect(("127.0.0.1", port))
        .await
        .expect("connect");
    s.write_all(request.as_bytes()).await.expect("write");
    let mut out = String::new();
    let _ = s.read_to_string(&mut out).await;
    out.lines().next().unwrap_or_default().to_string()
}

#[tokio::test]
async fn listener_rejects_wrong_requests_then_hands_over_the_first_valid_body() {
    let listener = TcpListener::bind(("127.0.0.1", 0)).await.expect("bind");
    let addr = listener.local_addr().expect("addr");
    assert!(addr.ip().is_loopback());
    let server = tokio::spawn(receive(listener, KEY.to_string(), |_| {}));
    let body = "cookie: SAPISID=synthetic; __Secure-3PAPISID=synthetic\nuser-agent: test";
    let post = |path: &str, origin: &str| {
        format!(
            "POST {path} HTTP/1.1\r\nHost: 127.0.0.1\r\nOrigin: {origin}\r\nContent-Type: text/plain\r\nContent-Length: {}\r\n\r\n{body}",
            body.len()
        )
    };
    let good_path = format!("/import/{KEY}");
    let page = send(addr.port(), post(&good_path, "https://evil.example")).await;
    assert!(page.contains("403"), "{page}");
    let bad_key = send(
        addr.port(),
        post("/import/deadbeef", "chrome-extension://x"),
    )
    .await;
    assert!(bad_key.contains("403"), "{bad_key}");
    let ok = send(addr.port(), post(&good_path, "chrome-extension://x")).await;
    assert!(ok.contains("204"), "{ok}");
    assert_eq!(
        server.await.expect("join"),
        Received::Import(body.to_string())
    );
    // One shot: the listener is gone after the first valid import.
    assert!(TcpStream::connect(addr).await.is_err());
}

fn request(path: &str, origin: &str, body: &str) -> String {
    format!(
        "POST {path} HTTP/1.1\r\nHost: 127.0.0.1\r\nOrigin: {origin}\r\nContent-Type: text/plain\r\nContent-Length: {}\r\n\r\n{body}",
        body.len()
    )
}

async fn serve() -> (u16, JoinHandle<Received>) {
    let listener = TcpListener::bind(("127.0.0.1", 0)).await.expect("bind");
    let port = listener.local_addr().expect("addr").port();
    (
        port,
        tokio::spawn(receive(listener, KEY.to_string(), |_| {})),
    )
}

#[tokio::test]
async fn cancel_needs_the_key_the_extension_origin_and_a_known_reason() {
    let ext = "chrome-extension://x";
    let good = format!("/cancel/{KEY}");
    let wrong = "/cancel/00112233445566778899aabbccddeef0";
    for (body, expected) in [
        ("reason: cancelled", Received::Cancelled),
        ("reason: timeout", Received::TimedOut),
    ] {
        let (port, server) = serve().await;
        let bad_key = send(port, request(wrong, ext, body)).await;
        assert!(bad_key.contains("403"), "{bad_key}");
        let page = send(port, request(&good, "https://music.youtube.com", body)).await;
        assert!(page.contains("403"), "{page}");
        let unknown = send(port, request(&good, ext, "reason: bored")).await;
        assert!(unknown.contains("400"), "{unknown}");
        let ok = send(port, request(&good, ext, body)).await;
        assert!(ok.contains("204"), "{ok}");
        assert_eq!(server.await.expect("join"), expected);
    }
}

#[tokio::test]
async fn many_rejected_requests_do_not_end_the_pending_connect() {
    let (port, server) = serve().await;
    let path = format!("/import/{KEY}");
    for _ in 0..40 {
        let refused = send(port, request(&path, "https://evil.example", "x")).await;
        assert!(refused.contains("403"), "{refused}");
    }
    let ok = send(port, request(&path, "chrome-extension://x", "cookie: a=b")).await;
    assert!(ok.contains("204"), "{ok}");
    assert_eq!(
        server.await.expect("join"),
        Received::Import("cookie: a=b".to_string())
    );
}

/// Run a connect with a fake browser, send `request`, and return the events in order.
async fn connect_events(route: &str, body: &str) -> Vec<WorkerEvent> {
    let listener = TcpListener::bind(("127.0.0.1", 0)).await.expect("bind");
    let port = listener.local_addr().expect("addr").port();
    let (tx, rx) = std::sync::mpsc::channel();
    let (opened_tx, opened_rx) = tokio::sync::oneshot::channel();
    let server = tokio::spawn(async move {
        let open = |url: &str| opened_tx.send(url.to_string()).is_ok();
        let ctx = egui::Context::default();
        run_connect(listener, KEY.to_string(), TIMING, open, &tx, &ctx).await;
    });
    assert_eq!(opened_rx.await.expect("opened"), connect_url(port, KEY));
    let path = format!("/{route}/{KEY}");
    let ok = send(port, request(&path, "chrome-extension://x", body)).await;
    assert!(ok.contains("204"), "{ok}");
    server.await.expect("join");
    rx.try_iter().collect()
}

fn stages(events: &[WorkerEvent]) -> Vec<ConnectStage> {
    events
        .iter()
        .filter_map(|e| match e {
            WorkerEvent::ConnectProgress(stage) => Some(*stage),
            _ => None,
        })
        .collect()
}

#[tokio::test]
async fn a_bridge_import_reports_its_stages_in_order() {
    let events = connect_events("import", "cookie: a=b").await;
    assert_eq!(
        stages(&events),
        [
            ConnectStage::Listening,
            ConnectStage::WaitingForBrowser,
            ConnectStage::Received
        ]
    );
    assert!(matches!(
        events.last(),
        Some(WorkerEvent::ExtensionAuthReceived(_))
    ));
}

#[tokio::test]
async fn a_cancelled_connect_ends_in_cancelled() {
    let events = connect_events("cancel", "reason: cancelled").await;
    assert_eq!(
        stages(&events),
        [
            ConnectStage::Listening,
            ConnectStage::WaitingForBrowser,
            ConnectStage::Cancelled
        ]
    );
    assert!(matches!(
        events.last(),
        Some(WorkerEvent::AuthNotice { ok: false, .. })
    ));
}

#[tokio::test]
async fn an_unanswered_or_unopened_connect_reports_why() {
    let ctx = egui::Context::default();
    for (opens, last) in [
        (true, ConnectStage::TimedOut),
        (false, ConnectStage::Failed(ConnectFailure::Browser)),
    ] {
        let listener = TcpListener::bind(("127.0.0.1", 0)).await.expect("bind");
        let (tx, rx) = std::sync::mpsc::channel();
        let timing = Timing {
            window: Duration::from_millis(20),
            ..TIMING
        };
        run_connect(listener, KEY.to_string(), timing, |_| opens, &tx, &ctx).await;
        let events: Vec<WorkerEvent> = rx.try_iter().collect();
        assert_eq!(stages(&events).last(), Some(&last));
    }
}

/// An opener that reports what it was asked to open instead of launching a browser.
fn recording_opener(
    seen: tokio::sync::mpsc::UnboundedSender<(String, Option<String>)>,
) -> impl FnOnce(&str, Option<&str>) -> bool + Send + 'static {
    move |url, preferred| {
        seen.send((url.to_string(), preferred.map(str::to_string)))
            .is_ok()
    }
}

#[tokio::test]
async fn one_connect_at_a_time_with_the_preferred_browser_until_cancelled() {
    let pending = Pending::new();
    let (tx, rx) = std::sync::mpsc::channel();
    let (seen_tx, mut seen) = tokio::sync::mpsc::unbounded_channel();
    let ctx = egui::Context::default();
    let start = |browser: &str| {
        let open = recording_opener(seen_tx.clone());
        start_connect(&pending, Some(browser.to_string()), open, &tx, &ctx)
    };

    assert!(start("firefox"));
    let (url, preferred) = seen.recv().await.expect("opened");
    assert_eq!(preferred.as_deref(), Some("firefox"));
    assert!(!start("brave"), "a second listener must not be opened");

    pending.cancel(&tx);
    let events: Vec<WorkerEvent> = rx.try_iter().collect();
    assert_eq!(stages(&events).last(), Some(&ConnectStage::Cancelled));
    assert!(
        !events
            .iter()
            .any(|e| matches!(e, WorkerEvent::AuthNotice { .. })),
        "cancelling in the app is not an error"
    );
    let port: u16 = url
        .split_once("#dalga-connect=")
        .and_then(|(_, rest)| rest.split_once('.'))
        .and_then(|(port, _)| port.parse().ok())
        .expect("port in url");
    let closed = async {
        while TcpStream::connect(("127.0.0.1", port)).await.is_ok() {
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
    };
    tokio::time::timeout(Duration::from_secs(5), closed)
        .await
        .expect("cancel closes the listener");

    pending.cancel(&tx);
    assert!(rx.try_iter().next().is_none(), "nothing left to cancel");
    assert!(start("brave"), "a new connect is allowed after a cancel");
    assert_eq!(
        seen.recv().await.expect("opened").1.as_deref(),
        Some("brave")
    );
    pending.cancel(&tx);
}

#[tokio::test]
async fn a_finished_connect_does_not_block_the_next_one() {
    let pending = Pending::new();
    assert!(pending.start(async {}));
    while !pending.start(async {}) {
        tokio::task::yield_now().await;
    }
    let (tx, rx) = std::sync::mpsc::channel();
    tokio::time::sleep(Duration::from_millis(20)).await;
    pending.cancel(&tx);
    assert!(
        rx.try_iter().next().is_none(),
        "a finished connect cannot be cancelled"
    );
}
