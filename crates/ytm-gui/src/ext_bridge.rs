//! Loopback bridge for the Dalga browser extension (`extension/` in the repository).
//!
//! "Connect with the extension" binds `127.0.0.1` on a random port, opens YouTube Music with the
//! port and a one-time key in the URL fragment, and waits for the extension to post the session
//! cookies back. The listener exists only while a connect is pending: it accepts one valid
//! request, times out, and never logs or echoes what it receives.

use std::sync::Mutex;
use std::sync::mpsc::Sender;
use std::time::Duration;

use eframe::egui;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};
use tokio::task::JoinHandle;

use crate::state::WorkerEvent;

/// Largest request body accepted (a full cookie header is a few KiB).
pub(crate) const MAX_BODY_BYTES: usize = 64 * 1024;
const MAX_HEAD_BYTES: usize = 8 * 1024;
/// How long a connect stays open for the browser to answer.
const CONNECT_WINDOW: Duration = Duration::from_secs(180);
const REQUEST_TIMEOUT: Duration = Duration::from_secs(5);
/// Wrong requests tolerated before the listener gives up.
const MAX_REJECTED: usize = 16;

/// The pending connect, so starting a new one cancels the old listener.
static PENDING: Mutex<Option<JoinHandle<()>>> = Mutex::new(None);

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

/// Validate a request head. `Ok(body_len)` only for `POST /import/<key>` sent by a browser
/// extension with a bounded body; otherwise the HTTP status to answer with.
pub(crate) fn check_head(head: &str, key: &str) -> Result<usize, u16> {
    let mut lines = head.split("\r\n");
    let mut request = lines.next().unwrap_or_default().split(' ');
    let (method, path) = (
        request.next().unwrap_or_default(),
        request.next().unwrap_or_default(),
    );
    if method != "POST" {
        return Err(405);
    }
    let sent_key = path.strip_prefix("/import/").ok_or(404_u16)?;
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
        Some(len) if len > 0 && len <= MAX_BODY_BYTES => Ok(len),
        Some(_) => Err(413),
        None => Err(411),
    }
}

async fn respond(stream: &mut TcpStream, status: u16) {
    let line = format!("HTTP/1.1 {status} Dalga\r\nContent-Length: 0\r\nConnection: close\r\n\r\n");
    let _ = stream.write_all(line.as_bytes()).await;
    let _ = stream.shutdown().await;
}

/// Read one request; `Ok(body)` when it is the extension's import, else the status to answer.
async fn read_request(stream: &mut TcpStream, key: &str) -> Result<String, u16> {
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
    let len = check_head(head, key)?;
    let mut body = buf.split_off(head_end + 4);
    body.truncate(len);
    while body.len() < len {
        let mut chunk = [0_u8; 4096];
        match stream.read(&mut chunk).await {
            Ok(n) if n > 0 => body.extend_from_slice(&chunk[..n.min(len - body.len())]),
            _ => return Err(400),
        }
    }
    String::from_utf8(body).map_err(|_| 400)
}

/// Serve until one valid import arrives; `None` after too many wrong requests.
pub(crate) async fn receive(listener: TcpListener, key: String) -> Option<String> {
    for _ in 0..=MAX_REJECTED {
        let Ok((mut stream, peer)) = listener.accept().await else {
            continue;
        };
        if !peer.ip().is_loopback() {
            continue;
        }
        let request = tokio::time::timeout(REQUEST_TIMEOUT, read_request(&mut stream, &key)).await;
        match request {
            Ok(Ok(body)) => {
                respond(&mut stream, 204).await;
                return Some(body);
            }
            Ok(Err(status)) => respond(&mut stream, status).await,
            Err(_) => respond(&mut stream, 408).await,
        }
    }
    None
}

fn toast(tx: &Sender<WorkerEvent>, ok: bool, message: &str) {
    let _ = tx.send(WorkerEvent::StatusToast {
        ok,
        message: message.to_string(),
    });
}

/// Start a connect: open the browser and wait for the extension. Replaces a pending connect.
pub(crate) fn spawn_connect(
    preferred_browser: Option<String>,
    tx: &Sender<WorkerEvent>,
    ctx: &egui::Context,
) {
    let (tx, ctx) = (tx.clone(), ctx.clone());
    let task = tokio::spawn(async move {
        let Ok(listener) = TcpListener::bind(("127.0.0.1", 0)).await else {
            toast(
                &tx,
                false,
                "Could not open the local port for the browser extension.",
            );
            return;
        };
        let Ok(port) = listener.local_addr().map(|a| a.port()) else {
            return;
        };
        let key = new_key();
        let url = connect_url(port, &key);
        if crate::browser_launch::open_url_in_browser(&url, preferred_browser.as_deref()).is_err() {
            toast(&tx, false, "Could not open the browser.");
            return;
        }
        toast(&tx, true, "Waiting for the Dalga browser extension...");
        ctx.request_repaint();
        match tokio::time::timeout(CONNECT_WINDOW, receive(listener, key)).await {
            Ok(Some(body)) => {
                let _ = tx.send(WorkerEvent::ExtensionAuthReceived(body));
            }
            Ok(None) | Err(_) => toast(
                &tx,
                false,
                "No answer from the browser extension. Check that it is loaded, then try again.",
            ),
        }
        ctx.request_repaint();
    });
    if let Ok(mut pending) = PENDING.lock()
        && let Some(old) = pending.replace(task)
    {
        old.abort();
    }
}

#[cfg(test)]
#[path = "ext_bridge_tests.rs"]
mod tests;
