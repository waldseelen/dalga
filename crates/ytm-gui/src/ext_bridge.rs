//! Loopback bridge for the Dalga browser extension (`extension/` in the repository).
//!
//! "Connect with the extension" binds `127.0.0.1` on a random port, opens YouTube Music with the
//! port and a one-time key in the URL fragment, and waits for the extension to post the session
//! cookies back (or a cancel). The listener exists only while a connect is pending: it accepts one
//! import or cancel (plus a few non-terminal hellos before it), times out, and never logs or echoes
//! what it receives.

use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::Sender;
use std::time::Duration;

use eframe::egui;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};
use tokio::task::JoinHandle;

use crate::account_state::{ConnectFailure, ConnectStage, send_notice, send_stage};
use crate::state::WorkerEvent;

/// Largest request body accepted (a full cookie header is a few KiB).
pub(crate) const MAX_BODY_BYTES: usize = 64 * 1024;
const MAX_HEAD_BYTES: usize = 8 * 1024;
/// How long a connect stays open for the browser to answer.
const CONNECT_WINDOW: Duration = Duration::from_secs(180);
const REQUEST_TIMEOUT: Duration = Duration::from_secs(5);
/// Hello requests accepted per connect; further ones are refused without ending it.
const MAX_HELLOS: u8 = 4;

/// The two clocks of a pending connect.
#[derive(Debug, Clone, Copy)]
struct Timing {
    /// How long the listener stays open.
    window: Duration,
    /// Silence after the browser opened that means the extension did not answer.
    no_answer: Duration,
}

const TIMING: Timing = Timing {
    window: CONNECT_WINDOW,
    no_answer: Duration::from_secs(8),
};
/// Pause after a failed `accept`, so a persistent socket error cannot spin the loop.
const ACCEPT_RETRY: Duration = Duration::from_millis(100);

/// Which endpoint a request head addressed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Route {
    Import,
    Cancel,
    Hello,
}

/// The one valid answer a pending connect can receive from the extension.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Received {
    /// Header text for `ImportAuth`.
    Import(String),
    /// The user refused or cancelled in the browser.
    Cancelled,
    /// The extension stopped waiting for a sign-in.
    TimedOut,
}

/// A valid request: the terminal answer, or a progress hello that leaves the connect pending.
enum Request {
    Answer(Received),
    Hello(ConnectStage),
}

/// The one connect that may be pending.
struct Pending(Mutex<Option<JoinHandle<()>>>);

impl Pending {
    const fn new() -> Self {
        Self(Mutex::new(None))
    }

    /// Spawn `connect` unless one is still running; `false` when it was not started.
    fn start(&self, connect: impl Future<Output = ()> + Send + 'static) -> bool {
        let Ok(mut slot) = self.0.lock() else {
            return false;
        };
        if slot.as_ref().is_some_and(|task| !task.is_finished()) {
            return false;
        }
        *slot = Some(tokio::spawn(connect));
        true
    }

    /// Stop a running connect and report `Cancelled`; a finished one is left alone.
    fn cancel(&self, tx: &Sender<WorkerEvent>) {
        let task = self.0.lock().ok().and_then(|mut slot| slot.take());
        if let Some(task) = task
            && !task.is_finished()
        {
            task.abort();
            send_stage(tx, ConnectStage::Cancelled);
        }
    }
}

static PENDING: Pending = Pending::new();

/// 128-bit one-time key from the OS random source, hex encoded.
fn new_key() -> String {
    use rand::RngCore;
    let mut bytes = [0_u8; 16];
    rand::rngs::OsRng.fill_bytes(&mut bytes);
    hex::encode(bytes)
}

/// Page the extension watches for; the fragment never reaches YouTube's servers.
pub(crate) fn connect_url(port: u16, key: &str) -> String {
    format!("https://music.youtube.com/#dalga-connect={port}.{key}")
}

fn same_key(a: &str, b: &str) -> bool {
    a.len() == b.len()
        && a.bytes()
            .zip(b.bytes())
            .fold(0_u8, |acc, (x, y)| acc | (x ^ y))
            == 0
}

/// Validate a request head. `Ok((route, body_len))` only for `POST /import/<key>`,
/// `POST /cancel/<key>` or `POST /hello/<key>` sent by a browser extension with a bounded body;
/// otherwise the HTTP status to answer with.
pub(crate) fn check_head(head: &str, key: &str) -> Result<(Route, usize), u16> {
    let mut lines = head.split("\r\n");
    let mut request = lines.next().unwrap_or_default().split(' ');
    let (method, path) = (
        request.next().unwrap_or_default(),
        request.next().unwrap_or_default(),
    );
    if method != "POST" {
        return Err(405);
    }
    let (route, sent_key) = if let Some(rest) = path.strip_prefix("/import/") {
        (Route::Import, rest)
    } else if let Some(rest) = path.strip_prefix("/cancel/") {
        (Route::Cancel, rest)
    } else if let Some(rest) = path.strip_prefix("/hello/") {
        (Route::Hello, rest)
    } else {
        return Err(404);
    };
    if !same_key(sent_key, key) {
        return Err(403);
    }
    let (mut from_extension, mut length) = (false, None);
    for line in lines {
        let Some((name, value)) = line.split_once(':') else {
            continue;
        };
        let value = value.trim();
        if name.eq_ignore_ascii_case("origin") {
            from_extension =
                value.starts_with("chrome-extension://") || value.starts_with("moz-extension://");
        } else if name.eq_ignore_ascii_case("content-length") {
            length = value.parse::<usize>().ok();
        }
    }
    if !from_extension {
        return Err(403);
    }
    match length {
        Some(len) if len > 0 && len <= MAX_BODY_BYTES => Ok((route, len)),
        Some(_) => Err(413),
        None => Err(411),
    }
}

async fn respond(stream: &mut TcpStream, status: u16) {
    let line = format!("HTTP/1.1 {status} Dalga\r\nContent-Length: 0\r\nConnection: close\r\n\r\n");
    let _ = stream.write_all(line.as_bytes()).await;
    let _ = stream.shutdown().await;
}

/// Read one request; `Ok` when the extension sent it, else the status to answer.
async fn read_request(stream: &mut TcpStream, key: &str) -> Result<Request, u16> {
    let mut buf = Vec::with_capacity(4096);
    let head_end = loop {
        if let Some(pos) = buf.windows(4).position(|w| w == b"\r\n\r\n") {
            break pos;
        }
        if buf.len() > MAX_HEAD_BYTES {
            return Err(431);
        }
        let mut chunk = [0_u8; 2048];
        match stream.read(&mut chunk).await {
            Ok(n) if n > 0 => buf.extend_from_slice(&chunk[..n]),
            _ => return Err(400),
        }
    };
    let head = std::str::from_utf8(&buf[..head_end]).map_err(|_| 400_u16)?;
    let (route, len) = check_head(head, key)?;
    let mut body = buf.split_off(head_end + 4);
    body.truncate(len);
    while body.len() < len {
        let mut chunk = [0_u8; 4096];
        match stream.read(&mut chunk).await {
            Ok(n) if n > 0 => body.extend_from_slice(&chunk[..n.min(len - body.len())]),
            _ => return Err(400),
        }
    }
    let body = String::from_utf8(body).map_err(|_| 400_u16)?;
    match (route, body.as_str()) {
        (Route::Import, _) => Ok(Request::Answer(Received::Import(body))),
        (Route::Cancel, "reason: cancelled") => Ok(Request::Answer(Received::Cancelled)),
        (Route::Cancel, "reason: timeout") => Ok(Request::Answer(Received::TimedOut)),
        (Route::Hello, "stage: seen") => Ok(Request::Hello(ConnectStage::ExtensionSeen)),
        (Route::Hello, "stage: waiting") => Ok(Request::Hello(ConnectStage::WaitingForSignIn)),
        (Route::Cancel | Route::Hello, _) => Err(400),
    }
}

/// Serve until one valid answer arrives, handing up to `MAX_HELLOS` hello stages to `on_hello` on
/// the way. Wrong requests are answered and ignored; the caller bounds the wait with
/// `CONNECT_WINDOW`.
pub(crate) async fn receive(
    listener: TcpListener,
    key: String,
    mut on_hello: impl FnMut(ConnectStage),
) -> Received {
    let mut hellos = 0_u8;
    loop {
        let Ok((mut stream, peer)) = listener.accept().await else {
            tokio::time::sleep(ACCEPT_RETRY).await;
            continue;
        };
        if !peer.ip().is_loopback() {
            continue;
        }
        let request = tokio::time::timeout(REQUEST_TIMEOUT, read_request(&mut stream, &key)).await;
        match request {
            Ok(Ok(Request::Answer(answer))) => {
                respond(&mut stream, 204).await;
                return answer;
            }
            Ok(Ok(Request::Hello(stage))) if hellos < MAX_HELLOS => {
                hellos += 1;
                on_hello(stage);
                respond(&mut stream, 204).await;
            }
            Ok(Ok(Request::Hello(_))) => respond(&mut stream, 429).await,
            Ok(Err(status)) => respond(&mut stream, status).await,
            Err(_) => respond(&mut stream, 408).await,
        }
    }
}

/// `receive`, reporting each hello and, after `no_answer` of silence, that the extension did not
/// answer. That report is not terminal: the wait goes on.
async fn await_answer(
    listener: TcpListener,
    key: String,
    no_answer: Duration,
    tx: &Sender<WorkerEvent>,
    ctx: &egui::Context,
) -> Received {
    let heard = AtomicBool::new(false);
    let report = |stage| {
        send_stage(tx, stage);
        ctx.request_repaint();
    };
    let answer = receive(listener, key, |stage| {
        heard.store(true, Ordering::Relaxed);
        report(stage);
    });
    tokio::pin!(answer);
    tokio::select! {
        received = &mut answer => return received,
        () = tokio::time::sleep(no_answer) => {}
    }
    if !heard.load(Ordering::Relaxed) {
        report(ConnectStage::NoExtensionAnswer);
    }
    answer.await
}

/// One connect on an already bound listener: `open` gets the connect URL, then the extension has
/// `timing.window` to answer. Reports each stage.
async fn run_connect(
    listener: TcpListener,
    key: String,
    timing: Timing,
    open: impl FnOnce(&str) -> bool,
    tx: &Sender<WorkerEvent>,
    ctx: &egui::Context,
) {
    let Ok(port) = listener.local_addr().map(|a| a.port()) else {
        fail(
            tx,
            ConnectFailure::LocalPort,
            "Could not open the local port for the browser extension.",
        );
        return;
    };
    send_stage(tx, ConnectStage::Listening);
    if !open(&connect_url(port, &key)) {
        fail(tx, ConnectFailure::Browser, "Could not open the browser.");
        return;
    }
    send_stage(tx, ConnectStage::WaitingForBrowser);
    ctx.request_repaint();
    let answer = await_answer(listener, key, timing.no_answer, tx, ctx);
    match tokio::time::timeout(timing.window, answer).await {
        Ok(Received::Import(body)) => {
            send_stage(tx, ConnectStage::Received);
            crate::window_attention::sign_in_delivered(ctx);
            let _ = tx.send(WorkerEvent::ExtensionAuthReceived(body));
        }
        Ok(Received::Cancelled) => {
            send_stage(tx, ConnectStage::Cancelled);
            send_notice(tx, false, "Connect was cancelled in the browser.");
        }
        Ok(Received::TimedOut) => {
            send_stage(tx, ConnectStage::TimedOut);
            send_notice(
                tx,
                false,
                "The browser extension gave up waiting for sign-in. Press Connect again.",
            );
        }
        Err(_) => {
            send_stage(tx, ConnectStage::TimedOut);
            send_notice(
                tx,
                false,
                "No answer from the browser extension. Check that it is loaded, then try again.",
            );
        }
    }
}

fn fail(tx: &Sender<WorkerEvent>, reason: ConnectFailure, message: &str) {
    send_stage(tx, ConnectStage::Failed(reason));
    send_notice(tx, false, message);
}

/// Launch `url` with the preferred browser; `false` when it could not.
fn open_in_browser(url: &str, preferred: Option<&str>) -> bool {
    crate::browser_launch::open_url_in_browser(url, preferred).is_ok()
}

/// Start a connect: open the browser and wait for the extension. Ignored while one is pending.
pub(crate) fn spawn_connect(
    preferred_browser: Option<String>,
    tx: &Sender<WorkerEvent>,
    ctx: &egui::Context,
) {
    start_connect(&PENDING, preferred_browser, open_in_browser, tx, ctx);
}

/// End the pending connect, if any, closing its listener.
pub(crate) fn cancel_connect(tx: &Sender<WorkerEvent>) {
    PENDING.cancel(tx);
}

fn start_connect(
    pending: &Pending,
    preferred_browser: Option<String>,
    opener: impl FnOnce(&str, Option<&str>) -> bool + Send + 'static,
    tx: &Sender<WorkerEvent>,
    ctx: &egui::Context,
) -> bool {
    let (tx, ctx) = (tx.clone(), ctx.clone());
    pending.start(async move {
        let Ok(listener) = TcpListener::bind(("127.0.0.1", 0)).await else {
            fail(
                &tx,
                ConnectFailure::LocalPort,
                "Could not open the local port for the browser extension.",
            );
            ctx.request_repaint();
            return;
        };
        let open = |url: &str| opener(url, preferred_browser.as_deref());
        run_connect(listener, new_key(), TIMING, open, &tx, &ctx).await;
        ctx.request_repaint();
    })
}

#[cfg(test)]
#[path = "ext_bridge_tests.rs"]
mod tests;
