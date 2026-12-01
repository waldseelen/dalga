//! Typed `yt-dlp` argument builders (zero shell interpolation, `--` URL safety barrier).

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

/// Progress line prefix emitted by `--progress-template`.
pub const PROGRESS_PREFIX: &str = "DALGA_PROGRESS ";

/// Video container format for merged downloads.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Container {
    Mp4,
    Mkv,
    Webm,
    Mov,
}

impl Container {
    pub const ALL: [Self; 4] = [Self::Mp4, Self::Mkv, Self::Webm, Self::Mov];

    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Mp4 => "mp4",
            Self::Mkv => "mkv",
            Self::Webm => "webm",
            Self::Mov => "mov",
        }
    }

    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Mp4 => "MP4",
            Self::Mkv => "MKV",
            Self::Webm => "WEBM",
            Self::Mov => "MOV",
        }
    }
}

/// Extracted audio format.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum AudioFormat {
    Flac,
    Wav,
    Mp3,
    M4a,
    Opus,
    Aac,
    Vorbis,
}

impl AudioFormat {
    pub const ALL: [Self; 7] = [
        Self::Flac,
        Self::Wav,
        Self::Mp3,
        Self::M4a,
        Self::Opus,
        Self::Aac,
        Self::Vorbis,
    ];

    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Flac => "flac",
            Self::Wav => "wav",
            Self::Mp3 => "mp3",
            Self::M4a => "m4a",
            Self::Opus => "opus",
            Self::Aac => "aac",
            Self::Vorbis => "vorbis",
        }
    }

    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Flac => "FLAC (Lossless)",
            Self::Wav => "WAV (Lossless)",
            Self::Mp3 => "MP3",
            Self::M4a => "M4A",
            Self::Opus => "OPUS",
            Self::Aac => "AAC",
            Self::Vorbis => "OGG / Vorbis",
        }
    }

    #[must_use]
    pub const fn supports_thumbnail_embed(self) -> bool {
        matches!(self, Self::Mp3 | Self::M4a | Self::Flac)
    }
}

/// User-facing download format preset.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Preset {
    Video {
        max_height: Option<u32>,
        container: Container,
    },
    Audio {
        format: AudioFormat,
    },
}

impl Preset {
    #[must_use]
    pub fn label(self) -> String {
        match self {
            Self::Video {
                max_height: Some(h),
                container,
            } => format!("{h}p ({})", container.as_str().to_uppercase()),
            Self::Video {
                max_height: None,
                container,
            } => format!("Best ({})", container.as_str().to_uppercase()),
            Self::Audio { format } => format!("Audio ({})", format.as_str().to_uppercase()),
        }
    }
}

/// Full specification for a single download job.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DownloadSpec {
    pub url: String,
    pub out_dir: PathBuf,
    pub preset: Preset,
    #[serde(default = "default_true")]
    pub embed_metadata: bool,
    #[serde(default)]
    pub archive: Option<PathBuf>,
    #[serde(default = "default_true")]
    pub no_playlist: bool,
}

const fn default_true() -> bool {
    true
}

/// Build `yt-dlp` arguments for probing URL / playlist metadata without downloading.
#[must_use]
pub fn build_probe_args(url: &str) -> Vec<String> {
    vec![
        "--dump-single-json".into(),
        "--no-warnings".into(),
        "--flat-playlist".into(),
        "--".into(),
        url.to_string(),
    ]
}

/// Build typed `yt-dlp` CLI arguments for executing a download (with `--` URL barrier).
#[must_use]
pub fn build_download_args(spec: &DownloadSpec, ffmpeg: &Path) -> Vec<String> {
    let template = spec
        .out_dir
        .join("%(title).150B [%(id)s].%(ext)s")
        .to_string_lossy()
        .into_owned();
    let mut a = vec![
        "--no-warnings".into(),
        "--newline".into(),
        "--progress-template".into(),
        format!(
            "download:{PROGRESS_PREFIX}%(progress.status)s|%(progress.downloaded_bytes)s|%(progress.total_bytes)s|%(progress.total_bytes_estimate)s|%(progress.speed)s|%(progress.eta)s"
        ),
        "--print".into(),
        "after_move:filepath".into(),
        "--ffmpeg-location".into(),
        ffmpeg.display().to_string(),
        "-o".into(),
        template,
    ];
    match spec.preset {
        Preset::Video {
            max_height,
            container,
        } => {
            let fmt = match max_height {
                Some(h) => format!("bv*[height<={h}]+ba/b[height<={h}]"),
                None => "bv*+ba/b".to_string(),
            };
            a.push("-f".into());
            a.push(fmt);
            a.push("--merge-output-format".into());
            a.push(container.as_str().into());
            if spec.embed_metadata {
                a.push("--embed-metadata".into());
                if container != Container::Webm {
                    a.push("--embed-thumbnail".into());
                }
            }
        }
        Preset::Audio { format } => {
            a.push("-x".into());
            a.push("--audio-format".into());
            a.push(format.as_str().into());
            a.push("-f".into());
            a.push("bestaudio/best".into());
            if spec.embed_metadata {
                a.push("--embed-metadata".into());
                if format.supports_thumbnail_embed() {
                    a.push("--embed-thumbnail".into());
                }
            }
        }
    }
    if let Some(archive) = &spec.archive {
        a.push("--download-archive".into());
        a.push(archive.display().to_string());
    }
    if spec.no_playlist {
        a.push("--no-playlist".into());
    }
    a.push("--".into());
    a.push(spec.url.clone());
    a
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn builds_video_and_audio_args_with_double_dash_url_barrier() {
        let spec = DownloadSpec {
            url: "-leading-dash-id".into(),
            out_dir: PathBuf::from("/tmp/dl"),
            preset: Preset::Video {
                max_height: Some(1080),
                container: Container::Mp4,
            },
            embed_metadata: true,
            archive: Some(PathBuf::from("/tmp/archive.txt")),
            no_playlist: true,
        };
        let args = build_download_args(&spec, Path::new("/usr/bin/ffmpeg"));
        let sep_idx = args.iter().position(|x| x == "--").expect("separator");
        assert_eq!(args[sep_idx + 1], "-leading-dash-id");
        assert!(args.contains(&"bv*[height<=1080]+ba/b[height<=1080]".to_string()));
        assert!(args.contains(&"--merge-output-format".to_string()));
        assert!(args.contains(&"mp4".to_string()));
        assert!(args.contains(&"--download-archive".to_string()));

        let opus_spec = DownloadSpec {
            preset: Preset::Audio {
                format: AudioFormat::Opus,
            },
            ..spec
        };
        let opus_args = build_download_args(&opus_spec, Path::new("/usr/bin/ffmpeg"));
        assert!(opus_args.contains(&"--embed-metadata".to_string()));
        assert!(!opus_args.contains(&"--embed-thumbnail".to_string()));
    }
}
