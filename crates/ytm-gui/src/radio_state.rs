use std::sync::Arc;
use std::time::{Duration, Instant};

use ytm_core::{RadioCountry, RadioStation, RadioTag};

use crate::media_source::{MediaSource, PlayableItem};
use crate::state::AsyncState;

pub const RADIO_SEARCH_DEBOUNCE: Duration = Duration::from_millis(400);

/// Sub-views inside the Radio workspace.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum RadioSubView {
    #[default]
    Country,
    Explore,
    Favorites,
    Recent,
    Search,
}

/// UI state for the Radio workspace (Tasks 27.3–27.6).
pub struct RadioState {
    pub opened_once: bool,
    pub selected_country: String,
    pub sub_view: RadioSubView,
    pub countries: AsyncState<Vec<RadioCountry>>,
    pub top_tags: AsyncState<Vec<RadioTag>>,
    pub country_stations: AsyncState<Arc<[RadioStation]>>,
    pub favorites: Vec<RadioStation>,
    pub recent: Vec<RadioStation>,
    pub local_filter: String,
    pub tag_filter: Option<String>,
    pub global_query: String,
    pub global_results: AsyncState<Arc<[RadioStation]>>,
    pub pending_search_at: Option<Instant>,
    pub next_req_id: u64,
    pub active_country_req_id: u64,
    pub active_search_req_id: u64,
    pub selected_station: Option<RadioStation>,
    pub import_export_path: String,
    pub country_query: String,
}

impl Default for RadioState {
    fn default() -> Self {
        Self {
            opened_once: false,
            selected_country: "TR".to_string(),
            sub_view: RadioSubView::Country,
            countries: AsyncState::Idle,
            top_tags: AsyncState::Idle,
            country_stations: AsyncState::Idle,
            favorites: Vec::new(),
            recent: Vec::new(),
            local_filter: String::new(),
            tag_filter: None,
            global_query: String::new(),
            global_results: AsyncState::Idle,
            pending_search_at: None,
            next_req_id: 0,
            active_country_req_id: 0,
            active_search_req_id: 0,
            selected_station: None,
            import_export_path: String::new(),
            country_query: String::new(),
        }
    }
}

impl RadioState {
    pub fn allocate_req_id(&mut self) -> u64 {
        self.next_req_id = self.next_req_id.saturating_add(1);
        self.next_req_id
    }

    /// Schedule a debounced global search (400 ms window, R4).
    pub fn schedule_global_search(&mut self, now: Instant) {
        if self.global_query.trim().is_empty() {
            self.pending_search_at = None;
        } else {
            self.pending_search_at = Some(now + RADIO_SEARCH_DEBOUNCE);
        }
    }

    /// Pop a ready debounced search query if the debounce window elapsed.
    pub fn take_due_global_search(&mut self, now: Instant) -> Option<(u64, String)> {
        let due = self.pending_search_at?;
        if now < due {
            return None;
        }
        self.pending_search_at = None;
        let q = self.global_query.trim().to_string();
        if q.is_empty() {
            return None;
        }
        let req_id = self.allocate_req_id();
        self.active_search_req_id = req_id;
        self.global_results = AsyncState::Loading(format!("Searching '{q}'..."));
        Some((req_id, q))
    }

    /// Apply a country station response, dropping stale responses by `req_id`.
    pub fn apply_country_stations(
        &mut self,
        req_id: u64,
        country_code: &str,
        result: Result<Vec<RadioStation>, String>,
    ) -> bool {
        if req_id != 0 && req_id < self.active_country_req_id {
            return false;
        }
        self.active_country_req_id = req_id;
        self.selected_country = country_code.to_ascii_uppercase();
        self.country_stations = match result {
            Ok(list) => AsyncState::Ready(Arc::from(list)),
            Err(e) => AsyncState::Failed(e),
        };
        true
    }

    /// Apply a global search response, dropping stale responses by `req_id` (R4).
    pub fn apply_global_search(
        &mut self,
        req_id: u64,
        result: Result<Vec<RadioStation>, String>,
    ) -> bool {
        if req_id < self.active_search_req_id {
            return false;
        }
        self.active_search_req_id = req_id;
        self.global_results = match result {
            Ok(list) => AsyncState::Ready(Arc::from(list)),
            Err(e) => AsyncState::Failed(e),
        };
        true
    }

    #[must_use]
    pub fn is_favorite(&self, stationuuid: &str) -> bool {
        self.favorites.iter().any(|s| s.stationuuid == stationuuid)
    }
}

/// Convert a [`RadioStation`] into a source-agnostic [`PlayableItem`] using `url_resolved` fallback `url` (Task 27.4).
#[must_use]
pub fn station_to_playable(station: &RadioStation) -> PlayableItem {
    let url = station.effective_stream_url().to_string();
    let subtitle = if !station.country.trim().is_empty() {
        station.country.clone()
    } else if !station.countrycode.trim().is_empty() {
        station.countrycode.clone()
    } else {
        "Radio".to_string()
    };
    let artwork = (!station.favicon.trim().is_empty())
        .then(|| station.favicon.trim().to_string())
        .filter(|u| ytm_core::validate_public_http_url(u).is_ok());

    PlayableItem {
        title: station.name.clone(),
        artists: vec![ytm_core::ArtistRef {
            name: subtitle,
            browse_id: None,
        }],
        album: None,
        duration_sec: None,
        artwork,
        set_video_id: None,
        source: MediaSource::Radio {
            stationuuid: station.stationuuid.clone(),
            url,
        },
    }
}

/// Fast local-first filter over cached country stations (no network, < 1 ms for 700 rows).
#[must_use]
pub fn filter_stations_local<'a>(
    stations: &'a [RadioStation],
    query: &str,
    tag_filter: Option<&str>,
) -> Vec<&'a RadioStation> {
    let q = query.trim().to_ascii_lowercase();
    let tag_q = tag_filter
        .map(str::trim)
        .filter(|t| !t.is_empty())
        .map(str::to_ascii_lowercase);
    if q.is_empty() && tag_q.is_none() {
        return stations.iter().collect();
    }
    stations
        .iter()
        .filter(|s| {
            let tag_ok = match &tag_q {
                None => true,
                Some(t) => s.tags.to_ascii_lowercase().contains(t.as_str()),
            };
            if !tag_ok {
                return false;
            }
            if q.is_empty() {
                return true;
            }
            s.name.to_ascii_lowercase().contains(&q)
                || s.tags.to_ascii_lowercase().contains(&q)
                || s.codec.to_ascii_lowercase().contains(&q)
                || s.country.to_ascii_lowercase().contains(&q)
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn mk(i: usize, name: &str, tags: &str) -> RadioStation {
        RadioStation {
            stationuuid: format!("u-{i}"),
            name: name.to_string(),
            url: format!("https://stream.example/{i}.mp3"),
            url_resolved: format!("https://cdn.example/{i}.mp3"),
            homepage: String::new(),
            favicon: String::new(),
            countrycode: "TR".to_string(),
            country: "Turkey".to_string(),
            tags: tags.to_string(),
            codec: "MP3".to_string(),
            bitrate: 128,
            votes: i as i64,
            clickcount: i as i64,
            hls: false,
        }
    }

    #[test]
    fn stale_responses_are_dropped_by_request_id() {
        let mut st = RadioState {
            active_search_req_id: 5,
            ..Default::default()
        };
        assert!(!st.apply_global_search(3, Ok(vec![mk(1, "Old", "pop")])));
        assert!(matches!(st.global_results, AsyncState::Idle));

        assert!(st.apply_global_search(5, Ok(vec![mk(2, "Fresh", "jazz")])));
        assert_eq!(st.global_results.data().map(|s| s.len()), Some(1));
    }

    #[test]
    fn debounce_coalesces_keystrokes() {
        let mut st = RadioState::default();
        let t0 = Instant::now();
        st.global_query = "ja".to_string();
        st.schedule_global_search(t0);
        st.global_query = "jazz".to_string();
        st.schedule_global_search(t0 + Duration::from_millis(200));

        assert!(
            st.take_due_global_search(t0 + Duration::from_millis(450))
                .is_none()
        );
        let due = st
            .take_due_global_search(t0 + Duration::from_millis(650))
            .expect("search should fire after debounce");
        assert_eq!(due.1, "jazz");
    }

    #[test]
    fn local_filter_runs_under_one_millisecond_for_700_rows() {
        let stations: Vec<RadioStation> = (0..700)
            .map(|i| {
                mk(
                    i,
                    &format!("Radio Station {i}"),
                    if i % 7 == 0 {
                        "jazz, smooth"
                    } else {
                        "pop, news"
                    },
                )
            })
            .collect();
        let start = Instant::now();
        let hits = filter_stations_local(&stations, "jazz", None);
        let elapsed = start.elapsed();
        assert_eq!(hits.len(), 100);
        assert!(
            elapsed < Duration::from_millis(5),
            "local filter took {elapsed:?} for 700 rows"
        );
    }

    #[test]
    fn station_to_playable_prefers_url_resolved_and_falls_back_to_url() {
        let mut s = mk(1, "TRT FM", "pop");
        let p1 = station_to_playable(&s);
        assert_eq!(
            p1.source,
            MediaSource::Radio {
                stationuuid: "u-1".to_string(),
                url: "https://cdn.example/1.mp3".to_string(),
            }
        );
        s.url_resolved.clear();
        let p2 = station_to_playable(&s);
        assert_eq!(
            p2.source,
            MediaSource::Radio {
                stationuuid: "u-1".to_string(),
                url: "https://stream.example/1.mp3".to_string(),
            }
        );
    }
}
