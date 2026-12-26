use std::io::{BufRead, BufReader, ErrorKind};
use std::sync::mpsc;
use std::time::Duration;

use serde_json::json;
use tokio::io::{AsyncBufReadExt, AsyncWriteExt};
use tokio::net::windows::named_pipe::{NamedPipeServer, ServerOptions};

use super::{CommandPipe, connect_mpv_ipc};
use crate::player_ipc::{IpcStream, connect_with_backoff};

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

/// An mpv that accepts the connection and never answers. Keep the runtime alive while using it.
pub(crate) fn hung_mpv(name: &str) -> (tokio::runtime::Runtime, IpcStream) {
    let endpoint = format!(r"\\.\pipe\dalga-ipc-{name}-{}", std::process::id());
    let runtime = tokio::runtime::Builder::new_multi_thread()
        .worker_threads(1)
        .enable_all()
        .build()
        .unwrap();
    let server = runtime.block_on(async { ServerOptions::new().create(&endpoint).unwrap() });
    runtime.spawn(async move {
        server.connect().await.unwrap();
        std::future::pending::<()>().await;
        drop(server);
    });
    let stream = connect_with_backoff(&endpoint, Duration::from_secs(2)).unwrap();
    (runtime, stream)
}

#[test]
fn a_hung_mpv_cannot_hold_the_caller_forever() {
    let (_server, stream) = hung_mpv("hung");
    let (done, answered) = mpsc::channel();
    std::thread::spawn(move || {
        let mut commands = CommandPipe::new(stream, Duration::from_millis(200)).unwrap();
        let stop = json!({ "command": ["stop"] });
        let kind = |sent: std::io::Result<()>| sent.map_err(|e| e.kind());
        let first = kind(commands.send(&stop));
        let again = std::time::Instant::now();
        let second = kind(commands.send(&stop));
        commands.quit(); // must not write behind the pending read
        done.send((first, second, again.elapsed())).unwrap();
    });
    let (first, second, after) = answered
        .recv_timeout(Duration::from_secs(3))
        .expect("the send never returned");
    assert_eq!(first, Err(ErrorKind::TimedOut));
    assert_eq!(second, Err(ErrorKind::TimedOut));
    assert!(after < Duration::from_millis(50), "{after:?}");
}
