//! Lyrics v2 domain logic: rich model, tolerant parsers (LRC / Enhanced LRC / TTML / `json3`),
//! provider clients, the quiet-window selection arbiter, timeline retiming and translation.
//! Everything here is pure or transport-injected; no file or UI access.

pub mod captions;
pub mod http;
pub mod local;
pub mod lrc;
pub mod lrclib;
pub mod model;
pub mod normalize;
pub mod race;
pub mod script;
pub mod segment_map;
pub mod selection;
pub mod timeline;
pub mod translate;
pub mod ttml;

pub use captions::{CaptionTrack, json3_url, manual_caption_tracks, parse_json3};
pub use lrc::{parse_lrc, with_provider};
pub use model::{LineKind, LyricsProvider, RichLine, RichLyrics, TimedWord};
pub use normalize::{LyricsParseError, sanitize};
pub use segment_map::{
    INTERLUDE_MIN_GAP_MS, Segment, SegmentMap, insert_interludes, parse_segment_map,
    retime_to_segment_map,
};
pub use selection::{
    Candidate, LyricsSelection, ProviderOutcome, QUIET_WINDOW_MS, SelectionState, cycle_pin,
};
pub use ttml::parse_ttml;
