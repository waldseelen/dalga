use std::collections::{HashMap, HashSet, VecDeque};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::mpsc::{self, Receiver};
use std::time::{Duration, Instant, SystemTime};

use directories::ProjectDirs;
use eframe::egui::{self, Color32, ColorImage, TextureHandle, TextureOptions};
use sha2::{Digest, Sha256};
use tokio::sync::{Semaphore, mpsc as tokio_mpsc};
use ytm_store::AppPaths;

use crate::artwork_hires::{
    decode_image_with_max_dim, read_local_cover, upgrade_artwork_url_hires,
};

const MAX_CACHED_TEXTURES: usize = 160;
const MAX_IN_FLIGHT: usize = 48;
const MAX_CONCURRENT_DOWNLOADS: usize = 6;
const MAX_DISK_CACHE_BYTES: u64 = 50 * 1024 * 1024;
const FAILED_RETRY_TTL: Duration = Duration::from_secs(60);
const THUMB_MAX_DIM: u32 = 256;
const HIRES_MAX_DIM: u32 = 800;
/// Texture budget; an 800 px image alone is ~2.5 MB.
const MAX_TEXTURE_BYTES: usize = 128 * 1024 * 1024;
/// Marks a card-size texture so it does not collide with the full-size one of the same URL.
const CARD_KEY_SUFFIX: &str = "#card";

enum ArtMsg {
    Ready {
        url: String,
        image: ColorImage,
        accent: Option<Color32>,
    },
    Failed {
        url: String,
    },
}

/// Asynchronous thumbnail loader (HTTP and local covers) + bounded disk & GPU texture LRU cache.
pub struct ArtworkCache {
    req_tx: tokio_mpsc::UnboundedSender<(String, u32)>,
    res_rx: Receiver<ArtMsg>,
    textures: HashMap<String, TextureHandle>,
    accents: HashMap<String, Option<Color32>>,
    lru: VecDeque<String>,
    in_flight: HashSet<String>,
    failed: HashMap<String, Instant>,
}

impl ArtworkCache {
    #[must_use]
    pub fn new(ctx: Option<egui::Context>) -> Self {
        // Where the library scan writes embedded covers (`worker_local`).
        let covers = AppPaths::from_project_dirs().ok();
        Self::with_covers_dir(ctx, covers.map(|p| p.data_dir().join("artwork")))
    }

    fn with_covers_dir(ctx: Option<egui::Context>, covers_dir: Option<PathBuf>) -> Self {
        let cache_dir = resolve_artwork_cache_dir();
        let (req_tx, mut req_rx) = tokio_mpsc::unbounded_channel::<(String, u32)>();
        let (res_tx, res_rx) = mpsc::channel::<ArtMsg>();

        std::thread::spawn(move || {
            let Ok(rt) = tokio::runtime::Builder::new_current_thread()
                .max_blocking_threads(4)
                .enable_all()
                .build()
            else {
                return;
            };
            rt.block_on(async move {
                let Ok(client) = reqwest::Client::builder()
                    .timeout(Duration::from_secs(10))
                    .build()
                else {
                    return;
                };
                let semaphore = Arc::new(Semaphore::new(MAX_CONCURRENT_DOWNLOADS));
                while let Some((url, max_dim)) = req_rx.recv().await {
                    let downloads = Arc::clone(&semaphore);
                    let client = client.clone();
                    let res_tx = res_tx.clone();
                    let ctx = ctx.clone();
                    let cache_dir = cache_dir.clone();
                    let covers_dir = covers_dir.clone();
                    tokio::spawn(async move {
                        let msg = match fetch_cached_or_remote(
                            &client, &downloads, cache_dir, covers_dir, &url, max_dim,
                        )
                        .await
                        {
                            Some((image, accent)) => ArtMsg::Ready { url, image, accent },
                            None => ArtMsg::Failed { url },
                        };
                        if res_tx.send(msg).is_ok()
                            && let Some(c) = &ctx
                        {
                            c.request_repaint();
                        }
                    });
                }
            });
        });

        Self {
            req_tx,
            res_rx,
            textures: HashMap::new(),
            accents: HashMap::new(),
            lru: VecDeque::new(),
            in_flight: HashSet::new(),
            failed: HashMap::new(),
        }
    }

    /// A cache that never fetches: no thread, no network (used by the frame benchmarks).
    #[must_use]
    pub(crate) fn offline() -> Self {
        Self {
            req_tx: tokio_mpsc::unbounded_channel().0,
            res_rx: mpsc::channel().1,
            textures: HashMap::new(),
            accents: HashMap::new(),
            lru: VecDeque::new(),
            in_flight: HashSet::new(),
            failed: HashMap::new(),
        }
    }

    /// Drain newly decoded images into GPU textures without blocking.
    pub fn poll(&mut self, ctx: &egui::Context) {
        while let Ok(msg) = self.res_rx.try_recv() {
            match msg {
                ArtMsg::Ready { url, image, accent } => {
                    self.in_flight.remove(&url);
                    self.failed.remove(&url);
                    let tex = ctx.load_texture(url.clone(), image, TextureOptions::LINEAR);
                    self.accents.insert(url.clone(), accent);
                    self.insert_lru(url, tex);
                }
                ArtMsg::Failed { url } => {
                    self.in_flight.remove(&url);
                    self.failed.insert(url, Instant::now());
                }
            }
        }
    }

    /// Return the precomputed off-thread dominant accent color for `url`, if available.
    #[must_use]
    pub fn accent_for(&self, url: &str) -> Option<Color32> {
        self.accents.get(url).copied().flatten()
    }

    /// Return a texture already in GPU memory without touching disk or queueing network work.
    #[must_use]
    pub fn cached_texture_for(&self, url: &str) -> Option<&TextureHandle> {
        self.textures.get(url)
    }

    /// Return cached texture for `url` or queue async download if unseen or past retry TTL.
    pub fn texture_for(&mut self, ctx: &egui::Context, url: &str) -> Option<&TextureHandle> {
        self.texture_for_dim(ctx, url, THUMB_MAX_DIM)
    }

    /// Return high-resolution texture (`<= 800px`) for Lightbox / hero headers, falling back to cached thumbnail while loading.
    pub fn texture_for_hires(&mut self, ctx: &egui::Context, url: &str) -> Option<&TextureHandle> {
        let hires = upgrade_artwork_url_hires(url);
        self.poll(ctx);
        if self.textures.contains_key(&hires) {
            self.touch_lru(&hires);
            return self.textures.get(&hires);
        }
        self.queue_fetch(&hires, HIRES_MAX_DIM);
        if self.textures.contains_key(url) {
            self.touch_lru(url);
            return self.textures.get(url);
        }
        None
    }

    /// Sharp art for shelf cards (~126 pt): the large source image decoded at thumbnail size. An
    /// 800 px texture per card cost about ten times the memory and upload for no visible gain.
    pub fn texture_for_card(&mut self, ctx: &egui::Context, url: &str) -> Option<&TextureHandle> {
        let key = format!("{}{CARD_KEY_SUFFIX}", upgrade_artwork_url_hires(url));
        self.texture_for_dim(ctx, &key, THUMB_MAX_DIM)
    }

    fn texture_for_dim(
        &mut self,
        ctx: &egui::Context,
        url: &str,
        max_dim: u32,
    ) -> Option<&TextureHandle> {
        self.poll(ctx);
        if self.textures.contains_key(url) {
            self.touch_lru(url);
            return self.textures.get(url);
        }
        self.queue_fetch(url, max_dim);
        None
    }

    fn queue_fetch(&mut self, url: &str, max_dim: u32) {
        if !self.in_flight.contains(url)
            && !is_failure_cached(&mut self.failed, url, Instant::now(), FAILED_RETRY_TTL)
            && self.in_flight.len() < MAX_IN_FLIGHT
        {
            self.in_flight.insert(url.to_string());
            let _ = self.req_tx.send((url.to_string(), max_dim));
        }
    }

    fn insert_lru(&mut self, url: String, tex: TextureHandle) {
        if !self.textures.contains_key(&url) {
            while self.lru.len() >= MAX_CACHED_TEXTURES
                || (!self.lru.is_empty()
                    && self.texture_bytes() + tex.byte_size() > MAX_TEXTURE_BYTES)
            {
                if let Some(oldest) = self.lru.pop_front() {
                    self.textures.remove(&oldest);
                    self.accents.remove(&oldest);
                }
            }
            self.lru.push_back(url.clone());
        } else {
            self.touch_lru(&url);
        }
        self.textures.insert(url, tex);
    }

    fn texture_bytes(&self) -> usize {
        self.textures.values().map(TextureHandle::byte_size).sum()
    }

    fn touch_lru(&mut self, url: &str) {
        if let Some(pos) = self.lru.iter().position(|k| k == url) {
            let item = self.lru.remove(pos).expect("valid idx");
            self.lru.push_back(item);
        }
    }
}

fn is_failure_cached(
    failed: &mut HashMap<String, Instant>,
    url: &str,
    now: Instant,
    ttl: Duration,
) -> bool {
    if let Some(&failed_at) = failed.get(url) {
        if now.saturating_duration_since(failed_at) < ttl {
            return true;
        }
        failed.remove(url);
    }
    false
}

pub(crate) fn resolve_artwork_cache_dir() -> Option<PathBuf> {
    // A scratch profile keeps its downloads too, so demo and test runs never touch the real one.
    let base = std::env::var_os("DALGA_DATA_ROOT")
        .filter(|v| !v.is_empty())
        .map(|root| PathBuf::from(root).join("cache"))
        .or_else(|| {
            ProjectDirs::from("io", "dalga", "dalga").map(|dirs| dirs.cache_dir().to_path_buf())
        })
        .unwrap_or_else(|| std::env::temp_dir().join("dalga-cache"));
    let dir = base.join("artwork");
    fs::create_dir_all(&dir).ok()?;
    Some(dir)
}

fn disk_cache_path(cache_dir: &Path, url: &str) -> PathBuf {
    let hex = hex::encode(Sha256::digest(url.as_bytes()));
    cache_dir.join(format!("{hex}.img"))
}

fn read_disk_cache(
    cache_dir: &Path,
    url: &str,
    max_dim: u32,
) -> Option<(ColorImage, Option<Color32>)> {
    let path = disk_cache_path(cache_dir, url);
    let bytes = fs::read(&path).ok()?;
    let decoded = decode_image_with_max_dim(&bytes, max_dim)?;
    if let Ok(file) = fs::OpenOptions::new().write(true).open(&path) {
        let _ = file.set_modified(SystemTime::now());
    }
    Some(decoded)
}

fn write_disk_cache(cache_dir: &Path, url: &str, bytes: &[u8], max_bytes: u64) {
    if fs::create_dir_all(cache_dir).is_err() {
        return;
    }
    let path = disk_cache_path(cache_dir, url);
    let tmp = cache_dir.join(format!(
        ".{}.tmp",
        path.file_name().and_then(|n| n.to_str()).unwrap_or("art")
    ));
    if fs::write(&tmp, bytes).is_ok() {
        let _ = fs::rename(&tmp, &path);
        evict_disk_lru(cache_dir, max_bytes);
    }
}

fn evict_disk_lru(cache_dir: &Path, max_bytes: u64) {
    let Ok(entries) = fs::read_dir(cache_dir) else {
        return;
    };
    let mut files: Vec<(PathBuf, u64, SystemTime)> = Vec::new();
    let mut total = 0u64;
    for entry in entries.flatten() {
        let path = entry.path();
        if !path.is_file() {
            continue;
        }
        if let Ok(meta) = entry.metadata() {
            let len = meta.len();
            let modified = meta.modified().unwrap_or(SystemTime::UNIX_EPOCH);
            total = total.saturating_add(len);
            files.push((path, len, modified));
        }
    }
    if total <= max_bytes {
        return;
    }
    files.sort_by_key(|(_, _, mtime)| *mtime);
    for (path, len, _) in files {
        if total <= max_bytes {
            break;
        }
        if fs::remove_file(&path).is_ok() {
            total = total.saturating_sub(len);
        }
    }
}

async fn fetch_cached_or_remote(
    client: &reqwest::Client,
    downloads: &Semaphore,
    cache_dir: Option<PathBuf>,
    covers_dir: Option<PathBuf>,
    key: &str,
    max_dim: u32,
) -> Option<(ColorImage, Option<Color32>)> {
    let url = key.strip_suffix(CARD_KEY_SUFFIX).unwrap_or(key);
    // Only files directly in our covers folder are read, so a remote artwork "URL" can never
    // name another local or network file.
    if covers_dir.is_some_and(|dir| Path::new(url).parent() == Some(dir.as_path())) {
        let path = PathBuf::from(url);
        return tokio::task::spawn_blocking(move || read_local_cover(&path, max_dim))
            .await
            .ok()?;
    }
    if let Some(dir) = cache_dir.clone() {
        let u = url.to_string();
        if let Ok(Some(img)) =
            tokio::task::spawn_blocking(move || read_disk_cache(&dir, &u, max_dim)).await
        {
            return Some(img);
        }
    }
    // Only downloads wait for a slot: art already on disk must not queue behind a slow server.
    let _permit = downloads.acquire().await.ok()?;
    let resp = client
        .get(url)
        .header(reqwest::header::ACCEPT, "image/jpeg,image/png,*/*;q=0.8")
        .send()
        .await
        .ok()?;
    if !resp.status().is_success() {
        return None;
    }
    let bytes = resp.bytes().await.ok()?;
    let raw = bytes.to_vec();
    let u = url.to_string();
    let decoded = tokio::task::spawn_blocking(move || {
        let decoded = decode_image_with_max_dim(&raw, max_dim)?;
        if let Some(dir) = cache_dir {
            write_disk_cache(&dir, &u, &raw, MAX_DISK_CACHE_BYTES);
        }
        Some(decoded)
    })
    .await
    .ok()??;
    Some(decoded)
}

#[cfg(test)]
pub(crate) fn decode_image_bytes(bytes: &[u8]) -> Option<ColorImage> {
    decode_image_with_max_dim(bytes, THUMB_MAX_DIM).map(|(img, _)| img)
}

#[cfg(test)]
#[path = "artwork_tests.rs"]
mod tests;
