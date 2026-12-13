use super::*;

struct Case {
    name: &'static str,
    input: &'static str,
    secrets: &'static [&'static str],
    keep: &'static [&'static str],
}

const LEAK_CASES: &[Case] = &[
    Case {
        name: "cookie + authorization headers",
        input: "POST /x\nCookie: SAPISID=abc123; SID=zzz; PREF=ok\nAuthorization: SAPISIDHASH 1_deadbeef\nUser-Agent: x",
        secrets: &["abc123", "zzz", "deadbeef"],
        keep: &["Cookie: [REDACTED]", "User-Agent: x", "POST /x"],
    },
    Case {
        name: "inline pairs keep other text",
        input: "cfg dump cookie_len=3 __Secure-3PAPISID=s3cr3t/abc-d; PREF=f6=1 SID=\"q\" end",
        secrets: &["s3cr3t", "\"q\""],
        keep: &[
            "__Secure-3PAPISID=[REDACTED]",
            "PREF=f6=1",
            "cookie_len=3",
            " end",
        ],
    },
    Case {
        name: "json cookie with escapes",
        input: r#"{"cookie": "SAPISID=abc\"d; SID=1", "user_agent": "UA"}"#,
        secrets: &["abc", "SID=1"],
        keep: &[r#""user_agent": "UA""#],
    },
    Case {
        name: "multiple json cookie keys on one line",
        input: r#"{"cookie":"A=sec1","x":{"cookie":"B=sec2"},"Authorization":"Bearer sec3"}"#,
        secrets: &["sec1", "sec2", "sec3"],
        keep: &[r#""x""#],
    },
    Case {
        name: "netscape rows redact any value column",
        input: "#HttpOnly_.youtube.com\tTRUE\t/\tTRUE\t0\t__Secure-3PSID\tvalue123\n.youtube.com\tTRUE\t/\tTRUE\t0\tPREF\tkeep456\n.google.com\tTRUE\t/\tFALSE\t1\t__Secure-1PSIDRTS\trts789",
        secrets: &["value123", "keep456", "rts789"],
        keep: &[
            "#HttpOnly_.youtube.com",
            "__Secure-3PSID\t[REDACTED]",
            "PREF\t[REDACTED]",
        ],
    },
    Case {
        name: "real google cookie names as pairs",
        input: "c: __Secure-1PSIDRTS=a1; __Secure-3PSIDRTS=a2; NID=a3; LSID=a4; OSID=a5; __Host-1PLSID=a6; __Host-3PLSID=a7; __Secure-ROLLOUT_TOKEN=a8; VISITOR_INFO1_LIVE=a9",
        secrets: &[
            "=a1", "=a2", "=a3", "=a4", "=a5", "=a6", "=a7", "=a8", "=a9",
        ],
        keep: &["NID=[REDACTED]"],
    },
    Case {
        name: "spaced equals",
        input: "SID = spaced1 and HSID  =  spaced2",
        secrets: &["spaced1", "spaced2"],
        keep: &["and"],
    },
    Case {
        name: "several hash tokens on one line",
        input: "Authorization: SAPISIDHASH 1_aa SAPISID1PHASH 1_bb SAPISID3PHASH 1_cc ok",
        secrets: &["1_aa", "1_bb", "1_cc"],
        keep: &["ok"],
    },
    Case {
        name: "hash tokens outside a header",
        input: "dbg SAPISIDHASH 1_xx then SAPISID3PHASH 1_yy done",
        secrets: &["1_xx", "1_yy"],
        keep: &["dbg", "done"],
    },
    Case {
        name: "googlevideo query params",
        input: "GET https://r1.googlevideo.com/videoplayback?expire=1&ip=203.0.113.9&sig=AAA&lsig=BBB&pot=CCC&signature=DDD&mime=audio",
        secrets: &["203.0.113.9", "=AAA", "=BBB", "=CCC", "=DDD"],
        keep: &["expire=1", "mime=audio", "videoplayback"],
    },
    Case {
        name: "inline bearer and oauth token",
        input: "refresh ok Bearer ya29.a0AfH6SMBxyz token=ya29.zzzzzzzzzzzz tail",
        secrets: &["a0AfH6SMBxyz", "zzzzzzzzzzzz"],
        keep: &["refresh ok", "tail"],
    },
    Case {
        name: "percent encoded cookie string",
        input: "u=https://x/?c=SAPISID%3Dpct1%3B%20SID%3Dpct2%3B%20PREF%3Dkeep",
        secrets: &["pct1", "pct2"],
        keep: &["PREF%3Dkeep"],
    },
    Case {
        name: "earliest header wins and every header is redacted",
        input: "authorization: Bearer tok1; cookie: a=sec2",
        secrets: &["tok1", "sec2"],
        keep: &["authorization: [REDACTED]"],
    },
    Case {
        name: "several headers on one line",
        input: "x-goog-visitor-id: VISITOR123456 authorization: Basic QWxhZGRpbjpvcGVu cookie: a=b",
        secrets: &["VISITOR123456", "QWxhZGRpbjpvcGVu", "a=b"],
        keep: &["x-goog-visitor-id: [REDACTED]"],
    },
    Case {
        name: "reviewer probe: bearer then cookie",
        input: "req headers: authorization: Bearer ya29.LEAKBEARER; cookie: SAPISID=zz",
        secrets: &["LEAKBEARER", "SAPISID=zz"],
        keep: &["req headers:"],
    },
    Case {
        name: "reviewer probe: set-cookie then visitor id",
        input: "set-cookie: NID=LEAKNID; Path=/ ; x-goog-visitor-id: LEAKV",
        secrets: &["LEAKNID", "LEAKV"],
        keep: &["set-cookie:"],
    },
    Case {
        name: "log prefix before header",
        input: "2026-12-13T10:00:00Z WARN yt-dlp stderr: Cookie: SAPISID=abc; X=y",
        secrets: &["abc", "X=y"],
        keep: &["WARN yt-dlp stderr: Cookie: [REDACTED]"],
    },
    Case {
        name: "set-cookie header",
        input: "Set-Cookie: SID=sess999; Path=/; Secure",
        secrets: &["sess999"],
        keep: &["Set-Cookie: [REDACTED]"],
    },
];

const PROSE_CASES: &[&str] = &[
    "failed to load cookie: file not found at /x",
    "authorization: required before continuing",
    "MYSID=visible SIDEBAR=visible2 sid=visible3",
    "bearer of bad news",
    "set cookie: none configured",
    "ip=10.0.0.1 listening on port=80",
    "cookie_len=3 sidecar=on",
];

#[test]
fn leak_shapes_are_redacted_and_surrounding_text_kept() {
    for case in LEAK_CASES {
        let out = redact_secrets(case.input);
        for secret in case.secrets {
            assert!(
                !out.contains(secret),
                "{}: leaked {secret:?} in {out:?}",
                case.name
            );
        }
        for keep in case.keep {
            assert!(
                out.contains(keep),
                "{}: lost {keep:?} in {out:?}",
                case.name
            );
        }
        assert_eq!(
            redact_secrets(&out),
            out,
            "{}: redaction must be idempotent",
            case.name
        );
    }
}

#[test]
fn diagnostic_prose_is_not_destroyed() {
    for prose in PROSE_CASES {
        assert_eq!(
            redact_secrets(prose),
            *prose,
            "prose was altered: {prose:?}"
        );
    }
}

#[test]
fn auth_credentials_debug_never_prints_cookie_or_visitor_id() {
    let creds = crate::models::AuthCredentials {
        cookie: "SAPISID=topsecret; SID=alsosecret".to_string(),
        user_agent: "UA".to_string(),
        x_goog_authuser: Some("0".to_string()),
        x_goog_page_id: None,
        x_goog_visitor_id: Some("visitorsecret".to_string()),
    };
    let dbg = format!("{creds:?}");
    assert!(!dbg.contains("topsecret"));
    assert!(!dbg.contains("alsosecret"));
    assert!(!dbg.contains("visitorsecret"));
    assert!(dbg.contains("UA"));
}

#[test]
fn megabyte_lines_redact_in_linear_time() {
    let adversarial = [
        "a=b; ".repeat(200_000),
        "SAPISIDHASH x ".repeat(70_000),
        "cookie: ".repeat(120_000),
        "\"cookie\":\"".repeat(100_000),
        "%3B%20SID%3D".repeat(80_000),
        "Bearer ".repeat(140_000),
    ];
    for line in &adversarial {
        assert!(line.len() >= 600_000);
        let start = std::time::Instant::now();
        let out = redact_secrets(line);
        let elapsed = start.elapsed();
        assert!(!out.is_empty());
        assert!(
            elapsed < std::time::Duration::from_secs(5),
            "redaction took {elapsed:?} for a {} byte line",
            line.len()
        );
    }
}
