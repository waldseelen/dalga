use std::fs;
use std::path::{Path, PathBuf};
use std::time::Duration;

use sha2::{Digest, Sha256};

use crate::dep_check::DepKind;

const INSTALL_USER_AGENT: &str = concat!(
    "Dalga/",
    env!("CARGO_PKG_VERSION"),
    " (+https://github.com/waldseelen/dalga)"
);

/// Pure parser for `SHA2-256SUMS` files (`<hex>  <filename>`).
#[must_use]
pub fn extract_expected_sha256(sums_text: &str, filename: &str) -> Option<String> {
    for line in sums_text.lines() {
        let mut parts = line.split_whitespace();
        let hash = parts.next()?;
        let name = parts.next()?;
        let clean_name = name.trim_start_matches('*');
        if clean_name == filename && hash.len() == 64 && hash.chars().all(|c| c.is_ascii_hexdigit())
        {
            return Some(hash.to_ascii_lowercase());
        }
    }
    None
}

/// Download and install a runtime dependency from its official GitHub Release into `bin_dir` (`<data_dir>/bin`).
pub async fn install_dependency(kind: DepKind, bin_dir: &Path) -> Result<PathBuf, String> {
    fs::create_dir_all(bin_dir)
        .map_err(|e| format!("Failed to create {}: {e}", bin_dir.display()))?;
    let client = reqwest::Client::builder()
        .user_agent(INSTALL_USER_AGENT)
        .timeout(Duration::from_secs(180))
        .build()
        .map_err(|e| format!("HTTP client error: {e}"))?;

    match kind {
        DepKind::YtDlp => install_ytdlp(&client, bin_dir).await,
        DepKind::Mpv => install_mpv(&client, bin_dir).await,
        DepKind::Ffmpeg => install_ffmpeg(&client, bin_dir).await,
    }
}

async fn install_ytdlp(client: &reqwest::Client, bin_dir: &Path) -> Result<PathBuf, String> {
    let asset = if cfg!(windows) {
        "yt-dlp.exe"
    } else {
        "yt-dlp"
    };
    let base = "https://github.com/yt-dlp/yt-dlp/releases/latest/download";
    let sums_text = client
        .get(format!("{base}/SHA2-256SUMS"))
        .send()
        .await
        .map_err(|e| format!("Failed to fetch yt-dlp SHA2-256SUMS: {e}"))?
        .error_for_status()
        .map_err(|e| format!("yt-dlp SHA2-256SUMS HTTP error: {e}"))?
        .text()
        .await
        .map_err(|e| format!("Failed to read SHA2-256SUMS: {e}"))?;
    let expected = extract_expected_sha256(&sums_text, asset)
        .ok_or_else(|| format!("SHA-256 entry for {asset} not found in official SHA2-256SUMS"))?;

    let bytes = client
        .get(format!("{base}/{asset}"))
        .send()
        .await
        .map_err(|e| format!("Failed to download {asset}: {e}"))?
        .error_for_status()
        .map_err(|e| format!("{asset} HTTP error: {e}"))?
        .bytes()
        .await
        .map_err(|e| format!("Failed to read {asset} bytes: {e}"))?;

    let actual = hex::encode(Sha256::digest(&bytes));
    if actual != expected {
        return Err(format!(
            "SHA-256 mismatch for {asset} (expected {expected}, got {actual})"
        ));
    }

    let dest = bin_dir.join(asset);
    let tmp = bin_dir.join(format!(".{asset}.tmp"));
    fs::write(&tmp, &bytes).map_err(|e| format!("Write failed: {e}"))?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = fs::set_permissions(&tmp, fs::Permissions::from_mode(0o755));
    }
    fs::rename(&tmp, &dest).map_err(|e| format!("Atomic rename failed: {e}"))?;
    Ok(dest)
}

async fn install_mpv(client: &reqwest::Client, bin_dir: &Path) -> Result<PathBuf, String> {
    if !cfg!(windows) {
        return Err(
            "On Linux, install mpv with your system package manager (e.g. sudo pacman -S mpv or sudo apt install mpv)."
                .to_string(),
        );
    }
    let url = find_github_asset_url(
        client,
        "https://api.github.com/repos/zhongfly/mpv-winbuild/releases/latest",
        |name| {
            let lower = name.to_ascii_lowercase();
            lower.starts_with("mpv-x86_64-") && (lower.ends_with(".zip") || lower.ends_with(".7z"))
        },
    )
    .await?;
    download_and_extract_windows_archive(client, &url, bin_dir, "mpv.exe").await
}

async fn install_ffmpeg(client: &reqwest::Client, bin_dir: &Path) -> Result<PathBuf, String> {
    if !cfg!(windows) {
        return Err(
            "On Linux, install ffmpeg with your system package manager (e.g. sudo pacman -S ffmpeg or sudo apt install ffmpeg)."
                .to_string(),
        );
    }
    let url = find_github_asset_url(
        client,
        "https://api.github.com/repos/BtbN/FFmpeg-Builds/releases/latest",
        |name| {
            let lower = name.to_ascii_lowercase();
            lower.contains("win64-gpl") && lower.ends_with(".zip") && !lower.contains("shared")
        },
    )
    .await?;
    download_and_extract_windows_archive(client, &url, bin_dir, "ffmpeg.exe").await
}

async fn find_github_asset_url<F>(
    client: &reqwest::Client,
    api_url: &str,
    predicate: F,
) -> Result<String, String>
where
    F: Fn(&str) -> bool,
{
    let val: serde_json::Value = client
        .get(api_url)
        .header(reqwest::header::ACCEPT, "application/vnd.github+json")
        .send()
        .await
        .map_err(|e| format!("GitHub release lookup failed: {e}"))?
        .error_for_status()
        .map_err(|e| format!("GitHub API HTTP error: {e}"))?
        .json()
        .await
        .map_err(|e| format!("GitHub API parse error: {e}"))?;
    let assets = val
        .get("assets")
        .and_then(serde_json::Value::as_array)
        .ok_or_else(|| "Release contains no assets".to_string())?;
    for a in assets {
        if let (Some(name), Some(url)) = (
            a.get("name").and_then(serde_json::Value::as_str),
            a.get("browser_download_url")
                .and_then(serde_json::Value::as_str),
        ) && predicate(name)
        {
            return Ok(url.to_string());
        }
    }
    Err("Matching Windows release archive not found".to_string())
}

async fn download_and_extract_windows_archive(
    client: &reqwest::Client,
    url: &str,
    bin_dir: &Path,
    expected_exe: &str,
) -> Result<PathBuf, String> {
    let bytes = client
        .get(url)
        .send()
        .await
        .map_err(|e| format!("Download failed: {e}"))?
        .error_for_status()
        .map_err(|e| format!("Download HTTP error: {e}"))?
        .bytes()
        .await
        .map_err(|e| format!("Read failed: {e}"))?;

    let tmp_dir = tempfile::tempdir().map_err(|e| format!("Temp dir error: {e}"))?;
    let archive_name = url.rsplit('/').next().unwrap_or("archive.zip");
    let archive_path = tmp_dir.path().join(archive_name);
    fs::write(&archive_path, &bytes).map_err(|e| format!("Write archive failed: {e}"))?;

    // Windows 10/11 ships bsdtar (`tar.exe`) which extracts both `.zip` and `.7z` natively.
    let status = std::process::Command::new("tar")
        .arg("-xf")
        .arg(&archive_path)
        .arg("-C")
        .arg(tmp_dir.path())
        .status()
        .map_err(|e| format!("Failed to extract archive via tar: {e}"))?;
    if !status.success() {
        return Err(format!("tar extraction exited with status {status}"));
    }

    let found = find_file_recursive(tmp_dir.path(), expected_exe)
        .ok_or_else(|| format!("{expected_exe} not found inside downloaded archive"))?;
    let dest = bin_dir.join(expected_exe);
    fs::copy(&found, &dest).map_err(|e| format!("Failed to copy {expected_exe}: {e}"))?;
    // Copy sibling DLLs if present (e.g. mpv runtime DLLs).
    if let Some(parent) = found.parent()
        && let Ok(entries) = fs::read_dir(parent)
    {
        for entry in entries.flatten() {
            let p = entry.path();
            if p.extension()
                .and_then(|e| e.to_str())
                .is_some_and(|e| e.eq_ignore_ascii_case("dll"))
                && let Some(name) = p.file_name()
            {
                let _ = fs::copy(&p, bin_dir.join(name));
            }
        }
    }
    Ok(dest)
}

fn find_file_recursive(dir: &Path, target_name: &str) -> Option<PathBuf> {
    for entry in fs::read_dir(dir).ok()?.flatten() {
        let p = entry.path();
        if p.is_file()
            && p.file_name()
                .and_then(|n| n.to_str())
                .is_some_and(|n| n.eq_ignore_ascii_case(target_name))
        {
            return Some(p);
        }
        if p.is_dir()
            && let Some(hit) = find_file_recursive(&p, target_name)
        {
            return Some(hit);
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn extracts_sha256_from_official_ytdlp_manifest() {
        let manifest = "\
e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855  yt-dlp
0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef  *yt-dlp.exe
";
        assert_eq!(
            extract_expected_sha256(manifest, "yt-dlp").as_deref(),
            Some("e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855")
        );
        assert_eq!(
            extract_expected_sha256(manifest, "yt-dlp.exe").as_deref(),
            Some("0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef")
        );
        assert_eq!(extract_expected_sha256(manifest, "missing.exe"), None);
    }
}
