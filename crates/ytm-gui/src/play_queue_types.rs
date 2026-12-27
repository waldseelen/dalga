use serde::{Deserialize, Serialize};

use crate::media_source::PlayableItem;
use crate::play_origin::PlayOrigin;

/// Playback repeat mode.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum RepeatMode {
    #[default]
    Off,
    All,
    One,
}

impl RepeatMode {
    #[must_use]
    pub const fn cycle(self) -> Self {
        match self {
            Self::Off => Self::All,
            Self::All => Self::One,
            Self::One => Self::Off,
        }
    }

    #[must_use]
    pub const fn short_label(self) -> &'static str {
        match self {
            Self::Off => "Off",
            Self::All => "All",
            Self::One => "1",
        }
    }

    #[must_use]
    pub const fn icon_kind(self) -> crate::icons::Icon {
        match self {
            Self::Off | Self::All => crate::icons::Icon::Repeat,
            Self::One => crate::icons::Icon::RepeatOne,
        }
    }
}

/// Serializable snapshot of `PlayQueue` and playback volume for persistence across restarts.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PlayQueueSnapshot {
    pub tracks: Vec<PlayableItem>,
    pub current_index: Option<usize>,
    pub shuffle: bool,
    pub repeat: RepeatMode,
    #[serde(default)]
    pub recently_played: Vec<PlayableItem>,
    #[serde(default)]
    pub origins: Vec<PlayOrigin>,
    pub volume: f64,
}
