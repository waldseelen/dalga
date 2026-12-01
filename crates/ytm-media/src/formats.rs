//! Available format preset derivation from probed video heights.

use crate::args::{AudioFormat, Container, Preset};
use crate::probe::ProbeInfo;

const STANDARD_HEIGHTS: [u32; 6] = [2160, 1440, 1080, 720, 480, 360];

/// Derive user-selectable download presets from probed metadata.
///
/// Always includes Best Video (MP4/MKV), matching standard resolutions available on the source,
/// and Audio (MP3, M4A, Opus).
#[must_use]
pub fn presets_for(info: &ProbeInfo) -> Vec<Preset> {
    let mut out = vec![
        Preset::Video {
            max_height: None,
            container: Container::Mp4,
        },
        Preset::Video {
            max_height: None,
            container: Container::Mkv,
        },
    ];
    let max_avail = info.heights.iter().copied().max();
    for h in STANDARD_HEIGHTS {
        if max_avail.is_none_or(|m| m >= h) {
            out.push(Preset::Video {
                max_height: Some(h),
                container: Container::Mp4,
            });
        }
    }
    out.push(Preset::Audio {
        format: AudioFormat::Mp3,
    });
    out.push(Preset::Audio {
        format: AudioFormat::M4a,
    });
    out.push(Preset::Audio {
        format: AudioFormat::Opus,
    });
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn filters_resolutions_by_max_available_height_and_keeps_audio() {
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
            format: AudioFormat::Mp3,
        }));
        assert!(presets.contains(&Preset::Audio {
            format: AudioFormat::Opus,
        }));
    }
}
