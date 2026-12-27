use std::sync::{
    Arc, Mutex,
    atomic::{AtomicUsize, Ordering},
};
use std::time::{Duration, Instant};

use serde_json::json;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpListener;

use super::*;

#[derive(Default, Clone)]
struct CapturingSubscriber(Arc<Mutex<Vec<String>>>);

impl tracing::Subscriber for CapturingSubscriber {
    fn enabled(&self, _metadata: &tracing::Metadata<'_>) -> bool {
        true
    }
    fn new_span(&self, _span: &tracing::span::Attributes<'_>) -> tracing::span::Id {
        tracing::span::Id::from_u64(1)
    }
    fn record(&self, _span: &tracing::span::Id, _values: &tracing::span::Record<'_>) {}
    fn record_follows_from(&self, _span: &tracing::span::Id, _follows: &tracing::span::Id) {}
    fn event(&self, event: &tracing::Event<'_>) {
        struct MsgVisitor(String);
        impl tracing::field::Visit for MsgVisitor {
            fn record_debug(&mut self, field: &tracing::field::Field, value: &dyn std::fmt::Debug) {
                self.0.push_str(&format!(" {}={value:?}", field.name()));
            }
        }
        let mut visitor = MsgVisitor(String::new());
        event.record(&mut visitor);
        self.0.lock().expect("log lock").push(visitor.0);
    }
    fn enter(&self, _span: &tracing::span::Id) {}
    fn exit(&self, _span: &tracing::span::Id) {}
}

#[tokio::test]
async fn interactive_search_ends_within_deadline_and_never_leaks_api_key() {
    let listener = TcpListener::bind("127.0.0.1:0").await.expect("bind");
    let addr = listener.local_addr().expect("addr");
    tokio::spawn(async move {
        loop {
            let Ok((mut stream, _)) = listener.accept().await else {
                break;
            };
            tokio::spawn(async move {
                let mut buf = [0u8; 2048];
                let _ = stream.read(&mut buf).await;
                tokio::time::sleep(Duration::from_secs(5)).await;
            });
        }
    });

    let timeouts = RequestTimeouts {
        connect: Duration::from_millis(200),
        read: Duration::from_secs(2),
        interactive_attempt: Duration::from_millis(150),
        interactive_total: Duration::from_millis(900),
        discovery: Duration::from_millis(150),
        min_retry_headroom: Duration::from_millis(50),
    };
    let transport = ReqwestTransport::with_test_urls(format!("http://{addr}/"), None, 3)
        .expect("transport")
        .with_test_timeouts(timeouts)
        .expect("timeouts");
    *transport.api_key.write().await = Some("SUPER_SECRET_KEY_999".to_string());

    let sub = CapturingSubscriber::default();
    let logs = Arc::clone(&sub.0);
    let _guard = tracing::subscriber::set_default(sub);

    let start = Instant::now();
    let err = transport
        .post_json_with_policy(
            "search",
            &json!({"query": "test"}),
            &[],
            RetryPolicy::IdempotentRead,
        )
        .await
        .unwrap_err();
    let elapsed = start.elapsed();

    assert!(elapsed < Duration::from_millis(1500), "took {elapsed:?}");
    let msg = err.to_string();
    assert!(msg.contains("timed out"), "unexpected error: {msg}");
    assert!(
        !msg.contains("SUPER_SECRET_KEY_999"),
        "key leaked in err: {msg}"
    );
    assert!(!msg.contains("?alt=json"), "query leaked in err: {msg}");
    let joined = logs.lock().expect("log lock").join("\n");
    assert!(
        !joined.contains("SUPER_SECRET_KEY_999"),
        "key leaked in logs: {joined}"
    );
    assert!(
        !joined.contains("?alt=json"),
        "query leaked in logs: {joined}"
    );
}

#[tokio::test]
async fn stalled_pooled_connection_is_not_reused_on_retry() {
    let listener = TcpListener::bind("127.0.0.1:0").await.expect("bind");
    let addr = listener.local_addr().expect("addr");
    let conns = Arc::new(AtomicUsize::new(0));
    let conns_bg = Arc::clone(&conns);

    tokio::spawn(async move {
        // Conn 1: answers first request with keep-alive, then stalls on the reused socket.
        if let Ok((mut s1, _)) = listener.accept().await {
            conns_bg.fetch_add(1, Ordering::SeqCst);
            let mut buf = [0u8; 4096];
            let _ = s1.read(&mut buf).await;
            let body = "{}";
            let resp = format!(
                "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: keep-alive\r\n\r\n{body}",
                body.len()
            );
            let _ = s1.write_all(resp.as_bytes()).await;
            tokio::spawn(async move {
                let mut b2 = [0u8; 4096];
                let _ = s1.read(&mut b2).await;
                tokio::time::sleep(Duration::from_secs(5)).await;
            });
        }
        // Conn 2: fresh connection opened after the stalled pooled socket is evicted.
        if let Ok((mut s2, _)) = listener.accept().await {
            conns_bg.fetch_add(1, Ordering::SeqCst);
            let mut buf = [0u8; 4096];
            let _ = s2.read(&mut buf).await;
            let body = "{\"ok\":true}";
            let resp = format!(
                "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                body.len()
            );
            let _ = s2.write_all(resp.as_bytes()).await;
            let _ = s2.shutdown().await;
        }
    });

    let timeouts = RequestTimeouts {
        connect: Duration::from_millis(200),
        read: Duration::from_secs(2),
        interactive_attempt: Duration::from_millis(120),
        interactive_total: Duration::from_millis(1800),
        discovery: Duration::from_millis(150),
        min_retry_headroom: Duration::from_millis(50),
    };
    let transport = ReqwestTransport::with_test_urls(format!("http://{addr}/"), None, 1)
        .expect("transport")
        .with_test_timeouts(timeouts)
        .expect("timeouts");

    // Prime keep-alive pool on conn 1.
    let _ = transport
        .post_json_with_policy("search", &json!({}), &[], RetryPolicy::IdempotentRead)
        .await
        .expect("first ok");
    // Second call stalls on conn 1, drops the pool, retries on conn 2 and succeeds.
    let res = transport
        .post_json_with_policy("search", &json!({}), &[], RetryPolicy::IdempotentRead)
        .await
        .expect("retry on fresh connection must succeed");
    assert_eq!(res, json!({"ok": true}));
    assert_eq!(
        conns.load(Ordering::SeqCst),
        2,
        "must open a fresh TCP connection"
    );
}

#[tokio::test]
async fn background_playlist_read_keeps_full_read_timeout() {
    let listener = TcpListener::bind("127.0.0.1:0").await.expect("bind");
    let addr = listener.local_addr().expect("addr");
    tokio::spawn(async move {
        if let Ok((mut s, _)) = listener.accept().await {
            let mut buf = [0u8; 4096];
            let _ = s.read(&mut buf).await;
            // Slower than interactive_attempt (80ms) and interactive_total (120ms),
            // but well within read timeout (1000ms).
            tokio::time::sleep(Duration::from_millis(250)).await;
            let body = "{\"playlist\":true}";
            let resp = format!(
                "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                body.len()
            );
            let _ = s.write_all(resp.as_bytes()).await;
            let _ = s.shutdown().await;
        }
    });

    let timeouts = RequestTimeouts {
        connect: Duration::from_millis(200),
        read: Duration::from_millis(1000),
        interactive_attempt: Duration::from_millis(80),
        interactive_total: Duration::from_millis(120),
        discovery: Duration::from_millis(150),
        min_retry_headroom: Duration::from_millis(20),
    };
    let transport = ReqwestTransport::with_test_urls(format!("http://{addr}/"), None, 0)
        .expect("transport")
        .with_test_timeouts(timeouts)
        .expect("timeouts");

    let res = transport
        .post_json_with_policy("browse", &json!({}), &[], RetryPolicy::IdempotentRead)
        .await
        .expect("large playlist read must not use interactive timeout");
    assert_eq!(res, json!({"playlist": true}));
}

#[tokio::test]
async fn mutation_safe_never_retries_on_timeout() {
    let listener = TcpListener::bind("127.0.0.1:0").await.expect("bind");
    let addr = listener.local_addr().expect("addr");
    let hits = Arc::new(AtomicUsize::new(0));
    let hits_bg = Arc::clone(&hits);
    tokio::spawn(async move {
        loop {
            let Ok((mut s, _)) = listener.accept().await else {
                break;
            };
            hits_bg.fetch_add(1, Ordering::SeqCst);
            tokio::spawn(async move {
                let mut buf = [0u8; 2048];
                let _ = s.read(&mut buf).await;
                tokio::time::sleep(Duration::from_secs(5)).await;
            });
        }
    });

    let timeouts = RequestTimeouts {
        connect: Duration::from_millis(200),
        read: Duration::from_millis(120),
        interactive_attempt: Duration::from_millis(80),
        interactive_total: Duration::from_millis(120),
        discovery: Duration::from_millis(150),
        min_retry_headroom: Duration::from_millis(20),
    };
    let transport = ReqwestTransport::with_test_urls(format!("http://{addr}/"), None, 3)
        .expect("transport")
        .with_test_timeouts(timeouts)
        .expect("timeouts");

    let err = transport
        .post_json_with_policy(
            "playlist/delete",
            &json!({"playlistId": "PL1"}),
            &[],
            RetryPolicy::MutationSafe,
        )
        .await
        .unwrap_err();
    assert!(err.to_string().contains("timed out"));
    assert_eq!(
        hits.load(Ordering::SeqCst),
        1,
        "mutations must never retry on timeout"
    );
}

#[tokio::test]
async fn get_text_strips_query_string_from_error_message() {
    let listener = TcpListener::bind("127.0.0.1:0").await.expect("bind");
    let addr = listener.local_addr().expect("addr");
    tokio::spawn(async move {
        if let Ok((mut s, _)) = listener.accept().await {
            let mut buf = [0u8; 2048];
            let _ = s.read(&mut buf).await;
            let _ = s
                .write_all(
                    b"HTTP/1.1 403 Forbidden\r\nContent-Length: 0\r\nConnection: close\r\n\r\n",
                )
                .await;
        }
    });
    let transport =
        ReqwestTransport::with_test_urls(format!("http://{addr}/"), None, 0).expect("transport");
    let err = transport
        .get_text(&format!("http://{addr}/item?key=TOPSECRET123"), &[])
        .await
        .unwrap_err()
        .to_string();
    assert!(err.contains("HTTP 403"), "unexpected err: {err}");
    assert!(!err.contains("TOPSECRET123"), "secret leaked in err: {err}");
}
