//! What a pending change does, in the user's words.

use crate::i18n::{ResolvedLang, txt};
use crate::sync_queue::StagedOp;

impl StagedOp {
    #[must_use]
    pub fn kind_label(&self, lang: ResolvedLang) -> &'static str {
        match self {
            Self::Reorder { .. } => txt(lang, "Sırala", "Reorder"),
            Self::AddTracks { .. } => txt(lang, "Şarkı ekle", "Add songs"),
            Self::RemoveTracks { .. } => txt(lang, "Şarkı sil", "Remove songs"),
            Self::MoveTracks { .. } => txt(lang, "Şarkı taşı", "Move songs"),
            Self::CreatePlaylist { .. } => txt(lang, "Yeni liste", "New playlist"),
            Self::MoveToNewPlaylist { .. } => {
                txt(lang, "Yeni listeye taşı", "Move to new playlist")
            }
            Self::UpdatePlaylistMeta { .. } => txt(lang, "Bilgileri düzenle", "Edit details"),
            Self::DeletePlaylist { .. } => txt(lang, "Listeyi sil", "Delete playlist"),
            Self::UpgradeTracks { .. } => txt(
                lang,
                "Resmî sürümle değiştir",
                "Replace with official version",
            ),
            Self::RestoreSnapshot { .. } => txt(lang, "Yedeği geri yükle", "Restore backup"),
            Self::SetLikeStatus { liked: true, .. }
            | Self::SetLikeStatusBatch { liked: true, .. } => txt(lang, "Beğen", "Like"),
            Self::SetLikeStatus { .. } | Self::SetLikeStatusBatch { .. } => {
                txt(lang, "Beğeniyi kaldır", "Remove like")
            }
        }
    }

    #[must_use]
    pub fn summary(&self, lang: ResolvedLang) -> String {
        match lang {
            ResolvedLang::Tr => self.summary_tr(),
            ResolvedLang::En => self.summary_en(),
        }
    }

    fn summary_tr(&self) -> String {
        match self {
            Self::Reorder { moves, .. } => format!("{} şarkı yer değiştirecek", moves.len()),
            Self::AddTracks { tracks, .. } => format!("{} şarkı eklenecek", tracks.len()),
            Self::RemoveTracks { tracks, .. } => format!("{} şarkı silinecek", tracks.len()),
            Self::MoveTracks {
                source_playlist_title,
                target_playlist_title,
                tracks,
                ..
            } => format!(
                "{} şarkı '{source_playlist_title}' listesinden '{target_playlist_title}' listesine taşınacak",
                tracks.len()
            ),
            Self::CreatePlaylist { tracks, .. } => {
                format!("{} şarkıyla yeni liste oluşturulacak", tracks.len())
            }
            Self::MoveToNewPlaylist {
                source_playlist_title,
                tracks,
                ..
            } => format!(
                "Yeni liste oluşturulacak, {} şarkı '{source_playlist_title}' listesinden oraya taşınacak",
                tracks.len()
            ),
            Self::UpdatePlaylistMeta { .. } => {
                format!("Değişecek: {}", self.edited_fields(ResolvedLang::Tr))
            }
            Self::DeletePlaylist { .. } => "Liste kalıcı olarak silinecek".to_string(),
            Self::UpgradeTracks { upgrades, .. } => {
                format!("{} şarkı resmî sürümüyle değişecek", upgrades.len())
            }
            Self::RestoreSnapshot { .. } => "Liste yedekteki haline dönecek".to_string(),
            Self::SetLikeStatus { liked: true, .. } => "Beğenilenlere eklenecek".to_string(),
            Self::SetLikeStatus { .. } => "Beğenilenlerden çıkarılacak".to_string(),
            Self::SetLikeStatusBatch {
                video_ids, liked, ..
            } => {
                let end = if *liked {
                    "beğenilenlere eklenecek"
                } else {
                    "beğenilenlerden çıkarılacak"
                };
                format!("{} şarkı {end}", video_ids.len())
            }
        }
    }

    fn summary_en(&self) -> String {
        match self {
            Self::Reorder { moves, .. } => format!("{} song(s) will change place", moves.len()),
            Self::AddTracks { tracks, .. } => format!("{} song(s) will be added", tracks.len()),
            Self::RemoveTracks { tracks, .. } => {
                format!("{} song(s) will be removed", tracks.len())
            }
            Self::MoveTracks {
                source_playlist_title,
                target_playlist_title,
                tracks,
                ..
            } => format!(
                "{} song(s) will move from '{source_playlist_title}' to '{target_playlist_title}'",
                tracks.len()
            ),
            Self::CreatePlaylist { tracks, .. } => {
                format!("A new playlist with {} song(s)", tracks.len())
            }
            Self::MoveToNewPlaylist {
                source_playlist_title,
                tracks,
                ..
            } => format!(
                "A new playlist will be made and {} song(s) will move there from '{source_playlist_title}'",
                tracks.len()
            ),
            Self::UpdatePlaylistMeta { .. } => {
                format!("Will change: {}", self.edited_fields(ResolvedLang::En))
            }
            Self::DeletePlaylist { .. } => "The playlist will be deleted for good".to_string(),
            Self::UpgradeTracks { upgrades, .. } => format!(
                "{} song(s) will be replaced with the official version",
                upgrades.len()
            ),
            Self::RestoreSnapshot { .. } => {
                "The playlist will go back to how it was in the backup".to_string()
            }
            Self::SetLikeStatus { liked: true, .. } => "Will be added to liked songs".to_string(),
            Self::SetLikeStatus { .. } => "Will be removed from liked songs".to_string(),
            Self::SetLikeStatusBatch {
                video_ids, liked, ..
            } => {
                let end = if *liked { "added to" } else { "removed from" };
                format!("{} song(s) will be {end} liked songs", video_ids.len())
            }
        }
    }

    fn edited_fields(&self, lang: ResolvedLang) -> String {
        let Self::UpdatePlaylistMeta {
            title,
            description,
            privacy,
            ..
        } = self
        else {
            return String::new();
        };
        [
            (title.is_some(), txt(lang, "ad", "name")),
            (description.is_some(), txt(lang, "açıklama", "description")),
            (privacy.is_some(), txt(lang, "gizlilik", "privacy")),
        ]
        .into_iter()
        .filter_map(|(changed, name)| changed.then_some(name))
        .collect::<Vec<_>>()
        .join(", ")
    }
}
