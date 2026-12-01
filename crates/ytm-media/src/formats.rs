//! Available format preset & height derivation from probed video metadata.

use crate::args::{AudioFormat, Container, Preset};
use crate::probe::ProbeInfo;

pub const STANDARD_HEIGHTS: [u32; 8] = [4320, 2160, 1440, 1080, 720, 480, 360, 240];

/// Return standard video heights supported by the probed source (8K → 240p).
#[must_use]
pub fn available_heights(info: &ProbeInfo) -> Vec<u32> {
    let max_avail = info.heights.iter().copied().max();
    STANDARD_HEIGHTS
        .iter()
        .copied()
        .filter(|&h| max_avail.is_none_or(|m| m >= h))
        .collect()
}

/// Human-readable label for an optional max video height.
#[must_use]
pub fn height_label(max_height: Option<u32>) -> String {
    match max_height {
        None => "Best (Auto)".to_string(),
        Some(4320) => "4320p (8K)".to_string(),
        Some(2160) => "2160p (4K)".to_string(),
        Some(1440) => "1440p (2K)".to_string(),
        Some(h) => format!("{h}p"),
    }
}

/// Derive user-selectable download presets from probed metadata.
///
/// Includes Best Video across all containers, matching resolutions available on the source,
/// and all audio formats (FLAC, WAV, MP3, M4A, OPUS, AAC, Vorbis).
#[must_use]
pub fn presets_for(info: &ProbeInfo) -> Vec<Preset> {
    let mut out = Vec::new();
    for container in Container::ALL {
        out.push(Preset::Video {
            max_height: None,
            container,
        });
    }
    for h in available_heights(info) {
        out.push(Preset::Video {
            max_height: Some(h),
            container: Container::Mp4,
        });
    }
    for format in AudioFormat::ALL {
        out.push(Preset::Audio { format });
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn filters_resolutions_by_max_available_height_and_keeps_all_audio() {
        let info = ProbeInfo {
            title: "Clip".into(),
            uploader: None,
            duration_sec: Some(60),
            thumbnail: None,
            is_playlist: false,
            entries: Vec::new(),
            heights: vec![1080, 720, 480],
        };
        let presets = presets_for(&info);
        assert!(!presets.contains(&Preset::Video {
            max_height: Some(2160),
            container: Container::Mp4,
        }));
        assert!(presets.contains(&Preset::Video {
            max_height: Some(1080),
            container: Container::Mp4,
        }));
        assert!(presets.contains(&Preset::Audio {
            format: AudioFormat::Flac,
        }));
        assert!(presets.contains(&Preset::Audio {
            format: AudioFormat::Wav,
        }));
        assert!(presets.contains(&Preset::Audio {
            format: AudioFormat::Opus,
        }));
    }
}
