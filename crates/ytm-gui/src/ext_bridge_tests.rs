use super::*;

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
    assert_eq!(check_head(&head("POST", &good, ext, "120"), KEY), Ok(120));
    assert_eq!(
        check_head(&head("POST", &good, "moz-extension://x", "1"), KEY),
        Ok(1)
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
    let no_origin = format!("POST {good} HTTP/1.1\r\nContent-Length: 5");
    assert_eq!(check_head(&no_origin, KEY), Err(403));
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
    let server = tokio::spawn(receive(listener, KEY.to_string()));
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
    assert_eq!(server.await.expect("join").as_deref(), Some(body));
    // One shot: the listener is gone after the first valid import.
    assert!(TcpStream::connect(addr).await.is_err());
}
