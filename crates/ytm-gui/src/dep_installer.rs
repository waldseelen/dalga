//! Self-contained, pure-Rust portable dependency provisioning (`mpv`, `yt-dlp`, `ffmpeg`).
//!
//! Downloads official standalone Windows x86_64 binaries directly into Dalga's managed bin
//! folder and extracts `.7z` / `.zip` archives in-process via `sevenz-rust` and `zip` (zero
//! `winget`, zero `tar.exe`, zero `powershell.exe`, zero console flashes).

use std::fs::{self, File};
use std::io;
use std::path::{Path, PathBuf};
use std::time::Duration;

use sha2::{Digest, Sha256};

use crate::dep_check::{DepKind, parse_dep_version};
use crate::process_util::silent_std_command;

const INSTALL_USER_AGENT: &str = concat!(
    "dalga/",
    env!("CARGO_PKG_VERSION"),
    " (+https://github.com/waldseelen/dalga)"
);
const FFMPEG_ESSENTIALS_ZIP_URL: &str =
    "https://www.gyan.dev/ffmpeg/builds/ffmpeg-release-essentials.zip";
const DENO_WINDOWS_ZIP_URL: &str =
    "https://github.com/denoland/deno/releases/latest/download/deno-x86_64-pc-windows-msvc.zip";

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

/// Download, extract in-process, and verify a runtime dependency into `bin_dir`.
pub async fn install_dependency(kind: DepKind, bin_dir: &Path) -> Result<PathBuf, String> {
    fs::create_dir_all(bin_dir)
        .map_err(|e| format!("Failed to create {}: {e}", bin_dir.display()))?;
    let client = reqwest::Client::builder()
        .user_agent(INSTALL_USER_AGENT)
        .timeout(Duration::from_secs(240))
        .build()
        .map_err(|e| format!("HTTP client error: {e}"))?;

    tracing::info!(tool = kind.binary_name(), dest = %bin_dir.display(), "Starting dependency install");
    let installed = match kind {
        DepKind::YtDlp => install_ytdlp(&client, bin_dir).await?,
        DepKind::Mpv => install_mpv(&client, bin_dir).await?,
        DepKind::Ffmpeg => install_ffmpeg(&client, bin_dir).await?,
        DepKind::Deno => install_deno(&client, bin_dir).await?,
        DepKind::Aria2c => return Err("aria2c is optional; install it from System Check.".into()),
    };
    verify_installed_binary(kind, &installed)?;
    Ok(installed)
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
    if cfg!(windows) && !bytes.starts_with(b"MZ") {
        return Err(format!(
            "Downloaded {asset} is not a valid Windows PE binary"
        ));
    }

    let dest = bin_dir.join(asset);
    let tmp = bin_dir.join(format!("{asset}.part"));
    fs::write(&tmp, &bytes).map_err(|e| format!("Write failed: {e}"))?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = fs::set_permissions(&tmp, fs::Permissions::from_mode(0o755));
    }
    fs::rename(&tmp, &dest).map_err(|e| format!("Atomic rename failed: {e}"))?;
    tracing::info!(path = %dest.display(), "Installed yt-dlp");
    Ok(dest)
}

fn is_baseline_mpv_archive(name: &str) -> bool {
    let lower = name.to_ascii_lowercase();
    lower.starts_with("mpv-x86_64-")
        && !lower.contains("-v3-")
        && !lower.contains("dev")
        && !lower.contains("debug")
        && (lower.ends_with(".7z") || lower.ends_with(".zip"))
}

async fn install_mpv(client: &reqwest::Client, bin_dir: &Path) -> Result<PathBuf, String> {
    if !cfg!(windows) {
        return Err(
            "On Linux, install mpv with your system package manager (e.g. sudo pacman -S mpv or sudo apt install mpv)."
                .to_string(),
        );
    }
    let url = match find_github_asset_url(
        client,
        "https://api.github.com/repos/shinchiro/mpv-winbuild-cmake/releases/latest",
        is_baseline_mpv_archive,
    )
    .await
    {
        Ok(u) => u,
        Err(primary_err) => {
            tracing::warn!(err = %primary_err, "Primary mpv release lookup failed; trying fallback");
            find_github_asset_url(
                client,
                "https://api.github.com/repos/zhongfly/mpv-winbuild/releases/latest",
                is_baseline_mpv_archive,
            )
            .await?
        }
    };
    download_and_extract_in_process(client, &url, bin_dir, &["mpv.exe"]).await
}

async fn install_ffmpeg(client: &reqwest::Client, bin_dir: &Path) -> Result<PathBuf, String> {
    if !cfg!(windows) {
        return Err(
            "On Linux, install ffmpeg with your system package manager (e.g. sudo pacman -S ffmpeg or sudo apt install ffmpeg)."
                .to_string(),
        );
    }
    download_and_extract_in_process(
        client,
        FFMPEG_ESSENTIALS_ZIP_URL,
        bin_dir,
        &["ffmpeg.exe", "ffprobe.exe"],
    )
    .await
}

async fn install_deno(client: &reqwest::Client, bin_dir: &Path) -> Result<PathBuf, String> {
    if !cfg!(windows) {
        return Err(
            "On Linux, install deno with your package manager (e.g. sudo pacman -S deno)."
                .to_string(),
        );
    }
    download_and_extract_in_process(client, DENO_WINDOWS_ZIP_URL, bin_dir, &["deno.exe"]).await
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

async fn download_and_extract_in_process(
    client: &reqwest::Client,
    url: &str,
    bin_dir: &Path,
    expected_exes: &[&str],
) -> Result<PathBuf, String> {
    tracing::info!(url, "Downloading dependency archive");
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

    let is_7z = url.to_ascii_lowercase().ends_with(".7z");
    let bin_dir = bin_dir.to_path_buf();
    let targets: Vec<String> = expected_exes.iter().map(|s| (*s).to_string()).collect();

    tokio::task::spawn_blocking(move || extract_archive_blocking(&bytes, is_7z, &bin_dir, &targets))
        .await
        .map_err(|e| format!("Extraction task failed: {e}"))?
}

fn extract_archive_blocking(
    bytes: &[u8],
    is_7z: bool,
    bin_dir: &Path,
    targets: &[String],
) -> Result<PathBuf, String> {
    let tmp_dir = tempfile::tempdir().map_err(|e| format!("Temp dir error: {e}"))?;
    let extract_dir = tmp_dir.path().join("extracted");
    fs::create_dir_all(&extract_dir).map_err(|e| format!("Create extract dir failed: {e}"))?;

    if is_7z {
        let archive_path = tmp_dir.path().join("archive.7z");
        fs::write(&archive_path, bytes).map_err(|e| format!("Write .7z failed: {e}"))?;
        sevenz_rust::decompress_file(&archive_path, &extract_dir)
            .map_err(|e| format!("7z extraction failed: {e}"))?;
    } else {
        let cursor = io::Cursor::new(bytes);
        let mut archive =
            zip::ZipArchive::new(cursor).map_err(|e| format!("ZIP open failed: {e}"))?;
        for i in 0..archive.len() {
            let mut entry = archive
                .by_index(i)
                .map_err(|e| format!("ZIP entry error: {e}"))?;
            let Some(enclosed) = entry.enclosed_name() else {
                continue;
            };
            let out_path = extract_dir.join(enclosed);
            if entry.is_dir() {
                let _ = fs::create_dir_all(&out_path);
            } else {
                if let Some(parent) = out_path.parent() {
                    let _ = fs::create_dir_all(parent);
                }
                let mut out_file =
                    File::create(&out_path).map_err(|e| format!("Create extracted file: {e}"))?;
                io::copy(&mut entry, &mut out_file)
                    .map_err(|e| format!("Copy extracted file: {e}"))?;
            }
        }
    }

    let mut primary_dest: Option<PathBuf> = None;
    for target in targets {
        let Some(found) = find_file_recursive(&extract_dir, target) else {
            if primary_dest.is_none() {
                return Err(format!("{target} not found inside downloaded archive"));
            }
            continue;
        };
        let dest = bin_dir.join(target);
        fs::copy(&found, &dest).map_err(|e| format!("Failed to copy {target}: {e}"))?;
        if primary_dest.is_none() {
            copy_sibling_dlls(&found, bin_dir);
            primary_dest = Some(dest);
        }
    }
    primary_dest.ok_or_else(|| "No expected executable found in archive".to_string())
}

fn copy_sibling_dlls(found_exe: &Path, bin_dir: &Path) {
    if let Some(parent) = found_exe.parent()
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
}

fn verify_installed_binary(kind: DepKind, exe_path: &Path) -> Result<(), String> {
    let flag = match kind {
        DepKind::Ffmpeg => "-version",
        DepKind::Mpv | DepKind::YtDlp | DepKind::Deno | DepKind::Aria2c => "--version",
    };
    let out = silent_std_command(exe_path)
        .arg(flag)
        .output()
        .map_err(|e| format!("Failed to verify {}: {e}", exe_path.display()))?;
    let stdout = String::from_utf8_lossy(&out.stdout);
    let version = parse_dep_version(kind, &stdout);
    tracing::info!(
        tool = kind.binary_name(),
        path = %exe_path.display(),
        version = ?version,
        ok = out.status.success(),
        "Verified installed dependency"
    );
    if !out.status.success() {
        return Err(format!(
            "{} verification exited with {}",
            kind.binary_name(),
            out.status
        ));
    }
    Ok(())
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

    #[test]
    fn mpv_archive_selector_picks_baseline_x86_64_only() {
        assert!(is_baseline_mpv_archive("mpv-x86_64-20260101-git-abc.7z"));
        assert!(!is_baseline_mpv_archive(
            "mpv-x86_64-v3-20260101-git-abc.7z"
        ));
        assert!(!is_baseline_mpv_archive("mpv-dev-x86_64-20260101.7z"));
    }
}
