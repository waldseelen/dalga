use std::sync::mpsc::{self, Receiver};
use std::time::{Duration, Instant};

use crate::media_source::{MediaSource, PlayableItem};
use crate::player::{PlayerSnapshot, PlayerState};
use souvlaki::{
    MediaControlEvent, MediaControls, MediaMetadata, MediaPlayback, MediaPosition, PlatformConfig,
};

/// Owned MPRIS2 / SMTC metadata resolved per [`MediaSource`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MprisMetadataOwned {
    pub title: String,
    pub artist: Option<String>,
    pub album: Option<String>,
    pub cover_url: Option<String>,
    pub duration: Option<Duration>,
}

/// Build OS media metadata tailored to the active [`MediaSource`] and live ICY `media_title`.
#[must_use]
pub fn build_mpris_metadata(item: &PlayableItem, media_title: Option<&str>) -> MprisMetadataOwned {
    match &item.source {
        MediaSource::YouTube { .. } | MediaSource::LocalFile { .. } | MediaSource::Video { .. } => {
            // A scanned cover is a plain path; the OS only reads it as a `file://` URL.
            let local = matches!(item.source, MediaSource::LocalFile { .. });
            MprisMetadataOwned {
                title: item.title.clone(),
                artist: item.primary_artist_name().map(str::to_string),
                album: item.album.as_ref().map(|a| a.name.clone()),
                cover_url: item.artwork.as_ref().map(|art| {
                    if local {
                        format!("file://{art}")
                    } else {
                        art.clone()
                    }
                }),
                duration: item.duration_sec.map(|s| Duration::from_secs(u64::from(s))),
            }
        }
        MediaSource::Radio { .. } => {
            let icy = media_title.map(str::trim).filter(|s| !s.is_empty());
            let (title, artist) = match icy {
                Some(now_playing) => (now_playing.to_string(), Some(item.title.clone())),
                None => (
                    item.title.clone(),
                    item.primary_artist_name()
                        .map(str::to_string)
                        .or_else(|| Some("Radio".to_string())),
                ),
            };
            MprisMetadataOwned {
                title,
                artist,
                album: Some("Radio".to_string()),
                cover_url: item.artwork.clone(),
                duration: None,
            }
        }
    }
}

/// Normalized OS media key events forwarded from MPRIS2 (Linux) or SMTC (Windows).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MediaKeyEvent {
    TogglePause,
    Play,
    Pause,
    Next,
    Previous,
    Stop,
    /// The position slider of the OS media panel was moved.
    SeekTo(Duration),
}

/// What the OS panel shows: playing, paused, or `None` for nothing loaded. A track that is still
/// loading counts as playing, so the panel offers "pause" right after a play press.
pub(crate) const fn os_playing(state: &PlayerState) -> Option<bool> {
    match state {
        PlayerState::Loading { .. }
        | PlayerState::Playing { .. }
        | PlayerState::Buffering { .. } => Some(true),
        PlayerState::Paused { .. } | PlayerState::Retrying { .. } => Some(false),
        PlayerState::Stopped | PlayerState::Offline | PlayerState::Error(_) => None,
    }
}

/// Playback state last sent to the OS, which does not advance the position by itself.
#[derive(Debug, Clone, Copy)]
struct SentPlayback {
    playing: Option<bool>,
    position: Duration,
    at: Instant,
}

impl SentPlayback {
    const REFRESH: Duration = Duration::from_secs(5);
    const JUMP: Duration = Duration::from_secs(2);

    /// Resend on a state change, on a seek, and every few seconds while playing.
    fn is_stale(&self, playing: Option<bool>, position: Duration, now: Instant) -> bool {
        let elapsed = if playing == Some(true) {
            now.saturating_duration_since(self.at)
        } else {
            Duration::ZERO
        };
        self.playing != playing
            || elapsed >= Self::REFRESH
            || position.abs_diff(self.position + elapsed) >= Self::JUMP
    }
}

/// Cross-platform OS media controls bridge (`souvlaki` MPRIS2 / SMTC) with headless safety.
pub struct OsMediaBridge {
    controls: Option<MediaControls>,
    rx: Receiver<MediaKeyEvent>,
    last_meta_key: Option<(String, Option<String>, Option<Duration>)>,
    last_playback: Option<SentPlayback>,
}

impl OsMediaBridge {
    /// Initialize OS media controls without a window handle (safe no-op on headless/Windows tests).
    #[must_use]
    pub fn new() -> Self {
        Self::build(None, None)
    }

    /// Initialize OS media controls from `eframe::CreationContext` (extracts Win32 `HWND` on Windows).
    #[must_use]
    pub fn from_creation_context(cc: &eframe::CreationContext<'_>) -> Self {
        #[cfg(windows)]
        {
            use raw_window_handle::{HasWindowHandle, RawWindowHandle};
            let hwnd = cc.window_handle().ok().and_then(|h| match h.as_raw() {
                RawWindowHandle::Win32(win32) => Some(win32.hwnd.get() as *mut std::ffi::c_void),
                _ => None,
            });
            Self::build(hwnd, Some(cc.egui_ctx.clone()))
        }
        #[cfg(not(windows))]
        {
            Self::build(None, Some(cc.egui_ctx.clone()))
        }
    }

    /// Initialize OS media controls with an optional Win32 `HWND` (`SMTC` on Windows, `MPRIS2` on Linux).
    #[must_use]
    pub fn with_hwnd(hwnd: Option<*mut std::ffi::c_void>) -> Self {
        Self::build(hwnd, None)
    }

    /// `wake` is repainted on every key, so keys act at once while the app sleeps.
    fn build(hwnd: Option<*mut std::ffi::c_void>, wake: Option<eframe::egui::Context>) -> Self {
        let (tx, rx) = mpsc::channel::<MediaKeyEvent>();
        #[cfg(windows)]
        let can_init = hwnd.is_some();
        #[cfg(not(windows))]
        let can_init = true;

        let controls = if can_init {
            let config = PlatformConfig {
                dbus_name: "ytm_architect",
                display_name: crate::brand::MPRIS_DISPLAY_NAME,
                hwnd,
            };
            MediaControls::new(config).ok().and_then(|mut c| {
                let attach_res = c.attach(move |ev: MediaControlEvent| {
                    let mapped = match ev {
                        MediaControlEvent::Toggle => Some(MediaKeyEvent::TogglePause),
                        MediaControlEvent::Play => Some(MediaKeyEvent::Play),
                        MediaControlEvent::Pause => Some(MediaKeyEvent::Pause),
                        MediaControlEvent::Next => Some(MediaKeyEvent::Next),
                        MediaControlEvent::Previous => Some(MediaKeyEvent::Previous),
                        MediaControlEvent::Stop => Some(MediaKeyEvent::Stop),
                        MediaControlEvent::SetPosition(MediaPosition(at)) => {
                            Some(MediaKeyEvent::SeekTo(at))
                        }
                        _ => None,
                    };
                    if let Some(m) = mapped {
                        let _ = tx.send(m);
                        if let Some(ctx) = &wake {
                            crate::win_hidden_pump::wake(ctx);
                        }
                    }
                });
                attach_res.ok().map(|()| c)
            })
        } else {
            None
        };

        Self {
            controls,
            rx,
            last_meta_key: None,
            last_playback: None,
        }
    }

    /// Drain pending OS media key events without blocking.
    pub fn poll_events(&self) -> Vec<MediaKeyEvent> {
        let mut out = Vec::new();
        while let Ok(ev) = self.rx.try_recv() {
            out.push(ev);
        }
        out
    }

    /// Synchronize current item metadata and playback state to MPRIS2 / SMTC when changed.
    pub fn sync_state(&mut self, current: Option<&PlayableItem>, snap: &PlayerSnapshot) {
        let Some(controls) = self.controls.as_mut() else {
            return;
        };

        let next_key = current.map(|item| {
            let icy = match &item.source {
                MediaSource::Radio { .. } => snap.media_title.clone(),
                MediaSource::YouTube { .. }
                | MediaSource::LocalFile { .. }
                | MediaSource::Video { .. } => None,
            };
            // Local files may carry no length; mpv knows it once the file is open.
            let measured = (item.duration_sec.is_none() && !snap.is_live)
                .then(|| whole_seconds(snap.duration_sec))
                .filter(|d| !d.is_zero());
            (item.source.stable_id(), icy, measured)
        });
        if self.last_meta_key != next_key {
            let measured = next_key.as_ref().and_then(|(_, _, d)| *d);
            self.last_meta_key = next_key;
            self.last_playback = None;
            if let Some(item) = current {
                let meta = build_mpris_metadata(item, snap.media_title.as_deref());
                // Windows keeps the previous track's text for a field that is not set.
                let blank = cfg!(windows).then_some("");
                let mut shown = MediaMetadata {
                    title: Some(&meta.title),
                    artist: meta.artist.as_deref().or(blank),
                    album: meta.album.as_deref().or(blank),
                    cover_url: meta.cover_url.as_deref(),
                    duration: meta.duration.or(measured),
                };
                // An unreadable cover fails the whole update: send the text without it.
                if controls.set_metadata(shown.clone()).is_err() {
                    shown.cover_url = None;
                    let _ = controls.set_metadata(shown);
                }
            }
        }

        let playing = os_playing(&snap.state);
        let position = if snap.is_live || playing.is_none() {
            Duration::ZERO
        } else {
            Duration::try_from_secs_f64(snap.position_sec).unwrap_or_default()
        };
        let now = Instant::now();
        if self
            .last_playback
            .is_none_or(|sent| sent.is_stale(playing, position, now))
        {
            self.last_playback = Some(SentPlayback {
                playing,
                position,
                at: now,
            });
            let progress = (!snap.is_live).then_some(MediaPosition(position));
            let _ = controls.set_playback(match playing {
                Some(true) => MediaPlayback::Playing { progress },
                Some(false) => MediaPlayback::Paused { progress },
                None => MediaPlayback::Stopped,
            });
        }
    }
}

fn whole_seconds(sec: f64) -> Duration {
    Duration::from_secs(
        Duration::try_from_secs_f64(sec)
            .unwrap_or_default()
            .as_secs(),
    )
}

impl Default for OsMediaBridge {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn os_media_bridge_initializes_gracefully_without_panicking() {
        let mut bridge = OsMediaBridge::new();
        bridge.sync_state(None, &PlayerSnapshot::default());
        assert!(bridge.poll_events().is_empty());
    }

    #[test]
    fn mpris_metadata_formats_youtube_and_radio_with_icy() {
        let yt = PlayableItem {
            title: "Midnight City".to_string(),
            artists: vec![ytm_core::ArtistRef {
                name: "M83".to_string(),
                browse_id: None,
            }],
            album: Some(ytm_core::AlbumRef {
                name: "Hurry Up".to_string(),
                browse_id: None,
            }),
            duration_sec: Some(243),
            artwork: Some("https://img.example/m83.jpg".to_string()),
            set_video_id: None,
            source: MediaSource::YouTube {
                video_id: "dX3k_QDnzHE".to_string(),
            },
        };
        let yt_meta = build_mpris_metadata(&yt, Some("ignored icy"));
        assert_eq!(yt_meta.title, "Midnight City");
        assert_eq!(yt_meta.artist.as_deref(), Some("M83"));
        assert_eq!(yt_meta.album.as_deref(), Some("Hurry Up"));
        assert_eq!(yt_meta.duration, Some(Duration::from_secs(243)));

        let radio = PlayableItem {
            title: "TRT FM".to_string(),
            artists: Vec::new(),
            album: None,
            duration_sec: None,
            artwork: Some("https://radio.example/trt.png".to_string()),
            set_video_id: None,
            source: MediaSource::Radio {
                stationuuid: "uuid-trt".to_string(),
                url: "https://stream.example/trtfm.mp3".to_string(),
            },
        };
        let radio_idle = build_mpris_metadata(&radio, None);
        assert_eq!(radio_idle.title, "TRT FM");
        assert_eq!(radio_idle.artist.as_deref(), Some("Radio"));
        assert_eq!(radio_idle.duration, None);

        let radio_icy = build_mpris_metadata(&radio, Some("Sezen Aksu - Gulumse"));
        assert_eq!(radio_icy.title, "Sezen Aksu - Gulumse");
        assert_eq!(radio_icy.artist.as_deref(), Some("TRT FM"));
        assert_eq!(radio_icy.album.as_deref(), Some("Radio"));
    }

    #[test]
    fn a_local_cover_reaches_the_os_as_a_file_url() {
        let mut item = PlayableItem::from_local_path(std::path::Path::new("song.mp3"));
        item.artwork = Some("covers/local_a.img".to_string());
        let meta = build_mpris_metadata(&item, None);
        assert_eq!(meta.cover_url.as_deref(), Some("file://covers/local_a.img"));
    }

    #[test]
    fn a_loading_track_is_shown_as_playing() {
        let loading = PlayerState::Loading {
            video_id: String::new(),
            title: String::new(),
        };
        assert_eq!(os_playing(&loading), Some(true));
        assert_eq!(os_playing(&PlayerState::Stopped), None);
    }

    #[test]
    fn position_is_resent_on_seek_state_change_and_every_few_seconds() {
        let at = Instant::now();
        let sec = Duration::from_secs;
        let sent = SentPlayback {
            playing: Some(true),
            position: sec(10),
            at,
        };
        assert!(!sent.is_stale(Some(true), sec(11), at + sec(1)));
        assert!(sent.is_stale(Some(true), sec(60), at + sec(1)), "seek");
        assert!(sent.is_stale(Some(false), sec(11), at + sec(1)), "pause");
        assert!(sent.is_stale(Some(true), sec(15), at + sec(5)), "refresh");
        let paused = SentPlayback {
            playing: Some(false),
            ..sent
        };
        assert!(!paused.is_stale(Some(false), sec(10), at + sec(600)));
    }
}
