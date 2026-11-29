pub mod artist_plan;
pub mod dedupe;
pub mod error;
pub mod health;
pub mod models;
pub mod normalize;
pub mod restore_plan;
pub mod set_ops;
pub mod smart_route;
pub mod smart_route_models;
pub mod smart_route_transfer;
pub mod sort;

pub use artist_plan::{ArtistHarvestConfig, ArtistHarvestPlan, plan_artist_harvest};
pub use dedupe::{keeper_score, plan_dedupe};
pub use error::OpsError;
pub use health::scan_playlist_health;
pub use models::{
    DedupeConfig, DedupePlan, DiffPlan, DuplicateCluster, HealthIssue, HealthIssueKind,
    HealthReport, KeeperStrategy, MatchMode, SetAlgebraOp, SortDirection, SortField, SortKey,
    SortPlan, SortSpec, UpgradeCandidate,
};
pub use normalize::{NormalizedTrack, extract_variant_tag, normalize_plain_text, normalize_track};
pub use restore_plan::{RestoreDiffPlan, compute_restore_moves, plan_restore_diff};
pub use set_ops::plan_set_op;
pub use smart_route::plan_smart_route;
pub use smart_route_models::{
    RouteActionKind, RouteCandidate, RouteGroupBy, RouteGroupSummary, RouteTrackMatch,
    RouteTransferPlan, SmartRouteConfig, SmartRoutePlan, TitleMatchMode,
};
pub use smart_route_transfer::{group_route_tracks, plan_route_transfer};
pub use sort::{apply_move_actions, compute_minimal_moves, plan_sort};
