use super::*;

const HASH: &str = "c9e15763f722f23e98a29decdfae341b98d53056";

fn magnet(extra: &str) -> String {
    format!("magnet:?xt=urn:btih:{HASH}{extra}")
}

#[test]
fn magnets_need_a_valid_info_hash_and_no_whitespace_or_control_characters() {
    assert!(
        parse_magnet(&magnet(
            "&dn=Ubuntu+24.04&tr=udp%3A%2F%2Ftracker.example%3A80"
        ))
        .is_ok()
    );
    assert!(parse_magnet(&magnet("")).is_ok());
    // 32-char base32 form and BEP 52 multihash form.
    assert!(parse_magnet("magnet:?xt=urn:btih:ABCDEFGHIJKLMNOPQRSTUVWXYZ234567").is_ok());
    assert!(parse_magnet(&format!("magnet:?xt=urn:btmh:1220{}", "a".repeat(64))).is_ok());
    // Surrounding quotes (Explorer "Copy as path") are accepted.
    assert!(parse_magnet(&format!("\"{}\"", magnet(""))).is_ok());

    for bad in [
        "".to_string(),
        "magnet:?dn=no-hash".to_string(),
        "magnet:?xt=urn:btih:short".to_string(),
        "magnet:?xt=urn:btih:zzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzz".to_string(),
        "magnet:?xt=urn:sha1:c9e15763f722f23e98a29decdfae341b98d53056".to_string(),
        magnet("&dn=two words"),
        magnet("\n--rpc-listen-all=true"),
        magnet("&dn=a\tb"),
        format!("{}{}", magnet("&dn="), "a".repeat(5000)),
        "http://example.org/a.torrent".to_string(),
    ] {
        assert!(parse_magnet(&bad).is_err(), "must reject {bad:.60}");
    }
}

#[test]
fn torrent_files_must_exist_be_absolute_small_and_end_in_dot_torrent() {
    let dir = tempfile::tempdir().expect("tempdir");
    let file = dir.path().join("Ubuntu ISO.TORRENT");
    std::fs::write(&file, b"d8:announce0:e").expect("write");
    let ok = parse_torrent_input(&file.to_string_lossy()).expect("valid file");
    assert_eq!(ok, TorrentSource::File(file.clone()));
    assert_eq!(ok.display_title(), "Ubuntu ISO.TORRENT");
    assert!(parse_torrent_input(&format!("\"{}\"", file.display())).is_ok());

    assert_eq!(
        parse_torrent_input(&dir.path().join("missing.torrent").to_string_lossy()),
        Err(TorrentInputError::FileMissing)
    );
    // A directory named like a torrent is not a file.
    let fake_dir = dir.path().join("folder.torrent");
    std::fs::create_dir(&fake_dir).expect("mkdir");
    assert_eq!(
        parse_torrent_input(&fake_dir.to_string_lossy()),
        Err(TorrentInputError::FileMissing)
    );
    for relative in [
        "a.torrent",
        "../a.torrent",
        "--rpc-secret=x.torrent",
        "-x.torrent",
    ] {
        assert_eq!(
            parse_torrent_input(relative),
            Err(TorrentInputError::NotAbsolutePath),
            "{relative}"
        );
    }
    assert_eq!(
        parse_torrent_input(&dir.path().join("notes.txt").to_string_lossy()),
        Err(TorrentInputError::NotMagnetOrTorrent)
    );
    let big = dir.path().join("big.torrent");
    std::fs::write(&big, vec![0_u8; 10 * 1024 * 1024 + 1]).expect("write big");
    assert_eq!(
        parse_torrent_input(&big.to_string_lossy()),
        Err(TorrentInputError::FileTooLarge)
    );
}

#[test]
fn classification_is_io_free_and_case_insensitive() {
    assert!(looks_like_torrent("MAGNET:?xt=urn:btih:x"));
    assert!(looks_like_torrent("  \"C:\\Users\\me\\a.TORRENT\"  "));
    assert!(!looks_like_torrent("https://www.youtube.com/watch?v=abc"));
    assert!(!looks_like_torrent(""));
}

#[test]
fn argv_is_built_without_a_shell_and_disables_seeding() {
    let src = TorrentSource::Magnet(magnet("&dn=a&b;rm -rf /"));
    // (such a magnet is rejected by parse_magnet; build_aria2_args still must not split it)
    let args = build_aria2_args(&src, Path::new("D:\\Down loads"));
    assert!(args.contains(&"--seed-time=0".to_string()));
    assert!(args.contains(&"--no-conf=true".to_string()));
    assert!(args.contains(&"--human-readable=false".to_string()));
    assert!(args.contains(&"--dir=D:\\Down loads".to_string()));
    assert_eq!(args.last().map(String::as_str), Some(src.as_arg().as_str()));
    // The source is exactly one trailing element and no later element can be read as an option.
    assert_eq!(args.iter().filter(|a| a.starts_with("magnet:")).count(), 1);
    assert!(
        args.iter()
            .take(args.len() - 1)
            .all(|a| a.starts_with("--"))
    );
}

#[test]
fn display_titles_come_from_dn_or_fall_back() {
    let named = parse_magnet(&magnet("&dn=Big+Buck%20Bunny%21")).unwrap();
    assert_eq!(named.display_title(), "Big Buck Bunny!");
    assert_eq!(
        parse_magnet(&magnet("")).unwrap().display_title(),
        "Magnet link"
    );
    let long = parse_magnet(&magnet(&format!("&dn={}", "x".repeat(400)))).unwrap();
    assert_eq!(long.display_title().chars().count(), 120);
}

#[test]
fn progress_lines_parse_with_and_without_totals() {
    let p = parse_aria2_line("[#2089b0 409600/34603008(1%) CN:1 SD:2 DL:117760 UL:0 ETA:4m51s]")
        .expect("line");
    assert_eq!(p.downloaded, 409_600);
    assert_eq!(p.total, Some(34_603_008));
    assert_eq!(p.speed_bps, Some(117_760.0));
    assert_eq!(p.eta_sec, Some(291));
    assert!((crate::percent(&p).unwrap() - 0.0118).abs() < 0.001);

    // Magnet metadata phase: no total yet, no ETA.
    let meta = parse_aria2_line("[#aa11bb 0B/0B CN:0 SD:0 DL:0B]").expect("metadata line");
    assert_eq!((meta.downloaded, meta.total, meta.eta_sec), (0, None, None));

    // Readout embedded in a longer line, with a day-long ETA.
    let long = parse_aria2_line("12/01 10:00:00 [NOTICE] x [#ffffff 1/100(1%) DL:5 ETA:1d2h3m4s]")
        .expect("embedded");
    assert_eq!(long.eta_sec, Some(86_400 + 7_200 + 180 + 4));

    for junk in [
        "",
        "[download] 10%",
        "[#nogid]",
        "[#a b/c]",
        "*** Download Progress Summary ***",
    ] {
        assert!(parse_aria2_line(junk).is_none(), "{junk}");
    }
}

#[test]
fn line_splitter_handles_carriage_return_rewrites_split_chunks_and_overlong_lines() {
    let mut s = LineSplitter::default();
    assert!(s.push(b"[#a 1/10").is_empty());
    let lines = s.push(b"(10%) DL:1]\r[#a 2/10(20%) DL:1]\nnext");
    assert_eq!(lines, vec!["[#a 1/10(10%) DL:1]", "[#a 2/10(20%) DL:1]"]);
    assert_eq!(s.push(b"\r\n"), vec!["next"]);
    // A line beyond the bound is dropped whole instead of growing without limit.
    let mut flood = LineSplitter::default();
    assert!(flood.push(&vec![b'x'; MAX_LINE_BYTES * 3]).is_empty());
    assert!(flood.push(b"\n").is_empty());
    assert_eq!(flood.push(b"ok\n"), vec!["ok"]);
}

#[test]
fn exit_codes_have_plain_messages() {
    assert!(explain_aria2_exit(Some(9), "").contains("disk space"));
    assert!(explain_aria2_exit(Some(3), "").contains("not found"));
    assert!(explain_aria2_exit(Some(6), "").contains("Network"));
    assert!(explain_aria2_exit(Some(99), "boom").ends_with("boom"));
}

#[tokio::test]
async fn a_missing_aria2c_is_reported_as_missing_not_as_a_crash() {
    let src = parse_magnet(&magnet("")).unwrap();
    let res = run_torrent(
        Path::new("definitely-not-installed-aria2c-binary"),
        &src,
        Path::new("."),
        Arc::new(AtomicBool::new(false)),
        |_| {},
    )
    .await;
    assert!(matches!(res, Err(MediaError::Aria2Missing)), "{res:?}");
}

#[tokio::test]
async fn cancelling_before_start_never_spawns() {
    let src = parse_magnet(&magnet("")).unwrap();
    let res = run_torrent(
        Path::new("definitely-not-installed-aria2c-binary"),
        &src,
        Path::new("."),
        Arc::new(AtomicBool::new(true)),
        |_| {},
    )
    .await;
    assert!(matches!(res, Err(MediaError::Cancelled)), "{res:?}");
}

/// A stand-in `aria2c` (batch file on Windows, shell script elsewhere): prints two readouts,
/// then exits with `exit_code`. Exercises the real spawn / stream / exit-status path.
fn fake_aria2c(dir: &Path, exit_code: i32, sleepy: bool) -> PathBuf {
    #[cfg(windows)]
    {
        let path = dir.join("fake-aria2c.cmd");
        let tail = if sleepy {
            "ping -n 4 127.0.0.1 >nul\r\n"
        } else {
            ""
        };
        std::fs::write(
            &path,
            format!(
                "@echo off\r\necho [#a1 25/100(25%%) CN:1 DL:50 ETA:2s]\r\n{tail}echo [#a1 100/100(100%%) CN:1 DL:50 ETA:0s]\r\necho boom 1>&2\r\nexit /b {exit_code}\r\n"
            ),
        )
        .expect("write fake");
        path
    }
    #[cfg(not(windows))]
    {
        let path = dir.join("fake-aria2c.sh");
        let tail = if sleepy { "sleep 3\n" } else { "" };
        let body = format!(
            "#!/bin/sh\necho '[#a1 25/100(25%) CN:1 DL:50 ETA:2s]'\n{tail}echo '[#a1 100/100(100%) CN:1 DL:50 ETA:0s]'\necho boom 1>&2\nexit {exit_code}\n"
        );
        // Another process writes the script. Were it open for writing here, a child started by a
        // parallel test could inherit the handle and Linux would refuse to run it (ETXTBSY).
        let status = std::process::Command::new("sh")
            .args(["-c", r#"printf %s "$2" > "$1" && chmod 755 "$1""#, "sh"])
            .arg(&path)
            .arg(&body)
            .status()
            .expect("run sh");
        assert!(status.success(), "write fake");
        path
    }
}

#[tokio::test]
async fn a_child_that_exits_zero_streams_progress_and_succeeds() {
    let dir = tempfile::tempdir().expect("tempdir");
    let tool = fake_aria2c(dir.path(), 0, false);
    let src = parse_magnet(&magnet("")).unwrap();
    let mut seen = Vec::new();
    let out = run_torrent(
        &tool,
        &src,
        dir.path(),
        Arc::new(AtomicBool::new(false)),
        |p| seen.push(p),
    )
    .await
    .expect("exit 0 is success");
    assert_eq!(out, dir.path());
    assert!(seen.len() >= 2, "{seen:?}");
    assert_eq!(seen[0].downloaded, 25);
    assert_eq!(seen.last().map(|p| p.downloaded), Some(100));
}

#[tokio::test]
async fn a_failing_child_maps_its_exit_code_and_stderr_tail() {
    let dir = tempfile::tempdir().expect("tempdir");
    let tool = fake_aria2c(dir.path(), 9, false);
    let src = parse_magnet(&magnet("")).unwrap();
    let err = run_torrent(
        &tool,
        &src,
        dir.path(),
        Arc::new(AtomicBool::new(false)),
        |_| {},
    )
    .await
    .expect_err("exit 9 is a failure");
    let text = err.to_string();
    assert!(
        text.contains("disk space") && text.contains("boom"),
        "{text}"
    );
}

#[tokio::test]
async fn cancelling_a_running_child_stops_it_promptly() {
    let dir = tempfile::tempdir().expect("tempdir");
    let tool = fake_aria2c(dir.path(), 0, true);
    let src = parse_magnet(&magnet("")).unwrap();
    let cancel = Arc::new(AtomicBool::new(false));
    let flag = Arc::clone(&cancel);
    let started = std::time::Instant::now();
    let res = run_torrent(&tool, &src, dir.path(), cancel, move |_| {
        flag.store(true, Ordering::Relaxed);
    })
    .await;
    assert!(matches!(res, Err(MediaError::Cancelled)), "{res:?}");
    assert!(
        started.elapsed() < Duration::from_secs(3),
        "{:?}",
        started.elapsed()
    );
}
