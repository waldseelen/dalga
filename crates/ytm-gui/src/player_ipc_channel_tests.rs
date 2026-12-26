use std::io::{BufRead, BufReader};
use std::sync::mpsc;
use std::time::Duration;

use serde_json::json;
use tokio::io::{AsyncBufReadExt, AsyncWriteExt};
use tokio::net::windows::named_pipe::{NamedPipeServer, ServerOptions};

use super::connect_mpv_ipc;

/// Like an idle or paused mpv: answers each command and sends nothing on its own.
async fn quiet_mpv(endpoint: String, mut next: NamedPipeServer) {
    while next.connect().await.is_ok() {
        let client = next;
        next = ServerOptions::new().create(&endpoint).unwrap();
        tokio::spawn(async move {
            let (read, mut write) = tokio::io::split(client);
            let mut lines = tokio::io::BufReader::new(read).lines();
            while let Ok(Some(_)) = lines.next_line().await {
                let _ = write.write_all(b"{\"error\":\"success\"}\n").await;
            }
        });
    }
}

#[test]
fn commands_reach_a_silent_mpv_while_the_event_reader_waits() {
    let endpoint = format!(r"\\.\pipe\dalga-ipc-test-{}", std::process::id());
    let runtime = tokio::runtime::Builder::new_multi_thread()
        .worker_threads(1)
        .enable_all()
        .build()
        .unwrap();
    let first = runtime.block_on(async { ServerOptions::new().create(&endpoint).unwrap() });
    runtime.spawn(quiet_mpv(endpoint.clone(), first));

    let (events, mut commands) = connect_mpv_ipc(&endpoint, Duration::from_secs(2)).unwrap();
    std::thread::spawn(move || BufReader::new(events).lines().count());
    std::thread::sleep(Duration::from_millis(100)); // the reader is now blocked in `read`

    let (done, sent) = mpsc::channel();
    std::thread::spawn(move || {
        for _ in 0..3 {
            commands.send(&json!({ "command": ["stop"] })).unwrap();
        }
        done.send(()).unwrap();
    });
    assert!(
        sent.recv_timeout(Duration::from_secs(2)).is_ok(),
        "a command waited behind the event reader"
    );
}
