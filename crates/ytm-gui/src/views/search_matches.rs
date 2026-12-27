//! Cached instant search matcher across Your library, Local files, and Radio (zero network).
//!
//! Recomputes matches only when the query or source fingerprints change so idle/repeated frames
//! perform zero full-library scans and zero heap allocations beyond one `Arc` clone.

use std::collections::{HashMap, HashSet};
use std::hash::{Hash, Hasher};
use std::sync::{Arc, Weak};

use ytm_core::{Playlist, PlaylistSummary, RadioStation, SearchFilter, Track};
use ytm_store::LocalTrack;

use crate::radio_state::RadioState;
use crate::sync_queue::SyncQueue;
use crate::text_match::contains_ignore_ascii_case;

/// Result caps keeping dropdown and page renders bounded even on huge libraries.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct MatchCaps {
    pub playlists: usize,
    pub library_tracks: usize,
    pub local_tracks: usize,
    pub local_albums: usize,
    pub local_artists: usize,
    pub radio: usize,
}

pub(crate) const DROPDOWN_CAPS: MatchCaps = MatchCaps {
    playlists: 3,
    library_tracks: 4,
    local_tracks: 4,
    local_albums: 0,
    local_artists: 0,
    radio: 3,
};

pub(crate) const PAGE_CAPS: MatchCaps = MatchCaps {
    playlists: 20,
    library_tracks: 50,
    local_tracks: 50,
    local_albums: 24,
    local_artists: 24,
    radio: 20,
};

/// Instant match snapshot shared across frames via `Arc`.
#[derive(Debug, Default)]
pub(crate) struct InstantMatches {
    pub library_playlists: Vec<PlaylistSummary>,
    /// `(source_playlist_id, track)` pairs deduplicated by `video_id`.
    pub library_tracks: Vec<(String, Track)>,
    /// Contiguous track slice matching `library_tracks` (avoids per-frame `Vec<Track>` clones).
    pub library_track_list: Arc<[Track]>,
    pub local_tracks: Vec<LocalTrack>,
    pub total_local_tracks: usize,
    /// `(album, artist, cover_path)` tuples.
    pub local_albums: Vec<(String, String, Option<String>)>,
    /// `(artist, cover_path)` tuples.
    pub local_artists: Vec<(String, Option<String>)>,
    pub radio_stations: Vec<RadioStation>,
}

impl InstantMatches {
    #[must_use]
    pub fn has_library_for(&self, filter: SearchFilter, uses_youtube: bool) -> bool {
        if !uses_youtube {
            return false;
        }
        match filter {
            SearchFilter::Top => {
                !self.library_playlists.is_empty() || !self.library_tracks.is_empty()
            }
            SearchFilter::Songs => !self.library_tracks.is_empty(),
            SearchFilter::CommunityPlaylists => !self.library_playlists.is_empty(),
            SearchFilter::Videos | SearchFilter::Albums | SearchFilter::Artists => false,
        }
    }

    #[must_use]
    pub fn has_local_for(&self, filter: SearchFilter) -> bool {
        match filter {
            SearchFilter::Top | SearchFilter::Songs => !self.local_tracks.is_empty(),
            SearchFilter::Albums => !self.local_albums.is_empty(),
            SearchFilter::Artists => !self.local_artists.is_empty(),
            SearchFilter::Videos | SearchFilter::CommunityPlaylists => false,
        }
    }

    #[must_use]
    pub fn has_radio_for(&self, filter: SearchFilter) -> bool {
        matches!(filter, SearchFilter::Top) && !self.radio_stations.is_empty()
    }

    #[must_use]
    pub fn is_empty_for(&self, filter: SearchFilter, uses_youtube: bool) -> bool {
        !self.has_library_for(filter, uses_youtube)
            && !self.has_local_for(filter)
            && !self.has_radio_for(filter)
    }
}

/// Borrowed inputs for computing or checking [`InstantMatchCache`].
pub(crate) struct MatchInputs<'a> {
    pub query: &'a str,
    pub playlists: &'a [PlaylistSummary],
    pub playlist_cache: &'a HashMap<String, Playlist>,
    pub sync_queue: &'a SyncQueue,
    pub local_tracks: &'a Arc<[LocalTrack]>,
    pub radio: &'a RadioState,
    pub caps: MatchCaps,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct CacheKey {
    library_sig: u64,
    cache_sig: u64,
    sync_rev: u64,
    radio_sig: u64,
    caps: MatchCaps,
}

/// Per-surface cache stored in `egui::Context` temp data; rebuilds only on query or data change.
#[derive(Debug, Clone, Default)]
struct CachedEntry {
    query: String,
    local_ptr: Option<Weak<[LocalTrack]>>,
    key: Option<CacheKey>,
    result: Arc<InstantMatches>,
}

pub(crate) fn cached_matches(
    ctx: &eframe::egui::Context,
    slot_id: &'static str,
    inputs: MatchInputs<'_>,
) -> Arc<InstantMatches> {
    let q = inputs.query.trim();
    if q.is_empty() {
        return Arc::default();
    }
    let key = CacheKey {
        library_sig: library_fingerprint(inputs.playlists),
        cache_sig: playlist_cache_fingerprint(inputs.playlist_cache),
        sync_rev: inputs.sync_queue.revision().0,
        radio_sig: radio_fingerprint(inputs.radio),
        caps: inputs.caps,
    };
    let id = eframe::egui::Id::new(slot_id);
    if let Some(entry) = ctx.data(|d| d.get_temp::<CachedEntry>(id))
        && entry.query == q
        && entry.key == Some(key)
        && same_local_arc(entry.local_ptr.as_ref(), inputs.local_tracks)
    {
        return entry.result;
    }
    let result = Arc::new(collect_instant_matches(&inputs));
    let entry = CachedEntry {
        query: q.to_string(),
        local_ptr: Some(Arc::downgrade(inputs.local_tracks)),
        key: Some(key),
        result: Arc::clone(&result),
    };
    ctx.data_mut(|d| d.insert_temp(id, entry));
    result
}

fn same_local_arc(cached: Option<&Weak<[LocalTrack]>>, current: &Arc<[LocalTrack]>) -> bool {
    cached.is_some_and(|w| Weak::ptr_eq(w, &Arc::downgrade(current)))
}

fn library_fingerprint(playlists: &[PlaylistSummary]) -> u64 {
    let mut h = std::collections::hash_map::DefaultHasher::new();
    playlists.len().hash(&mut h);
    for p in playlists {
        p.id.hash(&mut h);
        p.title.hash(&mut h);
        p.track_count.hash(&mut h);
    }
    h.finish()
}

fn playlist_cache_fingerprint(cache: &HashMap<String, Playlist>) -> u64 {
    let mut xor_sum = 0_u64;
    let mut total_tracks = 0_usize;
    for (id, pl) in cache {
        let mut h = std::collections::hash_map::DefaultHasher::new();
        id.hash(&mut h);
        pl.title.hash(&mut h);
        let len = pl.tracks.len();
        len.hash(&mut h);
        for idx in [0, len / 2, len.saturating_sub(1)] {
            if let Some(t) = pl.tracks.get(idx) {
                t.video_id.hash(&mut h);
                t.title.hash(&mut h);
            }
        }
        xor_sum ^= h.finish();
        total_tracks = total_tracks.wrapping_add(len);
    }
    let mut h = std::collections::hash_map::DefaultHasher::new();
    cache.len().hash(&mut h);
    total_tracks.hash(&mut h);
    xor_sum.hash(&mut h);
    h.finish()
}

fn radio_fingerprint(radio: &RadioState) -> u64 {
    let mut h = std::collections::hash_map::DefaultHasher::new();
    radio.favorites.len().hash(&mut h);
    for s in &radio.favorites {
        s.stationuuid.hash(&mut h);
        s.name.hash(&mut h);
    }
    radio.recent.len().hash(&mut h);
    for s in &radio.recent {
        s.stationuuid.hash(&mut h);
        s.name.hash(&mut h);
    }
    if let Some(c) = radio.country_stations.data() {
        (c.as_ptr() as usize).hash(&mut h);
        c.len().hash(&mut h);
    }
    if let Some(g) = radio.global_results.data() {
        (g.as_ptr() as usize).hash(&mut h);
        g.len().hash(&mut h);
    }
    h.finish()
}

/// Pure instant matcher over already-loaded memory state (no I/O, no network).
pub(crate) fn collect_instant_matches(inputs: &MatchInputs<'_>) -> InstantMatches {
    let q = inputs.query.trim();
    if q.is_empty() {
        return InstantMatches::default();
    }
    let caps = inputs.caps;

    let library_playlists = inputs
        .playlists
        .iter()
        .filter(|p| contains_ignore_ascii_case(&p.title, q))
        .take(caps.playlists)
        .cloned()
        .collect();

    let mut seen_vids = HashSet::new();
    let mut library_tracks = Vec::new();
    'outer: for (pl_id, pl) in inputs.playlist_cache {
        if pl_id.starts_with("MPRE") {
            continue;
        }
        for t in &pl.tracks {
            if track_matches(t, q) {
                let key = if t.video_id.is_empty() {
                    t.title.as_str()
                } else {
                    t.video_id.as_str()
                };
                if seen_vids.insert(key.to_string()) {
                    library_tracks.push((pl_id.clone(), t.clone()));
                    if library_tracks.len() >= caps.library_tracks {
                        break 'outer;
                    }
                }
            }
        }
    }

    let mut local_tracks = Vec::new();
    let mut total_local_tracks = 0usize;
    let mut seen_albums: HashSet<(&str, &str)> = HashSet::new();
    let mut local_albums = Vec::new();
    let mut seen_artists: HashSet<&str> = HashSet::new();
    let mut local_artists = Vec::new();
    for lt in inputs.local_tracks.iter() {
        if local_matches(lt, q) {
            total_local_tracks += 1;
            if local_tracks.len() < caps.local_tracks {
                local_tracks.push(lt.clone());
            }
        }
        if caps.local_albums > 0
            && !lt.album.is_empty()
            && local_albums.len() < caps.local_albums
            && (contains_ignore_ascii_case(&lt.album, q)
                || contains_ignore_ascii_case(&lt.artist, q))
            && seen_albums.insert((lt.album.as_str(), lt.artist.as_str()))
        {
            local_albums.push((lt.album.clone(), lt.artist.clone(), lt.cover_path.clone()));
        }
        if caps.local_artists > 0
            && !lt.artist.is_empty()
            && local_artists.len() < caps.local_artists
            && contains_ignore_ascii_case(&lt.artist, q)
            && seen_artists.insert(lt.artist.as_str())
        {
            local_artists.push((lt.artist.clone(), lt.cover_path.clone()));
        }
    }

    let radio_stations = match_radio_stations(inputs.radio, q, caps.radio);
    let library_track_list: Arc<[Track]> = library_tracks.iter().map(|(_, t)| t.clone()).collect();

    InstantMatches {
        library_playlists,
        library_tracks,
        library_track_list,
        local_tracks,
        total_local_tracks,
        local_albums,
        local_artists,
        radio_stations,
    }
}

fn track_matches(t: &Track, q: &str) -> bool {
    contains_ignore_ascii_case(&t.title, q)
        || t.artists
            .iter()
            .any(|a| contains_ignore_ascii_case(&a.name, q))
        || t.album
            .as_ref()
            .is_some_and(|a| contains_ignore_ascii_case(&a.name, q))
}

fn local_matches(t: &LocalTrack, q: &str) -> bool {
    contains_ignore_ascii_case(&t.title, q)
        || contains_ignore_ascii_case(&t.artist, q)
        || contains_ignore_ascii_case(&t.album, q)
}

fn match_radio_stations(radio: &RadioState, q: &str, limit: usize) -> Vec<RadioStation> {
    if limit == 0 {
        return Vec::new();
    }
    let mut seen = HashSet::new();
    let mut out = Vec::new();
    let loaded_country = radio.country_stations.data().map(|s| s.as_ref());
    let loaded_global = radio.global_results.data().map(|s| s.as_ref());
    let sources: [&[RadioStation]; 4] = [
        &radio.favorites,
        &radio.recent,
        loaded_country.unwrap_or(&[]),
        loaded_global.unwrap_or(&[]),
    ];
    for list in sources {
        for st in list {
            if radio_station_matches(st, q) && seen.insert(st.stationuuid.as_str()) {
                out.push(st.clone());
                if out.len() >= limit {
                    return out;
                }
            }
        }
    }
    out
}

fn radio_station_matches(s: &RadioStation, q: &str) -> bool {
    contains_ignore_ascii_case(&s.name, q)
        || contains_ignore_ascii_case(&s.tags, q)
        || contains_ignore_ascii_case(&s.country, q)
        || contains_ignore_ascii_case(&s.codec, q)
}
