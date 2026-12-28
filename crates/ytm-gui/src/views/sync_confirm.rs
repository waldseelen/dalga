//! The question asked before pending changes are sent.

use crate::i18n::{ResolvedLang, txt};
use crate::state::{ConfirmedMutation, PendingMutation};
use crate::sync_queue::{StagedOp, SyncQueue};

/// Build the mandatory confirmation for the selected changes, or `None` when none is selected.
#[must_use]
pub fn build_sync_confirmation(queue: &SyncQueue, lang: ResolvedLang) -> Option<PendingMutation> {
    let entries = queue.selected_entries();
    if entries.is_empty() {
        return None;
    }
    let deletes = entries
        .iter()
        .any(|e| matches!(e.op, StagedOp::DeletePlaylist { .. }));
    let title = if deletes {
        txt(
            lang,
            "Değişiklikler uygulansın mı? (liste silme içeriyor)",
            "Apply the changes? (includes playlist deletion)",
        )
    } else {
        txt(lang, "Değişiklikler uygulansın mı?", "Apply the changes?")
    };
    let (count, playlists) = (entries.len(), queue.affected_playlist_ids().len());
    Some(PendingMutation {
        title: title.to_string(),
        summary: match lang {
            ResolvedLang::Tr => format!(
                "{count} değişiklik YouTube Music'e gönderilecek. Önce etkilenen {playlists} listenin yerel yedeği alınır."
            ),
            ResolvedLang::En => format!(
                "{count} change(s) will be sent to YouTube Music. A local backup of the {playlists} affected playlist(s) is saved first."
            ),
        },
        action: ConfirmedMutation::ExecuteSync { entries },
    })
}
