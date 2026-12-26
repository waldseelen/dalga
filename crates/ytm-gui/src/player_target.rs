//! Safety checks for stream targets handed to mpv `loadfile`.
//!
//! Radio station URLs come from third-party directories and imported playlists. mpv understands
//! far more than HTTP (`file:`, `edl://`, `av://lavfi`, UNC paths, `ytdl://`), so anything that is
//! not a plain http(s) stream must never reach it.

/// True when `url` is a plain `http://` or `https://` stream URL without control characters.
#[must_use]
pub(crate) fn radio_url_allowed(url: &str) -> bool {
    let url = url.trim();
    let lower = url.to_ascii_lowercase();
    let has_scheme = lower
        .strip_prefix("https://")
        .or_else(|| lower.strip_prefix("http://"))
        .is_some_and(|rest| !rest.is_empty() && !rest.starts_with('/'));
    has_scheme && !url.chars().any(|c| c.is_control() || c.is_whitespace())
}

/// Vet a radio source before it can reach mpv: scheme/control-character allow-list, then the
/// SSRF guard (loopback, link-local, cloud metadata, private and other non-public addresses).
/// Returns the source carrying the *normalised* URL, so mpv gets exactly the string that was
/// validated. Non-radio sources pass through untouched.
pub(crate) fn vet_radio_source(
    source: crate::media_source::MediaSource,
) -> Result<crate::media_source::MediaSource, String> {
    use crate::media_source::MediaSource;
    let MediaSource::Radio { stationuuid, url } = source else {
        return Ok(source);
    };
    if !radio_url_allowed(&url) {
        return Err("Unsupported radio stream URL".to_string());
    }
    let normalised = ytm_core::validate_stream_url(&url)
        .map_err(|why| format!("Radio stream blocked: {why}"))?;
    Ok(MediaSource::Radio {
        stationuuid,
        url: normalised.to_string(),
    })
}

/// Held by tests that depend on the process-wide LAN switch.
#[cfg(test)]
pub(crate) fn lan_policy_lock() -> std::sync::MutexGuard<'static, ()> {
    static LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());
    LOCK.lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

#[cfg(test)]
mod tests {
    use super::{radio_url_allowed, vet_radio_source};
    use crate::media_source::MediaSource;

    fn radio(url: &str) -> MediaSource {
        MediaSource::Radio {
            stationuuid: "u".into(),
            url: url.into(),
        }
    }

    #[test]
    fn non_public_radio_targets_are_blocked_before_mpv() {
        let _policy = super::lan_policy_lock();
        for bad in [
            "http://169.254.169.254/latest/meta-data/",
            "http://127.0.0.1:8080/x",
            "http://localhost/x",
            "http://[::1]/x",
            "http://10.0.0.5/live",
            "http://192.168.1.20:8000/lan-radio",
            "http://metadata.google.internal/computeMetadata/v1/",
            "http://[::ffff:169.254.169.254]/",
        ] {
            assert!(vet_radio_source(radio(bad)).is_err(), "must block {bad}");
        }
    }

    #[test]
    fn public_radio_target_is_normalised_and_other_sources_pass() {
        let Ok(MediaSource::Radio { url, .. }) =
            vet_radio_source(radio("HTTP://Stream.Example.org:80/live"))
        else {
            panic!("public stream must be accepted");
        };
        assert_eq!(url, "http://stream.example.org/live");
        assert!(vet_radio_source(radio("http://stream.example.org/a b")).is_err());
        let yt = MediaSource::YouTube {
            video_id: "abc".into(),
        };
        assert!(matches!(
            vet_radio_source(yt),
            Ok(MediaSource::YouTube { .. })
        ));
    }

    #[test]
    fn accepts_plain_http_and_https_streams() {
        assert!(radio_url_allowed("http://stream.example.org:8000/live.mp3"));
        assert!(radio_url_allowed("HTTPS://radio.example.com/a?b=c"));
        assert!(
            radio_url_allowed("http://192.168.1.20:8000/lan-radio"),
            "scheme-only layer"
        );
    }

    #[test]
    fn rejects_non_http_schemes_and_paths_mpv_would_open() {
        for bad in [
            "file:///C:/Users/x/secret.txt",
            "\\\\attacker\\share\\x.mp3",
            "C:\\Windows\\win.ini",
            "edl://%10!no_clip;/etc/passwd",
            "av://lavfi:sine",
            "ytdl://https://example.org",
            "smb://host/share",
            "-vo=null",
            "http:///no-host",
            "http://",
            "",
            "http://a b/c",
            "http://a/\nb",
        ] {
            assert!(!radio_url_allowed(bad), "must reject {bad:?}");
        }
    }
}
