use std::collections::HashSet;

use serde::{Deserialize, Serialize};
use ytm_core::Track;

/// Title comparison strategy for Smart Route cross-playlist matching.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum TitleMatchMode {
    /// Match tracks sharing the same normalized canonical title (e.g., remaster/live/video variants).
    #[default]
    ExactNormalized,
    /// Match exact normalized titles plus token-overlap / Jaro-Winkler fuzzy title similarity.
    LooseFuzzy,
}

/// Action performed when routing source tracks into a suggested target playlist.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum RouteActionKind {
    /// Add to target playlist (unless already present) and remove from source playlist.
    #[default]
    Move,
    /// Add to target playlist only, keeping the source playlist untouched.
    Copy,
}

/// Grouping dimension for bulk triage over a large source pool.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum RouteGroupBy {
    #[default]
    Artist,
    Album,
}

/// User-configurable parameters controlling cross-playlist Smart Route matching.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SmartRouteConfig {
    /// Minimum matched tracks required in a target playlist before suggesting it (`>= 1`).
    pub min_matches: usize,
    pub match_artist: bool,
    pub match_album: bool,
    pub match_title: bool,
    pub title_mode: TitleMatchMode,
    pub title_fuzzy_threshold: f64,
    pub excluded_target_ids: HashSet<String>,
}

impl Default for SmartRouteConfig {
    fn default() -> Self {
        Self {
            min_matches: 2,
            match_artist: true,
            match_album: true,
            match_title: true,
            title_mode: TitleMatchMode::ExactNormalized,
            title_fuzzy_threshold: 0.85,
            excluded_target_ids: HashSet::new(),
        }
    }
}

/// Ranked target playlist suggestion for a single source track.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RouteCandidate {
    pub target_playlist_id: String,
    pub target_playlist_title: String,
    /// Unique tracks in the target playlist matching at least one enabled axis.
    pub matched_tracks: usize,
    pub artist_matches: usize,
    pub album_matches: usize,
    pub title_matches: usize,
    /// True when the exact track (`video_id` or canonical artist::title) already exists in target.
    pub already_in_target: bool,
    /// True when it is there as the same video, not as another version of the song.
    #[serde(default)]
    pub same_video_in_target: bool,
    /// Human-readable sample evidence (e.g., matched artist/album/title).
    pub sample_evidence: String,
}

/// Cross-playlist routing result for a single track inside the source pool.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RouteTrackMatch {
    pub source_index: usize,
    pub track: Track,
    pub candidates: Vec<RouteCandidate>,
}

/// Aggregated artist or album group summary for one-click bulk routing.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RouteGroupSummary {
    pub key: String,
    pub label: String,
    pub source_indices: Vec<usize>,
    pub top_target_id: Option<String>,
    pub top_target_title: Option<String>,
    pub top_target_match_count: usize,
    pub already_in_top_target_count: usize,
}

/// Complete non-mutating Smart Route scan result for a source playlist.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SmartRoutePlan {
    pub source_playlist_id: String,
    pub source_playlist_title: String,
    pub target_playlists_scanned: usize,
    pub tracks: Vec<RouteTrackMatch>,
    pub matched_track_count: usize,
    pub multi_target_track_count: usize,
    pub already_in_target_track_count: usize,
}

/// Deterministic transfer plan (Move or Copy) with Dedupe-on-Move accounting.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RouteTransferPlan {
    pub source_playlist_id: String,
    pub source_playlist_title: String,
    pub target_playlist_id: String,
    pub target_playlist_title: String,
    pub action: RouteActionKind,
    /// Tracks that must be added to the target playlist (already-present tracks excluded).
    pub tracks_to_add: Vec<Track>,
    /// Tracks to remove from the source playlist (non-empty only for `Move`).
    pub tracks_to_remove_from_source: Vec<Track>,
    /// Tracks that already existed in the target playlist and are only removed from source.
    pub already_in_target_removed: Vec<Track>,
    /// Source tracks skipped from removal because `set_video_id` was missing.
    pub skipped_without_set_id: usize,
}
