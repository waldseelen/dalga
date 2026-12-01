use std::sync::Arc;

use ytm_core::RadioStation;

/// The station list a user is browsing; next/prev walk it and wrap at the ends (H-D4).
///
/// Built on the click frame from the visible (filtered) list so radio next/prev move through
/// what the user sees — country / tag / favorites / search — not the single-item `PlayQueue`.
#[derive(Debug, Clone)]
pub struct StationContext {
    stations: Arc<[RadioStation]>,
    idx: usize,
}

impl StationContext {
    /// Build a context positioned at `start_uuid`; `None` if the station is not in the list.
    #[must_use]
    pub fn new(stations: Arc<[RadioStation]>, start_uuid: &str) -> Option<Self> {
        let idx = stations.iter().position(|s| s.stationuuid == start_uuid)?;
        Some(Self { stations, idx })
    }

    /// Advance (`forward`) or retreat, wrapping at both ends. Returns the new current station.
    pub fn step(&mut self, forward: bool) -> Option<&RadioStation> {
        let n = self.stations.len();
        if n == 0 {
            return None;
        }
        self.idx = if forward {
            (self.idx + 1) % n
        } else {
            (self.idx + n - 1) % n
        };
        self.stations.get(self.idx)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn station(uuid: &str) -> RadioStation {
        RadioStation {
            stationuuid: uuid.to_string(),
            countrycode: "TR".to_string(),
            name: format!("Station {uuid}"),
            url: format!("https://stream.example/{uuid}.mp3"),
            url_resolved: format!("https://cdn.example/{uuid}.mp3"),
            homepage: String::new(),
            favicon: String::new(),
            country: "Turkey".to_string(),
            tags: "pop".to_string(),
            codec: "MP3".to_string(),
            bitrate: 128,
            votes: 0,
            clickcount: 0,
            hls: false,
        }
    }

    fn ctx(uuids: &[&str], start: &str) -> Option<StationContext> {
        let list: Arc<[RadioStation]> = uuids.iter().map(|u| station(u)).collect::<Vec<_>>().into();
        StationContext::new(list, start)
    }

    #[test]
    fn wraps_forward_at_end_and_backward_at_start() {
        let mut c = ctx(&["a", "b", "c"], "c").expect("context");
        assert_eq!(c.step(true).unwrap().stationuuid, "a"); // wrap forward
        assert_eq!(c.step(true).unwrap().stationuuid, "b");
        assert_eq!(c.step(false).unwrap().stationuuid, "a");
        assert_eq!(c.step(false).unwrap().stationuuid, "c"); // wrap backward
    }

    #[test]
    fn unknown_uuid_yields_none() {
        assert!(ctx(&["a", "b"], "zzz").is_none());
    }

    #[test]
    fn single_item_stays_on_itself() {
        let mut c = ctx(&["only"], "only").expect("context");
        assert_eq!(c.step(true).unwrap().stationuuid, "only");
        assert_eq!(c.step(false).unwrap().stationuuid, "only");
    }
}
