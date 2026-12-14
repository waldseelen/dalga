pub mod artist_harvest;
pub mod auth;
mod auth_curl;
mod auth_netscape;
pub mod auth_text;
pub mod browse_models;
pub mod client;
mod client_browse;
mod client_mutations;
mod client_playlist;
pub mod error;
pub mod fetch_models;
pub mod http;
mod http_discovery;
pub mod lyrics;
pub mod models;
pub mod parser;
pub mod radio_client;
pub mod radio_models;
pub mod radio_ssrf;
pub mod redact;
mod redact_tables;
pub mod traits;

pub use artist_harvest::{
    ArtistHarvest, ArtistHarvestOptions, ArtistHarvestTrack, ArtistReleaseRef, ArtistSectionKind,
    classify_section_title, harvest_artist,
};
pub use auth::{
    build_auth_headers, compute_sapisidhash, extract_sapisid, netscape_cookies_to_header,
    netscape_cookies_to_header_at, parse_auth_input,
};
pub use auth_text::{decode_text_bytes, normalize_auth_text};
pub use browse_models::{
    BROWSE_EXPLORE, BROWSE_HISTORY, BROWSE_HOME, BROWSE_LIKED_ALBUMS, BROWSE_LIKED_PLAYLISTS,
    BrowseCard, BrowseCardKind, BrowsePage, BrowsePageKind, BrowseSection, LyricsPayload,
    SearchFilter, SearchPage, TimedLyricLine, WatchNextResult,
};
pub use client::InnerTubeClient;
pub use error::CoreError;
pub use fetch_models::{
    ChunkOutcome, FetchCompleteness, FetchManifest, MutationBatchReport, PlaylistFetchResult,
};
pub use http::{MockTransport, RecordedRequest, ReqwestTransport, RetryPolicy};
pub use lyrics::{
    INTERLUDE_MIN_GAP_MS, LineKind, LyricsProvider, LyricsSelection, ProviderOutcome, RichLine,
    RichLyrics, Segment, SegmentMap, SelectionState, TimedWord, cycle_pin, insert_interludes,
    parse_segment_map, retime_to_segment_map,
};
pub use models::{
    AddedPlaylistItemResult, AlbumRef, ArtistRef, AuthCredentials, ClientConfig,
    EditPlaylistResult, MoveAction, MusicVideoType, MutationAction, Playlist, PlaylistAccess,
    PlaylistPrivacy, PlaylistSummary, SessionStatus, Track, TrackAvailability,
};
pub use radio_client::{
    RADIO_COUNTRY_LIMIT, RADIO_MAX_MIRROR_ATTEMPTS, RADIO_REQUEST_TIMEOUT_SECS, RADIO_SEARCH_LIMIT,
    RADIO_TOP_TAGS_LIMIT, RADIO_USER_AGENT, RadioBrowserClient, RadioClientError, RadioTransport,
    ReqwestRadioTransport,
};
pub use radio_models::{RadioCountry, RadioStation, RadioTag};
pub use radio_ssrf::{
    StreamPolicy, check_resolved_host, current_stream_policy, set_allow_lan_streams,
    validate_public_http_url, validate_stream_url, validate_stream_url_with,
};
pub use redact::redact_secrets;
pub use traits::{HttpTransport, InnerTubeClientTrait};
