//! Rich lyrics domain contract (`schema v8`): provider identity, word/syllable timing and the
//! `Rich` payload. Everything is integer milliseconds so the enclosing `LyricsPayload` keeps
//! deriving `Eq`, and every field added after the first release is `#[serde(default)]` so old
//! `lyrics_cache` rows keep deserializing.

use serde::{Deserialize, Serialize};

/// Where a lyrics payload came from. Declaration order is rank order: later variants win ties.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub enum LyricsProvider {
    /// Manual YouTube caption track (`fmt=json3`, never auto-generated ASR).
    YouTubeCaptions,
    /// Community LRCLIB (`lrclib.net`).
    Lrclib,
    /// Native YouTube Music lyrics tab.
    YouTubeMusic,
    /// User-provided `.lrc` / `.ttml` next to a local file or in the lyrics folder.
    LocalFile,
}

impl LyricsProvider {
    /// Every provider, lowest rank first.
    pub const ALL: [Self; 4] = [
        Self::YouTubeCaptions,
        Self::Lrclib,
        Self::YouTubeMusic,
        Self::LocalFile,
    ];

    /// Rank used by the selection arbiter (higher wins).
    #[must_use]
    pub const fn rank(self) -> u8 {
        match self {
            Self::YouTubeCaptions => 0,
            Self::Lrclib => 1,
            Self::YouTubeMusic => 2,
            Self::LocalFile => 3,
        }
    }

    /// Stable machine id persisted in `lyrics_meta.pinned_provider`.
    #[must_use]
    pub const fn id(self) -> &'static str {
        match self {
            Self::YouTubeCaptions => "captions",
            Self::Lrclib => "lrclib",
            Self::YouTubeMusic => "ytmusic",
            Self::LocalFile => "local",
        }
    }

    /// Inverse of [`Self::id`]; unknown ids (future versions) parse to `None`.
    #[must_use]
    pub fn from_id(id: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|p| p.id() == id)
    }
}

/// One word or syllable with its own timing inside a [`RichLine`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TimedWord {
    pub start_ms: u64,
    pub end_ms: u64,
    pub text: String,
}

/// What a row of the lyrics list represents.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum LineKind {
    #[default]
    Lyric,
    /// Instrumental break (an empty timed line, or an injected gap row).
    Interlude,
}

/// One timed lyric line, optionally with word/syllable timing.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RichLine {
    pub start_ms: u64,
    pub end_ms: u64,
    pub text: String,
    #[serde(default)]
    pub words: Vec<TimedWord>,
    #[serde(default)]
    pub kind: LineKind,
}

impl RichLine {
    /// Plain timed line without word timing.
    #[must_use]
    pub fn new(start_ms: u64, end_ms: u64, text: impl Into<String>) -> Self {
        Self {
            start_ms,
            end_ms,
            text: text.into(),
            words: Vec::new(),
            kind: LineKind::Lyric,
        }
    }
}

/// Provider-tagged, time-synchronized lyrics. `lines` is sorted by `start_ms`.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct RichLyrics {
    #[serde(default)]
    pub lines: Vec<RichLine>,
    /// The provider says the track has no vocals (`lines` is empty).
    #[serde(default)]
    pub is_instrumental: bool,
    #[serde(default)]
    pub source_provider: Option<LyricsProvider>,
}

impl RichLyrics {
    /// `true` when at least one line carries word/syllable timing.
    #[must_use]
    pub fn has_word_timing(&self) -> bool {
        self.lines.iter().any(|l| !l.words.is_empty())
    }

    /// `true` when there is nothing to show and the track is not flagged instrumental.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        !self.is_instrumental && self.lines.iter().all(|l| l.text.trim().is_empty())
    }

    /// Instrumental marker with no lines.
    #[must_use]
    pub fn instrumental(provider: LyricsProvider) -> Self {
        Self {
            lines: Vec::new(),
            is_instrumental: true,
            source_provider: Some(provider),
        }
    }
}
