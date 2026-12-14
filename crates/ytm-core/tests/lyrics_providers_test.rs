//! LRCLIB exact/fuzzy/instrumental/timeout behaviour, race timing, translation gating, scripts.

use std::sync::Arc;
use std::time::Duration;

use ytm_core::LyricsPayload;
use ytm_core::LyricsProvider as P;
use ytm_core::lyrics::http::{HttpReply, LyricsHttpError, MockLyricsTransport};
use ytm_core::lyrics::local::{is_safe_video_id, parse_local_lyrics};
use ytm_core::lyrics::lrclib::{TrackQuery, fetch_lrclib};
use ytm_core::lyrics::race::{ProviderFuture, RaceEvent, run_race};
use ytm_core::lyrics::script::{Script, dominant_non_latin, is_rtl_line};
use ytm_core::lyrics::translate::{
    TranslateError, TranslationMode, TranslationProvider, plan_chunks, translate_lines,
};
use ytm_core::{LyricsSelection, ProviderOutcome, SelectionState};

fn ok(body: &str) -> Result<HttpReply, LyricsHttpError> {
    Ok(HttpReply {
        status: 200,
        body: body.into(),
    })
}
fn status(s: u16) -> Result<HttpReply, LyricsHttpError> {
    Ok(HttpReply {
        status: s,
        body: String::new(),
    })
}
fn q() -> TrackQuery {
    TrackQuery {
        title: "Midnight Harbor".into(),
        artist: "Nora Solis".into(),
        album: None,
        duration_sec: Some(200),
        segmented: false,
    }
}
const REC: &str = r#"{"trackName":"Midnight Harbor","artistName":"Nora Solis","duration":201.0,"instrumental":false,"plainLyrics":"a\nb","syncedLyrics":"[00:01.00]a\n[00:03.00]b"}"#;

#[tokio::test]
async fn lrclib_exact_hit_fuzzy_fallback_instrumental_and_errors() {
    let t = MockLyricsTransport::new(vec![ok(REC)]);
    let got = fetch_lrclib(&t, &q()).await.expect("ok").expect("found");
    assert!(
        matches!(got, LyricsPayload::Rich(r) if r.lines.len() == 2 && r.source_provider == Some(P::Lrclib))
    );
    assert!(t.calls()[0].contains("/api/get?") && t.calls()[0].contains("duration=200"));

    let search = format!("[{}]", REC.replace("201.0", "230.0"));
    let far = fetch_lrclib(
        &MockLyricsTransport::new(vec![status(404), ok(&search)]),
        &q(),
    )
    .await
    .expect("ok");
    assert!(
        far.is_none(),
        "duration outside the fuzzy bound is rejected"
    );
    let search = format!("[{}]", REC.replace("201.0", "204.0"));
    let t = MockLyricsTransport::new(vec![status(404), ok(&search)]);
    assert!(fetch_lrclib(&t, &q()).await.expect("ok").is_some());
    assert!(t.calls()[1].contains("/api/search?"));
    let mut seg = q();
    seg.segmented = true;
    let search = format!("[{}]", REC.replace("201.0", "230.0"));
    assert!(
        fetch_lrclib(
            &MockLyricsTransport::new(vec![status(404), ok(&search)]),
            &seg
        )
        .await
        .expect("ok")
        .is_some()
    );

    let inst = r#"{"trackName":"x","artistName":"y","instrumental":true}"#;
    let got = fetch_lrclib(&MockLyricsTransport::new(vec![ok(inst)]), &q())
        .await
        .expect("ok");
    assert!(matches!(got, Some(LyricsPayload::Rich(r)) if r.is_instrumental));
    assert!(
        fetch_lrclib(&MockLyricsTransport::new(vec![status(500)]), &q())
            .await
            .is_err()
    );
    assert!(
        fetch_lrclib(
            &MockLyricsTransport::new(vec![Err(LyricsHttpError::Timeout)]),
            &q()
        )
        .await
        .is_err()
    );
    assert!(
        fetch_lrclib(&MockLyricsTransport::new(vec![ok("not json")]), &q())
            .await
            .is_err()
    );
}

fn fut(ms: u64, outcome: ProviderOutcome) -> ProviderFuture {
    Box::pin(async move {
        tokio::time::sleep(Duration::from_millis(ms)).await;
        outcome
    })
}
fn found(t: &str) -> ProviderOutcome {
    ProviderOutcome::Found(Arc::new(LyricsPayload::Plain(t.into())))
}

#[tokio::test]
async fn race_isolates_a_hung_provider_and_raises_one_quiet_window() {
    let mut events = Vec::new();
    run_race(
        vec![
            (P::YouTubeCaptions, fut(5, found("weak"))),
            (P::YouTubeMusic, fut(150, found("strong"))),
            (P::Lrclib, fut(60_000, ProviderOutcome::Empty)),
        ],
        Duration::from_millis(400),
        Duration::from_millis(30),
        |e| events.push(e),
    )
    .await;
    let quiet = events
        .iter()
        .filter(|e| **e == RaceEvent::QuietWindowElapsed)
        .count();
    assert_eq!(quiet, 1);
    assert_eq!(
        events.first(),
        Some(&RaceEvent::Outcome(P::YouTubeCaptions, found("weak")))
    );
    assert!(
        events.contains(&RaceEvent::Outcome(P::Lrclib, ProviderOutcome::Failed)),
        "timeout -> Failed"
    );
    let mut sel = LyricsSelection::new(vec![P::YouTubeCaptions, P::YouTubeMusic, P::Lrclib], None);
    for e in events {
        match e {
            RaceEvent::Outcome(p, o) => sel.offer(p, o),
            RaceEvent::QuietWindowElapsed => sel.quiet_window_elapsed(),
        }
    }
    assert_eq!(sel.state(), SelectionState::Displayable(P::YouTubeMusic));
}

struct EchoProvider {
    calls: std::sync::Mutex<usize>,
    drop_one: bool,
}

#[async_trait::async_trait]
impl TranslationProvider for EchoProvider {
    async fn translate(
        &self,
        lines: &[String],
        _target: &str,
        mode: TranslationMode,
    ) -> Result<Vec<String>, TranslateError> {
        if let Ok(mut n) = self.calls.lock() {
            *n += 1;
        }
        let mut out: Vec<String> = lines.iter().map(|l| format!("{mode:?}:{l}")).collect();
        if self.drop_one {
            out.pop();
        }
        Ok(out)
    }
}

fn echo(drop_one: bool) -> EchoProvider {
    EchoProvider {
        calls: std::sync::Mutex::new(0),
        drop_one,
    }
}

#[tokio::test]
async fn translation_core_is_inert_until_called_and_keeps_lines_aligned() {
    let p = echo(false);
    assert_eq!(
        *p.calls.lock().expect("calls"),
        0,
        "building it performs no work"
    );
    let lines = vec!["a".to_string(), String::new(), "b".to_string()];
    let r = translate_lines(&p, &lines, "en", TranslationMode::Translate)
        .await
        .expect("ok");
    assert_eq!(r.lines, vec!["Translate:a", "", "Translate:b"]);
    assert_eq!(*p.calls.lock().expect("calls"), 1);
    assert!(
        translate_lines(&p, &[String::new()], "en", TranslationMode::Translate)
            .await
            .is_err(),
        "blank-only input is refused without a call"
    );
    assert_eq!(*p.calls.lock().expect("calls"), 1);
    assert!(matches!(
        translate_lines(&echo(true), &lines, "en", TranslationMode::Romanize).await,
        Err(TranslateError::Misaligned { .. })
    ));
    assert_eq!(plan_chunks(&vec!["x".repeat(700); 3]).len(), 3);
}

#[test]
fn scripts_and_local_files() {
    assert_eq!(dominant_non_latin(["Привет мир"]), Some(Script::Cyrillic));
    assert_eq!(dominant_non_latin(["Hello world", "ok"]), None);
    assert_eq!(
        dominant_non_latin(["こんにちは", "東京"]),
        Some(Script::Kana)
    );
    assert!(is_rtl_line("مرحبا بالعالم") && !is_rtl_line("hello"));
    assert!(
        is_safe_video_id("dQw4w9WgXcQ")
            && !is_safe_video_id("../../etc/pass")
            && !is_safe_video_id("short")
    );
    let l = parse_local_lyrics("LRC", "[00:01.00]hi", None).expect("lrc");
    assert_eq!(l.source_provider, Some(P::LocalFile));
    assert!(parse_local_lyrics("exe", "x", None).is_err());
}
