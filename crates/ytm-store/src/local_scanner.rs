use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;

use lofty::prelude::{Accessor, AudioFile, ItemKey, TaggedFileExt};
use sha2::{Digest, Sha256};

/// Maximum embedded lyrics tag size read from a local audio file (1 MiB).
const MAX_EMBEDDED_LYRICS_BYTES: usize = 1024 * 1024;

use crate::local_library::LocalTrack;

#[must_use]
pub fn is_supported_audio_path(path: &Path) -> bool {
    let ext = path
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or_default()
        .to_ascii_lowercase();
    matches!(
        ext.as_str(),
        "mp3" | "flac" | "ogg" | "opus" | "m4a" | "aac" | "wav" | "aiff" | "wma"
    )
}

#[must_use]
pub fn is_supported_video_path(path: &Path) -> bool {
    let ext = path
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or_default()
        .to_ascii_lowercase();
    matches!(ext.as_str(), "mp4" | "mkv" | "webm" | "mov" | "avi")
}

/// Expand dropped files and directories into sorted, deduplicated playable media paths (Task 28.4).
#[must_use]
pub fn expand_drop_paths(inputs: &[PathBuf]) -> Vec<PathBuf> {
    let mut out = Vec::new();
    let mut seen = HashSet::new();
    for p in inputs {
        collect_media_paths(p, true, &mut seen, &mut out);
    }
    out.sort();
    out
}

pub(crate) fn collect_media_paths(
    path: &Path,
    include_video: bool,
    seen: &mut HashSet<PathBuf>,
    out: &mut Vec<PathBuf>,
) {
    if path.is_file() {
        let ok = is_supported_audio_path(path) || (include_video && is_supported_video_path(path));
        if ok && seen.insert(path.to_path_buf()) {
            out.push(path.to_path_buf());
        }
        return;
    }
    if path.is_dir()
        && let Ok(entries) = fs::read_dir(path)
    {
        for entry in entries.flatten() {
            collect_media_paths(&entry.path(), include_video, seen, out);
        }
    }
}

/// Read audio tags and extract optional embedded cover art into `artwork_cache_dir` (Task 28.1).
pub fn scan_audio_file(
    path: &Path,
    artwork_cache_dir: Option<&Path>,
) -> Result<LocalTrack, String> {
    let meta = fs::metadata(path).map_err(|e| format!("{}: {e}", path.display()))?;
    let mtime = meta
        .modified()
        .ok()
        .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
        .map_or(0, |d| d.as_secs() as i64);

    let tagged = lofty::read_from_path(path).map_err(|e| format!("{}: {e}", path.display()))?;
    let props = tagged.properties();
    let dur = props.duration().as_secs();
    let duration_sec = (dur > 0).then(|| u32::try_from(dur).unwrap_or(u32::MAX));

    let tag = tagged.primary_tag().or_else(|| tagged.first_tag());
    let fallback_title = path
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("Unknown Track")
        .to_string();
    let title = tag
        .and_then(|t| t.title())
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .unwrap_or(fallback_title);
    let artist = tag
        .and_then(|t| t.artist())
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "Unknown Artist".to_string());
    let album = tag
        .and_then(|t| t.album())
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "Unknown Album".to_string());
    let track_number = tag.and_then(|t| t.track());

    let cover_path = tag
        .and_then(|t| t.pictures().first())
        .and_then(|pic| write_embedded_cover(artwork_cache_dir?, pic.data()));

    Ok(LocalTrack {
        path: path.to_string_lossy().to_string(),
        mtime,
        title,
        artist,
        album,
        duration_sec,
        track_number,
        cover_path,
    })
}

fn write_embedded_cover(cache_dir: &Path, bytes: &[u8]) -> Option<String> {
    if bytes.is_empty() || fs::create_dir_all(cache_dir).is_err() {
        return None;
    }
    let hash = hex::encode(Sha256::digest(bytes));
    let dest = cache_dir.join(format!("local_{hash}.img"));
    if !dest.exists() {
        let tmp = cache_dir.join(format!(".local_{hash}.tmp"));
        if fs::write(&tmp, bytes).is_ok() {
            let _ = fs::rename(&tmp, &dest);
        }
    }
    Some(dest.to_string_lossy().to_string())
}

/// Read embedded lyrics (`ItemKey::Lyrics`: ID3 USLT, Vorbis LYRICS, MP4 `©lyr`, APE Lyrics)
/// from a local audio file using `lofty`. Returns `Ok(None)` when absent or empty.
pub fn read_embedded_lyrics(path: &Path) -> Result<Option<String>, String> {
    let tagged = lofty::read_from_path(path).map_err(|e| format!("{}: {e}", path.display()))?;
    let primary = tagged.primary_tag();
    let candidates = primary.into_iter().chain(tagged.tags());
    for tag in candidates {
        if let Some(raw) = tag.get_string(&ItemKey::Lyrics) {
            let trimmed = raw.trim();
            if trimmed.is_empty() {
                continue;
            }
            if raw.len() > MAX_EMBEDDED_LYRICS_BYTES {
                return Err(format!(
                    "{}: embedded lyrics tag is larger than 1 MiB",
                    path.display()
                ));
            }
            return Ok(Some(raw.to_string()));
        }
    }
    Ok(None)
}

/// Export a local playlist to M3U8 (Task 28.4).
#[must_use]
pub fn export_local_playlist_m3u8(paths: &[String], index: &[LocalTrack]) -> String {
    let by_path: HashMap<&str, &LocalTrack> = index.iter().map(|t| (t.path.as_str(), t)).collect();
    let mut out = String::from("#EXTM3U\n");
    for p in paths {
        if let Some(t) = by_path.get(p.as_str()) {
            let dur = t.duration_sec.map_or(-1_i64, i64::from);
            out.push_str(&format!("#EXTINF:{dur},{} - {}\n{p}\n", t.artist, t.title));
        } else {
            out.push_str(&format!("{p}\n"));
        }
    }
    out
}

/// Import local file paths from an M3U8 playlist (round-trips identically with `export_local_playlist_m3u8`).
#[must_use]
pub fn import_local_playlist_m3u8(raw: &str) -> Vec<String> {
    raw.lines()
        .map(str::trim)
        .filter(|l| !l.is_empty() && !l.starts_with('#'))
        .map(str::to_string)
        .collect()
}
