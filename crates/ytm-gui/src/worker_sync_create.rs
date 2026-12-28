//! New playlists, and moves into a playlist that does not exist yet.

use std::collections::HashSet;
use std::time::Duration;

use ytm_core::{CoreError, InnerTubeClientTrait, Playlist, PlaylistPrivacy, Track};

use super::moves::remove_arrived;
use crate::i18n::txt;
use crate::state::WorkerEvent;

/// A new playlist can take a moment to list all its songs.
const READBACK_TRIES: usize = 3;
const READBACK_WAIT: Duration = if cfg!(test) {
    Duration::ZERO
} else {
    Duration::from_millis(1500)
};

/// Create the playlist, note that the library changed, and return the new id and song count.
pub(super) async fn create_playlist<C: InnerTubeClientTrait>(
    client: &C,
    (title, description, privacy): (&str, &str, PlaylistPrivacy),
    tracks: &[Track],
    (touched, created_any): (&mut Vec<String>, &mut bool),
) -> Result<(String, usize), CoreError> {
    let ids: Vec<String> = tracks
        .iter()
        .filter(|t| !t.video_id.is_empty())
        .map(|t| t.video_id.clone())
        .collect();
    let new_id = client
        .create_playlist(title, description, privacy, &ids)
        .await?;
    *created_any = true;
    if !new_id.is_empty() && !touched.contains(&new_id) {
        touched.push(new_id.clone());
    }
    Ok((new_id, ids.len()))
}

/// Read the new playlist back and remove from the source only the songs it really holds. When it
/// cannot be read, nothing is removed: the songs are then in both playlists, never in none. That is
/// not an error, because trying the change again would create the playlist a second time.
pub(super) async fn empty_into_new<C: InnerTubeClientTrait>(
    client: &C,
    source: (&str, &Playlist),
    (new_id, sent): (String, usize),
    tracks: &[Track],
    (tx, lang): super::Reporter<'_>,
) -> Result<(usize, usize), (usize, usize, String)> {
    let mut created: Option<Playlist> = None;
    for attempt in 0..READBACK_TRIES {
        if new_id.is_empty() {
            break;
        }
        if attempt > 0 {
            tokio::time::sleep(READBACK_WAIT).await;
        }
        if let Ok(found) = client.get_playlist(&new_id).await {
            let complete = tracks
                .iter()
                .all(|t| found.tracks.iter().any(|f| f.video_id == t.video_id));
            created = Some(found);
            if complete {
                break;
            }
        }
    }
    let Some(created) = created else {
        let message = txt(
            lang,
            "Yeni liste oluşturuldu ama okunamadı. Eski listeden bir şey silinmedi.",
            "The new playlist was made but could not be read. Nothing was removed from the old one.",
        );
        let _ = tx.send(WorkerEvent::StatusToast {
            ok: false,
            message: message.to_string(),
        });
        return Ok((1, sent));
    };
    let arrived: HashSet<&str> = created.tracks.iter().map(|t| t.video_id.as_str()).collect();
    let done = (1, arrived.len());
    remove_arrived(client, source, tracks, &arrived, done, (tx, lang)).await
}
