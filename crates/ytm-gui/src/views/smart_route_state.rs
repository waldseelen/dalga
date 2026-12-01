use std::collections::HashSet;

use ytm_ops::{
    RouteActionKind, RouteGroupBy, RouteGroupSummary, SmartRouteConfig, SmartRoutePlan,
    TitleMatchMode, group_route_tracks,
};

use crate::state::AsyncState;

/// Filter pills for Smart Route triage.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum SmartRouteFilter {
    #[default]
    Matched,
    All,
    Unmatched,
    MultiTarget,
    AlreadyInTarget,
}

/// View mode for Smart Route left pane.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum SmartRouteViewMode {
    #[default]
    Tracks,
    GroupArtist,
    GroupAlbum,
}

/// Persistent UI state and cached derived views for the Smart Route studio tab.
#[derive(Debug, Clone)]
pub struct SmartRouteViewState {
    pub min_matches: usize,
    pub match_artist: bool,
    pub match_album: bool,
    pub match_title: bool,
    pub title_mode: TitleMatchMode,
    pub title_fuzzy_threshold: f64,
    pub excluded_target_ids: HashSet<String>,
    pub default_action: RouteActionKind,
    pub filter: SmartRouteFilter,
    pub view_mode: SmartRouteViewMode,
    pub search_query: String,
    pub selected_track_idx: Option<usize>,
    pub checked_source_indices: HashSet<usize>,
    pub selected_group_key: Option<String>,
    pub plan_state: AsyncState<SmartRoutePlan>,
    pub cached_artist_groups: Vec<RouteGroupSummary>,
    pub cached_album_groups: Vec<RouteGroupSummary>,
    pub cached_filtered_track_indices: Vec<usize>,
    last_filter_sig: u64,
}

impl Default for SmartRouteViewState {
    fn default() -> Self {
        let cfg = SmartRouteConfig::default();
        Self {
            min_matches: cfg.min_matches,
            match_artist: cfg.match_artist,
            match_album: cfg.match_album,
            match_title: cfg.match_title,
            title_mode: cfg.title_mode,
            title_fuzzy_threshold: cfg.title_fuzzy_threshold,
            excluded_target_ids: cfg.excluded_target_ids,
            default_action: RouteActionKind::Move,
            filter: SmartRouteFilter::Matched,
            view_mode: SmartRouteViewMode::Tracks,
            search_query: String::new(),
            selected_track_idx: None,
            checked_source_indices: HashSet::new(),
            selected_group_key: None,
            plan_state: AsyncState::Idle,
            cached_artist_groups: Vec::new(),
            cached_album_groups: Vec::new(),
            cached_filtered_track_indices: Vec::new(),
            last_filter_sig: 0,
        }
    }
}

impl SmartRouteViewState {
    #[must_use]
    pub fn to_config(&self) -> SmartRouteConfig {
        SmartRouteConfig {
            min_matches: self.min_matches.max(1),
            match_artist: self.match_artist,
            match_album: self.match_album,
            match_title: self.match_title,
            title_mode: self.title_mode,
            title_fuzzy_threshold: self.title_fuzzy_threshold,
            excluded_target_ids: self.excluded_target_ids.clone(),
        }
    }

    pub fn on_plan(&mut self, res: Result<SmartRoutePlan, String>) {
        self.selected_track_idx = None;
        self.checked_source_indices.clear();
        self.selected_group_key = None;
        self.cached_artist_groups.clear();
        self.cached_album_groups.clear();
        self.cached_filtered_track_indices.clear();
        self.last_filter_sig = 0;

        match res {
            Ok(plan) => {
                self.cached_artist_groups = group_route_tracks(&plan, RouteGroupBy::Artist);
                self.cached_album_groups = group_route_tracks(&plan, RouteGroupBy::Album);
                if let Some(first_matched) = plan
                    .tracks
                    .iter()
                    .find(|t| !t.candidates.is_empty())
                    .map(|t| t.source_index)
                {
                    self.selected_track_idx = Some(first_matched);
                }
                self.plan_state = AsyncState::Ready(plan);
                self.refresh_filtered_indices();
            }
            Err(err) => {
                self.plan_state = AsyncState::Failed(err);
            }
        }
    }

    /// Recomputes `cached_filtered_track_indices` only when search/filter/plan changes.
    pub fn ensure_filtered_indices(&mut self) {
        use std::hash::{Hash, Hasher};
        let mut h = std::collections::hash_map::DefaultHasher::new();
        self.search_query.trim().to_ascii_lowercase().hash(&mut h);
        (self.filter as u8).hash(&mut h);
        if let Some(p) = self.plan_state.data() {
            p.source_playlist_id.hash(&mut h);
            p.tracks.len().hash(&mut h);
            p.matched_track_count.hash(&mut h);
        }
        let sig = h.finish();
        if sig != self.last_filter_sig {
            self.last_filter_sig = sig;
            self.refresh_filtered_indices();
        }
    }

    fn refresh_filtered_indices(&mut self) {
        self.cached_filtered_track_indices.clear();
        let Some(plan) = self.plan_state.data() else {
            return;
        };
        let needle = self.search_query.trim().to_ascii_lowercase();
        for (idx, item) in plan.tracks.iter().enumerate() {
            let pass_filter = match self.filter {
                SmartRouteFilter::All => true,
                SmartRouteFilter::Matched => !item.candidates.is_empty(),
                SmartRouteFilter::Unmatched => item.candidates.is_empty(),
                SmartRouteFilter::MultiTarget => item.candidates.len() > 1,
                SmartRouteFilter::AlreadyInTarget => {
                    item.candidates.iter().any(|c| c.already_in_target)
                }
            };
            if !pass_filter {
                continue;
            }
            if !needle.is_empty() {
                let in_title = item.track.title.to_ascii_lowercase().contains(&needle);
                let in_artist = item
                    .track
                    .artists
                    .iter()
                    .any(|a| a.name.to_ascii_lowercase().contains(&needle));
                let in_album = item
                    .track
                    .album
                    .as_ref()
                    .is_some_and(|a| a.name.to_ascii_lowercase().contains(&needle));
                let in_target = item.candidates.iter().any(|c| {
                    c.target_playlist_title
                        .to_ascii_lowercase()
                        .contains(&needle)
                });
                if !(in_title || in_artist || in_album || in_target) {
                    continue;
                }
            }
            self.cached_filtered_track_indices.push(idx);
        }
    }
}
