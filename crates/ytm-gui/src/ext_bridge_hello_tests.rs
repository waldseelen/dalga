//! The non-terminal `/hello` route and the "extension did not answer" report.

use std::sync::mpsc::Receiver;

use super::*;

const EXT: &str = "chrome-extension://x";
const START: [ConnectStage; 2] = [ConnectStage::Listening, ConnectStage::WaitingForBrowser];

/// A running connect with a fake browser and the given no-answer delay.
async fn connect(no_answer: Duration) -> (u16, Receiver<WorkerEvent>, JoinHandle<()>) {
    let listener = TcpListener::bind(("127.0.0.1", 0)).await.expect("bind");
    let port = listener.local_addr().expect("addr").port();
    let (tx, rx) = std::sync::mpsc::channel();
    let (opened_tx, opened_rx) = tokio::sync::oneshot::channel();
    let server = tokio::spawn(async move {
        let open = |url: &str| opened_tx.send(url.to_string()).is_ok();
        let ctx = egui::Context::default();
        let timing = Timing {
            no_answer,
            ..TIMING
        };
        run_connect(listener, KEY.to_string(), timing, open, &tx, &ctx).await;
    });
    opened_rx.await.expect("opened");
    (port, rx, server)
}

async fn post(port: u16, route: &str, origin: &str, body: &str) -> String {
    send(port, request(&format!("/{route}/{KEY}"), origin, body)).await
}

/// Finish the connect with an import and return every stage not yet drained.
async fn import(
    port: u16,
    rx: &Receiver<WorkerEvent>,
    server: JoinHandle<()>,
) -> Vec<ConnectStage> {
    let ok = post(port, "import", EXT, "cookie: a=b").await;
    assert!(ok.contains("204"), "{ok}");
    server.await.expect("join");
    let events: Vec<WorkerEvent> = rx.try_iter().collect();
    stages(&events)
}

#[tokio::test]
async fn hellos_report_their_stages_and_leave_the_connect_pending() {
    let (port, rx, server) = connect(TIMING.no_answer).await;
    for body in ["stage: seen", "stage: waiting"] {
        let ok = post(port, "hello", EXT, body).await;
        assert!(ok.contains("204"), "{ok}");
    }
    let got = import(port, &rx, server).await;
    let mut want = START.to_vec();
    want.extend([
        ConnectStage::ExtensionSeen,
        ConnectStage::WaitingForSignIn,
        ConnectStage::Received,
    ]);
    assert_eq!(got, want);
}

#[tokio::test]
async fn extra_hellos_are_refused_without_ending_the_connect() {
    let (port, rx, server) = connect(TIMING.no_answer).await;
    for n in 0..6 {
        let status = post(port, "hello", EXT, "stage: seen").await;
        let want = if n < 4 { "204" } else { "429" };
        assert!(status.contains(want), "{n}: {status}");
    }
    let got = import(port, &rx, server).await;
    let seen = got.iter().filter(|s| **s == ConnectStage::ExtensionSeen);
    assert_eq!(seen.count(), 4);
    assert_eq!(got.last(), Some(&ConnectStage::Received));
}

#[tokio::test]
async fn a_hello_needs_the_extension_origin_the_key_and_a_known_stage() {
    let (port, rx, server) = connect(TIMING.no_answer).await;
    let page = post(port, "hello", "https://music.youtube.com", "stage: seen").await;
    assert!(page.contains("403"), "{page}");
    let wrong = "/hello/00112233445566778899aabbccddeef0";
    let bad_key = send(port, request(wrong, EXT, "stage: seen")).await;
    assert!(bad_key.contains("403"), "{bad_key}");
    let unknown = post(port, "hello", EXT, "stage: done").await;
    assert!(unknown.contains("400"), "{unknown}");
    let mut want = START.to_vec();
    want.push(ConnectStage::Received);
    assert_eq!(import(port, &rx, server).await, want);
}

#[tokio::test]
async fn silence_reports_no_answer_and_a_later_hello_moves_on() {
    assert_eq!(TIMING.no_answer, Duration::from_secs(8));
    let (port, rx, server) = connect(Duration::from_millis(20)).await;
    let mut got = Vec::new();
    while got.last() != Some(&ConnectStage::NoExtensionAnswer) {
        tokio::time::sleep(Duration::from_millis(5)).await;
        let events: Vec<WorkerEvent> = rx.try_iter().collect();
        got.extend(stages(&events));
        assert!(!server.is_finished(), "no answer is not terminal");
    }
    let ok = post(port, "hello", EXT, "stage: seen").await;
    assert!(ok.contains("204"), "{ok}");
    got.extend(import(port, &rx, server).await);
    let mut want = START.to_vec();
    want.extend([
        ConnectStage::NoExtensionAnswer,
        ConnectStage::ExtensionSeen,
        ConnectStage::Received,
    ]);
    assert_eq!(got, want);
}
