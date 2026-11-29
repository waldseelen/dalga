use std::collections::{HashMap, HashSet};

use ytm_core::Track;
use ytm_ops::{DedupePlan, DuplicateCluster};

/// Filter mode for Dedupe v2 cluster review.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum DedupeFilterMode {
    #[default]
    All,
    ExactOnly,
    FuzzyOnly,
}

/// Pre-computed flat display row avoiding per-frame `Track` or `String` clones.
#[derive(Debug, Clone)]
pub struct DedupeDisplayRow {
    pub cluster_idx: usize,
    /// Index within the cluster (`0` = original keeper, `1..` = original removals).
    pub member_idx: usize,
    pub is_keeper: bool,
    pub pos_label: String,
    pub title: String,
    pub artist: String,
    pub album: String,
    pub duration: String,
    pub type_label: &'static str,
    pub available: bool,
    pub can_remove: bool,
    pub reason: String,
}

/// Persistent UI state for Dedupe v2: keeper swaps, per-track exclusions, and cached display rows.
#[derive(Debug, Clone, Default)]
pub struct DedupeViewState {
    pub search_query: String,
    pub filter: DedupeFilterMode,
    /// Maps `cluster_idx -> member_idx` (`0` = default keeper, `1..` = promoted removal).
    pub keeper_overrides: HashMap<usize, usize>,
    /// Individual `(cluster_idx, member_idx)` pairs excluded from removal.
    pub excluded_members: HashSet<(usize, usize)>,
    pub cached_rows: Vec<DedupeDisplayRow>,
    pub cached_selected_count: usize,
    dirty_cache: bool,
    last_sig: u64,
}

impl DedupeViewState {
    pub fn reset_for_new_plan(&mut self) {
        self.keeper_overrides.clear();
        self.excluded_members.clear();
        self.cached_rows.clear();
        self.cached_selected_count = 0;
        self.dirty_cache = true;
        self.last_sig = 0;
    }

    /// Promotes `member_idx` to become the surviving `KEEP` track for `cluster_idx`.
    pub fn swap_keeper(&mut self, cluster_idx: usize, member_idx: usize) {
        if member_idx == 0 {
            self.keeper_overrides.remove(&cluster_idx);
        } else {
            self.keeper_overrides.insert(cluster_idx, member_idx);
        }
        self.excluded_members.remove(&(cluster_idx, member_idx));
        self.dirty_cache = true;
    }

    pub fn toggle_member_excluded(&mut self, cluster_idx: usize, member_idx: usize, include: bool) {
        if include {
            self.excluded_members.remove(&(cluster_idx, member_idx));
        } else {
            self.excluded_members.insert((cluster_idx, member_idx));
        }
        self.dirty_cache = true;
    }

    pub fn set_all_included(&mut self, plan: &DedupePlan, include: bool) {
        self.excluded_members.clear();
        if !include {
            for (cidx, cluster) in plan.clusters.iter().enumerate() {
                let keeper_member = self.keeper_overrides.get(&cidx).copied().unwrap_or(0);
                let total = 1 + cluster.removals.len();
                for midx in 0..total {
                    if midx != keeper_member {
                        self.excluded_members.insert((cidx, midx));
                    }
                }
            }
        }
        self.dirty_cache = true;
    }

    pub fn ensure_cache(&mut self, plan: &DedupePlan) {
        use std::hash::{Hash, Hasher};
        let mut h = std::collections::hash_map::DefaultHasher::new();
        plan.playlist_id.hash(&mut h);
        plan.clusters.len().hash(&mut h);
        plan.total_removals.hash(&mut h);
        self.search_query.trim().to_ascii_lowercase().hash(&mut h);
        (self.filter as u8).hash(&mut h);
        let sig = h.finish();
        if self.dirty_cache || sig != self.last_sig {
            self.last_sig = sig;
            self.dirty_cache = false;
            self.rebuild_cache(plan);
        }
    }

    fn rebuild_cache(&mut self, plan: &DedupePlan) {
        self.cached_rows.clear();
        let needle = self.search_query.trim().to_ascii_lowercase();
        let mut selected = 0usize;

        for (cidx, cluster) in plan.clusters.iter().enumerate() {
            let keeper_member = self.keeper_overrides.get(&cidx).copied().unwrap_or(0);
            let total_members = 1 + cluster.removals.len();

            // Count selected removals across ALL clusters (independent of search filter).
            for midx in 0..total_members {
                if midx != keeper_member
                    && !self.excluded_members.contains(&(cidx, midx))
                    && cluster_member(cluster, midx).set_video_id.is_some()
                {
                    selected += 1;
                }
            }

            let is_exact = cluster.reason.starts_with("exact");
            let pass_filter = match self.filter {
                DedupeFilterMode::All => true,
                DedupeFilterMode::ExactOnly => is_exact,
                DedupeFilterMode::FuzzyOnly => !is_exact,
            };
            if !pass_filter {
                continue;
            }
            if !needle.is_empty() && !cluster_matches_needle(cluster, &needle) {
                continue;
            }

            // Render active keeper first, followed by removals in stable order.
            let mut order = Vec::with_capacity(total_members);
            order.push(keeper_member);
            for midx in 0..total_members {
                if midx != keeper_member {
                    order.push(midx);
                }
            }

            for midx in order {
                let track = cluster_member(cluster, midx);
                let is_keeper = midx == keeper_member;
                self.cached_rows.push(DedupeDisplayRow {
                    cluster_idx: cidx,
                    member_idx: midx,
                    is_keeper,
                    pos_label: format!("#{}", track.position + 1),
                    title: track.title.clone(),
                    artist: track.primary_artist_name().unwrap_or("-").to_string(),
                    album: track
                        .album
                        .as_ref()
                        .map(|a| a.name.clone())
                        .unwrap_or_else(|| "-".to_string()),
                    duration: format_duration(track.duration_sec),
                    type_label: track.music_video_type.short_label(),
                    available: track.availability.is_available(),
                    can_remove: track.set_video_id.is_some(),
                    reason: if is_keeper {
                        cluster.reason.clone()
                    } else {
                        format!("sim {:.2}", cluster.similarity)
                    },
                });
            }
        }
        self.cached_selected_count = selected;
    }

    /// Collects the final tracks to stage for removal (only called on button click, never per frame).
    #[must_use]
    pub fn collect_selected_removals(&self, plan: &DedupePlan) -> Vec<Track> {
        let mut out = Vec::new();
        for (cidx, cluster) in plan.clusters.iter().enumerate() {
            let keeper_member = self.keeper_overrides.get(&cidx).copied().unwrap_or(0);
            let total = 1 + cluster.removals.len();
            for midx in 0..total {
                if midx == keeper_member || self.excluded_members.contains(&(cidx, midx)) {
                    continue;
                }
                let track = cluster_member(cluster, midx);
                if track.set_video_id.is_some() {
                    out.push(track.clone());
                }
            }
        }
        out
    }
}

pub fn cluster_member(cluster: &DuplicateCluster, member_idx: usize) -> &Track {
    if member_idx == 0 {
        &cluster.keeper
    } else {
        &cluster.removals[member_idx - 1]
    }
}

fn cluster_matches_needle(cluster: &DuplicateCluster, needle: &str) -> bool {
    let check = |t: &Track| {
        t.title.to_ascii_lowercase().contains(needle)
            || t.artists
                .iter()
                .any(|a| a.name.to_ascii_lowercase().contains(needle))
            || t.album
                .as_ref()
                .is_some_and(|a| a.name.to_ascii_lowercase().contains(needle))
    };
    check(&cluster.keeper) || cluster.removals.iter().any(check)
}

fn format_duration(sec: Option<u32>) -> String {
    match sec {
        Some(s) => format!("{}:{:02}", s / 60, s % 60),
        None => "-".to_string(),
    }
}

#[cfg(test)]
mod tests {
    use ytm_core::{MusicVideoType, TrackAvailability};

    use super::*;

    fn mk(id: &str, set_id: Option<&str>, pos: usize, title: &str) -> Track {
        Track {
            video_id: id.to_string(),
            set_video_id: set_id.map(str::to_string),
            title: title.to_string(),
            artists: Vec::new(),
            album: None,
            duration_sec: Some(200),
            music_video_type: MusicVideoType::AudioTrack,
            availability: TrackAvailability::Available,
            position: pos,
            release_year: None,
            thumbnail_url: None,
        }
    }

    #[test]
    fn swap_keeper_and_per_track_exclusion_stage_exact_targets() {
        let plan = DedupePlan {
            playlist_id: "PL1".to_string(),
            playlist_title: "Test".to_string(),
            clusters: vec![DuplicateCluster {
                keeper: mk("K0", Some("SK0"), 0, "Song"),
                removals: vec![
                    mk("R1", Some("SR1"), 1, "Song (Official Video)"),
                    mk("R2", Some("SR2"), 2, "Song (Lyrics)"),
                ],
                reason: "fuzzy normalized match (0.95 >= 0.90)".to_string(),
                similarity: 0.95,
            }],
            total_removals: 2,
            skipped_without_set_id: 0,
        };

        let mut st = DedupeViewState::default();
        st.ensure_cache(&plan);
        assert_eq!(st.cached_selected_count, 2);

        // Promote R1 (member_idx=1) to keeper -> K0 and R2 become removals.
        st.swap_keeper(0, 1);
        // Exclude R2 (member_idx=2) -> only K0 should be staged!
        st.toggle_member_excluded(0, 2, false);
        st.ensure_cache(&plan);
        assert_eq!(st.cached_selected_count, 1);

        let staged = st.collect_selected_removals(&plan);
        assert_eq!(staged.len(), 1);
        assert_eq!(staged[0].video_id, "K0");
    }
}
