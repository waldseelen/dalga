//! `dalga-cli dl` command handler (dry-run by default; `--execute` runs `ytm_media::run_download`).

use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::AtomicBool;

use anyhow::Result;
use ytm_media::{AudioFormat, Container, DownloadSpec, Preset, build_download_args, run_download};

use crate::cli::{CliMediaFormat, DlArgs};

/// Convert CLI download arguments into a typed [`DownloadSpec`].
#[must_use]
pub fn dl_args_to_spec(args: &DlArgs) -> DownloadSpec {
    let preset = match args.format {
        CliMediaFormat::Mp4 => Preset::Video {
            max_height: args.height,
            container: Container::Mp4,
        },
        CliMediaFormat::Webm => Preset::Video {
            max_height: args.height,
            container: Container::Webm,
        },
        CliMediaFormat::Mkv => Preset::Video {
            max_height: args.height,
            container: Container::Mkv,
        },
        CliMediaFormat::Mov => Preset::Video {
            max_height: args.height,
            container: Container::Mov,
        },
        CliMediaFormat::Flac => Preset::Audio {
            format: AudioFormat::Flac,
        },
        CliMediaFormat::Wav => Preset::Audio {
            format: AudioFormat::Wav,
        },
        CliMediaFormat::Mp3 => Preset::Audio {
            format: AudioFormat::Mp3,
        },
        CliMediaFormat::M4a => Preset::Audio {
            format: AudioFormat::M4a,
        },
        CliMediaFormat::Opus => Preset::Audio {
            format: AudioFormat::Opus,
        },
        CliMediaFormat::Aac => Preset::Audio {
            format: AudioFormat::Aac,
        },
        CliMediaFormat::Vorbis => Preset::Audio {
            format: AudioFormat::Vorbis,
        },
    };
    let out_dir = args
        .out
        .clone()
        .unwrap_or_else(|| std::env::current_dir().unwrap_or_else(|_| PathBuf::from(".")));
    DownloadSpec {
        url: args.url.clone(),
        out_dir,
        preset,
        embed_metadata: true,
        archive: None,
        no_playlist: !args.playlist,
    }
}

/// Execute `dalga-cli dl` (prints typed `yt-dlp` command in dry-run mode unless `--execute`).
pub async fn run_dl_command(args: &DlArgs) -> Result<()> {
    let spec = dl_args_to_spec(args);
    let yt_dlp = PathBuf::from(if cfg!(windows) {
        "yt-dlp.exe"
    } else {
        "yt-dlp"
    });
    let ffmpeg = PathBuf::from(if cfg!(windows) {
        "ffmpeg.exe"
    } else {
        "ffmpeg"
    });
    let argv = build_download_args(&spec, &ffmpeg);
    if !args.execute {
        println!("[DRY-RUN] yt-dlp args (pass --execute to download):");
        println!("  {} {}", yt_dlp.display(), argv.join(" "));
        return Ok(());
    }
    let cancel = Arc::new(AtomicBool::new(false));
    let saved = run_download(&yt_dlp, &ffmpeg, &spec, cancel, |p| {
        if let Some(pct) = ytm_media::percent(&p) {
            eprintln!("{} {:.1}%", p.status, pct * 100.0);
        }
    })
    .await?;
    println!("Downloaded: {}", saved.display());
    Ok(())
}
