//! Add reports of [`MockClient`], with refused videos answered the way the real client does.

use super::*;

/// A chunk with a refused video fails as a whole; any other add succeeds.
pub(super) async fn add(
    client: &MockClient,
    id: &str,
    vids: &[String],
    dup: bool,
) -> Result<MutationBatchReport, CoreError> {
    let result = client.add_playlist_items(id, vids, dup).await?;
    let refused = client.refuse_video.lock().unwrap().clone();
    if refused.is_some_and(|r| vids.contains(&r)) {
        return Ok(MutationBatchReport {
            total_chunks: 1,
            outcomes: vec![ChunkOutcome::Failed {
                chunk_index: 0,
                action_count: vids.len(),
                error: "STATUS_FAILED".to_string(),
            }],
        });
    }
    Ok(MutationBatchReport::from_single_result(vids.len(), result))
}
