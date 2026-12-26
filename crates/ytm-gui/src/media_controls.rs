use std::sync::mpsc::{self, Receiver};
use std::time::Duration;

use crate::media_source::{MediaSource, PlayableItem};
use crate::player::{PlayerSnapshot, PlayerState};
use souvlaki::{MediaControlEvent, MediaControls, MediaMetadata, MediaPlayback, PlatformConfig};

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
}

/// Cross-platform OS media controls bridge (`souvlaki` MPRIS2 / SMTC) with headless safety.
pub struct OsMediaBridge {
    controls: Option<MediaControls>,
    rx: Receiver<MediaKeyEvent>,
    last_meta_key: Option<(String, Option<String>)>,
    last_playing: Option<bool>,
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
                        _ => None,
                    };
                    if let Some(m) = mapped {
                        let _ = tx.send(m);
                        if let Some(ctx) = &wake {
                            ctx.request_repaint();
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
            last_playing: None,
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
            (item.source.stable_id(), icy)
        });
        if self.last_meta_key != next_key {
            self.last_meta_key = next_key;
            if let Some(item) = current {
                let meta = build_mpris_metadata(item, snap.media_title.as_deref());
                let _ = controls.set_metadata(MediaMetadata {
                    title: Some(&meta.title),
                    artist: meta.artist.as_deref(),
                    album: meta.album.as_deref(),
                    cover_url: meta.cover_url.as_deref(),
                    duration: meta.duration,
                });
            }
        }

        let is_playing = matches!(snap.state, PlayerState::Playing { .. });
        let is_active = snap.state.is_active();
        let next_flag = is_active.then_some(is_playing);
        if self.last_playing != next_flag {
            self.last_playing = next_flag;
            let pb = match next_flag {
                Some(true) => MediaPlayback::Playing { progress: None },
                Some(false) => MediaPlayback::Paused { progress: None },
                None => MediaPlayback::Stopped,
            };
            let _ = controls.set_playback(pb);
        }
    }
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
}
