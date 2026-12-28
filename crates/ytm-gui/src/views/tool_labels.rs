//! Plain-language names for values the Studio tools show.

use ytm_core::PlaylistPrivacy;
use ytm_ops::{HealthIssueKind, SetAlgebraOp, SortDirection, SortField};

use crate::i18n::{ResolvedLang, txt};

#[must_use]
pub(crate) const fn sort_field(lang: ResolvedLang, field: SortField) -> &'static str {
    match field {
        SortField::Artist => txt(lang, "Sanatçı", "Artist"),
        SortField::Album => txt(lang, "Albüm", "Album"),
        SortField::Title => txt(lang, "Şarkı adı", "Title"),
        SortField::Duration => txt(lang, "Süre", "Duration"),
        SortField::Year => txt(lang, "Yıl", "Year"),
        SortField::Genre => txt(lang, "Tür", "Genre"),
        SortField::Type => txt(lang, "Kayıt türü", "Recording type"),
        SortField::Shuffle => txt(lang, "Karışık", "Shuffle"),
    }
}

/// The direction in the words of the field it sorts.
#[must_use]
pub(crate) const fn sort_direction(
    lang: ResolvedLang,
    field: SortField,
    direction: SortDirection,
) -> &'static str {
    match (field, direction) {
        (SortField::Duration, SortDirection::Asc) => txt(lang, "Kısadan uzuna", "Shortest first"),
        (SortField::Duration, SortDirection::Desc) => txt(lang, "Uzundan kısaya", "Longest first"),
        (SortField::Year, SortDirection::Asc) => txt(lang, "Eskiden yeniye", "Oldest first"),
        (SortField::Year, SortDirection::Desc) => txt(lang, "Yeniden eskiye", "Newest first"),
        (_, SortDirection::Asc) => "A → Z",
        (_, SortDirection::Desc) => "Z → A",
    }
}

#[must_use]
pub(crate) fn health_issue(lang: ResolvedLang, kind: &HealthIssueKind) -> String {
    match kind {
        HealthIssueKind::Deleted => txt(lang, "Silinmiş", "Deleted").to_string(),
        HealthIssueKind::Private => txt(lang, "Gizli", "Private").to_string(),
        HealthIssueKind::RegionBlocked => {
            txt(lang, "Ülkenizde kapalı", "Blocked in your region").to_string()
        }
        HealthIssueKind::Unplayable(why) if why.trim().is_empty() => {
            txt(lang, "Çalınamıyor", "Unplayable").to_string()
        }
        HealthIssueKind::Unplayable(why) => {
            format!("{}: {why}", txt(lang, "Çalınamıyor", "Unplayable"))
        }
        HealthIssueKind::MissingSetVideoId => txt(
            lang,
            "Listeden kaldırılamıyor, listeyi yenileyin",
            "Cannot be removed, refresh the playlist",
        )
        .to_string(),
    }
}

/// Name suggested for a new playlist made from a comparison.
#[must_use]
pub(crate) fn set_result_title(lang: ResolvedLang, op: SetAlgebraOp, a: &str, b: &str) -> String {
    match (op, lang) {
        (SetAlgebraOp::Diff, ResolvedLang::Tr) => format!("{a} ({b} dışında)"),
        (SetAlgebraOp::Diff, ResolvedLang::En) => format!("{a} (not in {b})"),
        (SetAlgebraOp::Intersect, ResolvedLang::Tr) => format!("{a} ve {b} ortak"),
        (SetAlgebraOp::Intersect, ResolvedLang::En) => format!("{a} and {b} in common"),
        (SetAlgebraOp::Merge, _) => format!("{a} + {b}"),
    }
}

/// Why a backup was taken, from the reason stored with it.
#[must_use]
pub(crate) fn backup_reason(lang: ResolvedLang, reason: &str) -> &str {
    if reason.starts_with("pre-restore") {
        txt(lang, "geri yüklemeden önce", "before a restore")
    } else if reason == "pre-delete" {
        txt(lang, "silmeden önce", "before deletion")
    } else if reason.starts_with("pre-") {
        txt(lang, "değişiklikten önce", "before a change")
    } else if reason == "backup" {
        txt(lang, "elle alınan yedek", "manual backup")
    } else {
        reason
    }
}

/// Why results of a playlist cannot be turned into changes.
#[must_use]
pub(crate) const fn not_editable(lang: ResolvedLang, incomplete: bool) -> &'static str {
    if incomplete {
        txt(
            lang,
            "Liste eksik yüklendi. Değiştirmek için önce listeyi yenileyin.",
            "This playlist loaded only in part. Refresh it before changing it.",
        )
    } else {
        txt(
            lang,
            "Bu listeyi düzenleyemezsiniz. Sonuçları yalnızca görebilirsiniz.",
            "You cannot edit this playlist. The results are for viewing only.",
        )
    }
}

#[must_use]
pub(crate) const fn privacy_label(lang: ResolvedLang, privacy: PlaylistPrivacy) -> &'static str {
    match privacy {
        PlaylistPrivacy::Public => txt(lang, "Herkese açık", "Public"),
        PlaylistPrivacy::Unlisted => txt(lang, "Liste dışı", "Unlisted"),
        PlaylistPrivacy::Private => txt(lang, "Gizli", "Private"),
    }
}

/// Notice after songs were queued for copying to one playlist.
#[must_use]
pub(crate) fn copy_notice(lang: ResolvedLang, count: usize, target: &str) -> String {
    match lang {
        ResolvedLang::Tr => {
            format!("{count} şarkının '{target}' listesine kopyalanması Değişiklikler'e eklendi.")
        }
        ResolvedLang::En => format!("Added a copy of {count} song(s) to '{target}' to Changes."),
    }
}

/// Notice after songs were queued for moving to one playlist.
#[must_use]
pub(crate) fn move_notice(lang: ResolvedLang, count: usize, target: &str) -> String {
    match lang {
        ResolvedLang::Tr => {
            format!("{count} şarkının '{target}' listesine taşınması Değişiklikler'e eklendi.")
        }
        ResolvedLang::En => format!("Added a move of {count} song(s) to '{target}' to Changes."),
    }
}
