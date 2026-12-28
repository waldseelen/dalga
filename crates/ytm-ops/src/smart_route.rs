use std::collections::{HashMap, HashSet};

use strsim::jaro_winkler;
use ytm_core::{Playlist, PlaylistAccess, Track};

use crate::error::OpsError;
use crate::normalize::{normalize_plain_text, normalize_track};
use crate::smart_route_models::{
    RouteCandidate, RouteTrackMatch, SmartRouteConfig, SmartRoutePlan, TitleMatchMode,
};

pub(crate) struct TargetIndex<'a> {
    playlist: &'a Playlist,
    video_ids: HashSet<String>,
    canonical_keys: HashSet<String>,
    by_artist_id: HashMap<String, Vec<usize>>,
    by_artist_norm: HashMap<String, Vec<usize>>,
    by_album_id: HashMap<String, Vec<usize>>,
    by_album_norm: HashMap<String, Vec<usize>>,
    by_title_norm: HashMap<String, Vec<usize>>,
    by_title_token: HashMap<String, Vec<usize>>,
    title_norms: Vec<String>,
}

impl<'a> TargetIndex<'a> {
    pub(crate) fn build(playlist: &'a Playlist) -> Self {
        let mut video_ids = HashSet::with_capacity(playlist.tracks.len());
        let mut canonical_keys = HashSet::with_capacity(playlist.tracks.len());
        let mut by_artist_id: HashMap<String, Vec<usize>> = HashMap::new();
        let mut by_artist_norm: HashMap<String, Vec<usize>> = HashMap::new();
        let mut by_album_id: HashMap<String, Vec<usize>> = HashMap::new();
        let mut by_album_norm: HashMap<String, Vec<usize>> = HashMap::new();
        let mut by_title_norm: HashMap<String, Vec<usize>> = HashMap::new();
        let mut by_title_token: HashMap<String, Vec<usize>> = HashMap::new();
        let mut title_norms = Vec::with_capacity(playlist.tracks.len());

        for (idx, track) in playlist.tracks.iter().enumerate() {
            if !track.video_id.is_empty() {
                video_ids.insert(track.video_id.clone());
            }
            let norm = normalize_track(track);
            if !norm.title_norm.is_empty() {
                canonical_keys.insert(norm.canonical_key());
                by_title_norm
                    .entry(norm.title_norm.clone())
                    .or_default()
                    .push(idx);
                for tok in significant_tokens(&norm.title_norm) {
                    by_title_token.entry(tok).or_default().push(idx);
                }
            }
            title_norms.push(norm.title_norm);

            let mut seen_artist_norms = HashSet::new();
            for artist in &track.artists {
                if let Some(bid) = artist.browse_id.as_deref().filter(|s| !s.is_empty()) {
                    by_artist_id.entry(bid.to_string()).or_default().push(idx);
                }
                let an = normalize_plain_text(&artist.name);
                if !an.is_empty() && seen_artist_norms.insert(an.clone()) {
                    by_artist_norm.entry(an).or_default().push(idx);
                }
            }
            if !norm.artist_norm.is_empty() && seen_artist_norms.insert(norm.artist_norm.clone()) {
                by_artist_norm
                    .entry(norm.artist_norm)
                    .or_default()
                    .push(idx);
            }

            if let Some(album) = &track.album {
                if let Some(bid) = album.browse_id.as_deref().filter(|s| !s.is_empty()) {
                    by_album_id.entry(bid.to_string()).or_default().push(idx);
                }
                let aln = normalize_plain_text(&album.name);
                if !aln.is_empty() {
                    by_album_norm.entry(aln).or_default().push(idx);
                }
            }
        }

        Self {
            playlist,
            video_ids,
            canonical_keys,
            by_artist_id,
            by_artist_norm,
            by_album_id,
            by_album_norm,
            by_title_norm,
            by_title_token,
            title_norms,
        }
    }

    pub(crate) fn contains_track(&self, track: &Track, canonical_key: &str) -> bool {
        (!track.video_id.is_empty() && self.video_ids.contains(&track.video_id))
            || (!canonical_key.is_empty() && self.canonical_keys.contains(canonical_key))
    }
}

fn significant_tokens(norm_title: &str) -> Vec<String> {
    let mut out = Vec::new();
    for tok in norm_title.split_whitespace() {
        if tok.chars().count() >= 3 && !is_stopword(tok) {
            out.push(tok.to_string());
        }
    }
    out
}

fn is_stopword(tok: &str) -> bool {
    matches!(
        tok,
        "the" | "and" | "for" | "with" | "from" | "you" | "your" | "feat" | "bir" | "ile"
    )
}

fn loose_title_match(source_title: &str, target_title: &str, threshold: f64) -> bool {
    if source_title.is_empty() || target_title.is_empty() {
        return false;
    }
    if source_title == target_title {
        return true;
    }
    if jaro_winkler(source_title, target_title) >= threshold {
        return true;
    }
    let s_toks: HashSet<&str> = source_title
        .split_whitespace()
        .filter(|t| t.chars().count() >= 3 && !is_stopword(t))
        .collect();
    if s_toks.len() < 2 {
        return false;
    }
    let t_toks: HashSet<&str> = target_title
        .split_whitespace()
        .filter(|t| t.chars().count() >= 3 && !is_stopword(t))
        .collect();
    let shared = s_toks.intersection(&t_toks).count();
    let denom = s_toks.len().min(t_toks.len()).max(1);
    shared >= 2 && (shared as f64 / denom as f64) >= 0.60
}

fn evaluate_target(
    track: &Track,
    norm_artist: &str,
    norm_title: &str,
    canonical_key: &str,
    target: &TargetIndex<'_>,
    config: &SmartRouteConfig,
) -> Option<RouteCandidate> {
    let already_in_target = target.contains_track(track, canonical_key);
    let mut artist_hits: HashSet<usize> = HashSet::new();
    let mut album_hits: HashSet<usize> = HashSet::new();
    let mut title_hits: HashSet<usize> = HashSet::new();
    let mut evidence_parts: Vec<String> = Vec::new();

    if config.match_artist {
        for artist in &track.artists {
            if let Some(bid) = artist.browse_id.as_deref().filter(|s| !s.is_empty())
                && let Some(idxs) = target.by_artist_id.get(bid)
            {
                artist_hits.extend(idxs.iter().copied());
            }
            let an = normalize_plain_text(&artist.name);
            if !an.is_empty()
                && let Some(idxs) = target.by_artist_norm.get(&an)
            {
                artist_hits.extend(idxs.iter().copied());
            }
        }
        if !norm_artist.is_empty()
            && let Some(idxs) = target.by_artist_norm.get(norm_artist)
        {
            artist_hits.extend(idxs.iter().copied());
        }
        if !artist_hits.is_empty() {
            let name = track.primary_artist_name().unwrap_or(norm_artist);
            evidence_parts.push(format!("{name} ({})", artist_hits.len()));
        }
    }

    if config.match_album
        && let Some(album) = &track.album
    {
        if let Some(bid) = album.browse_id.as_deref().filter(|s| !s.is_empty())
            && let Some(idxs) = target.by_album_id.get(bid)
        {
            album_hits.extend(idxs.iter().copied());
        }
        let aln = normalize_plain_text(&album.name);
        if !aln.is_empty()
            && let Some(idxs) = target.by_album_norm.get(&aln)
        {
            album_hits.extend(idxs.iter().copied());
        }
        if !album_hits.is_empty() {
            evidence_parts.push(format!("{} ({})", album.name, album_hits.len()));
        }
    }

    if config.match_title && !norm_title.is_empty() {
        if let Some(idxs) = target.by_title_norm.get(norm_title) {
            title_hits.extend(idxs.iter().copied());
        }
        if config.title_mode == TitleMatchMode::LooseFuzzy {
            let mut candidate_idxs: HashSet<usize> = HashSet::new();
            for tok in significant_tokens(norm_title) {
                if let Some(idxs) = target.by_title_token.get(&tok)
                    && idxs.len() <= 200
                {
                    candidate_idxs.extend(idxs.iter().copied());
                }
            }
            for idx in candidate_idxs {
                if !title_hits.contains(&idx)
                    && loose_title_match(
                        norm_title,
                        &target.title_norms[idx],
                        config.title_fuzzy_threshold,
                    )
                {
                    title_hits.insert(idx);
                }
            }
        }
        if !title_hits.is_empty() {
            evidence_parts.push(format!("title ({})", title_hits.len()));
        }
    }

    let mut unique_tracks: HashSet<usize> =
        HashSet::with_capacity(artist_hits.len() + album_hits.len() + title_hits.len());
    unique_tracks.extend(artist_hits.iter().copied());
    unique_tracks.extend(album_hits.iter().copied());
    unique_tracks.extend(title_hits.iter().copied());

    let matched_tracks = unique_tracks.len();
    let min_req = config.min_matches.max(1);
    if matched_tracks < min_req && !already_in_target {
        return None;
    }

    Some(RouteCandidate {
        target_playlist_id: target.playlist.id.clone(),
        target_playlist_title: target.playlist.title.clone(),
        matched_tracks,
        artist_matches: artist_hits.len(),
        album_matches: album_hits.len(),
        title_matches: title_hits.len(),
        already_in_target,
        same_video_in_target: target.video_ids.contains(&track.video_id),
        sample_evidence: evidence_parts.join(" · "),
    })
}

/// Computes deterministic cross-playlist Smart Route suggestions for every track in `source`.
pub fn plan_smart_route(
    source: &Playlist,
    targets: &[Playlist],
    config: &SmartRouteConfig,
) -> Result<SmartRoutePlan, OpsError> {
    if config.title_fuzzy_threshold.is_nan() || !(0.0..=1.0).contains(&config.title_fuzzy_threshold)
    {
        return Err(OpsError::InvalidThreshold(config.title_fuzzy_threshold));
    }

    let indices: Vec<TargetIndex<'_>> = targets
        .iter()
        .filter(|pl| {
            pl.id != source.id
                && pl.access() == PlaylistAccess::EditableOwned
                && !config.excluded_target_ids.contains(&pl.id)
        })
        .map(TargetIndex::build)
        .collect();

    let mut tracks = Vec::with_capacity(source.tracks.len());
    let mut matched_track_count = 0usize;
    let mut multi_target_track_count = 0usize;
    let mut already_in_target_track_count = 0usize;

    for (source_index, track) in source.tracks.iter().enumerate() {
        let norm = normalize_track(track);
        let canonical = if norm.title_norm.is_empty() {
            String::new()
        } else {
            norm.canonical_key()
        };

        let mut candidates: Vec<RouteCandidate> = indices
            .iter()
            .filter_map(|target| {
                evaluate_target(
                    track,
                    &norm.artist_norm,
                    &norm.title_norm,
                    &canonical,
                    target,
                    config,
                )
            })
            .collect();

        candidates.sort_by(|a, b| {
            b.already_in_target
                .cmp(&a.already_in_target)
                .then_with(|| b.matched_tracks.cmp(&a.matched_tracks))
                .then_with(|| b.artist_matches.cmp(&a.artist_matches))
                .then_with(|| b.album_matches.cmp(&a.album_matches))
                .then_with(|| b.title_matches.cmp(&a.title_matches))
                .then_with(|| a.target_playlist_title.cmp(&b.target_playlist_title))
        });

        if !candidates.is_empty() {
            matched_track_count += 1;
        }
        if candidates.len() > 1 {
            multi_target_track_count += 1;
        }
        if candidates.iter().any(|c| c.already_in_target) {
            already_in_target_track_count += 1;
        }

        tracks.push(RouteTrackMatch {
            source_index,
            track: track.clone(),
            candidates,
        });
    }

    Ok(SmartRoutePlan {
        source_playlist_id: source.id.clone(),
        source_playlist_title: source.title.clone(),
        target_playlists_scanned: indices.len(),
        tracks,
        matched_track_count,
        multi_target_track_count,
        already_in_target_track_count,
    })
}
