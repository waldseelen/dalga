//! First page of a long playlist while the rest is still loading. Play only: every edit, sort
//! or export needs the whole list.

use eframe::egui;
use ytm_core::Playlist;

use crate::contracts::AccentPalette;
use crate::i18n::{Key, ResolvedLang, tr};
use crate::theme::Palette;
use crate::tokens;
use crate::views::inspect_helpers::fmt_duration_buf;
use crate::views::layout_helpers::centered_container;
use crate::views::track_row::{
    RowPlayState, TrackRowAction, TrackRowFields, TrackRowInput, track_row, track_row_header,
};
use crate::views::track_row_scroll::scroll_rows_with_clearance;

/// Returns the row the person asked to play.
pub(crate) fn show(ui: &mut egui::Ui, lang: ResolvedLang, page: &Playlist) -> Option<usize> {
    let pal = if ui.visuals().dark_mode {
        Palette::ultra_dark(AccentPalette::Emerald)
    } else {
        Palette::light(AccentPalette::Emerald)
    };
    let fields = TrackRowFields::default();
    let mut play = None;

    centered_container(ui, tokens::CONTENT_MAX_PAGE, |ui| {
        ui.horizontal(|ui| {
            ui.spinner();
            ui.label(
                egui::RichText::new(&page.title)
                    .font(egui::FontId::new(
                        tokens::FONT_PAGE_TITLE,
                        crate::fonts::semibold_family(),
                    ))
                    .color(pal.text_primary),
            );
        });
        let count = page.tracks.len().to_string();
        ui.label(
            egui::RichText::new(tr(lang, Key::PlaylistPartialFmt).replace("{}", &count))
                .font(egui::FontId::proportional(tokens::FONT_SMALL))
                .color(pal.text_muted),
        );
        ui.add_space(tokens::SPACE_SM);
        track_row_header(ui, &pal, lang, fields, true);

        scroll_rows_with_clearance(
            ui,
            "playlist_preview_scroll",
            fields.row_height(),
            page.tracks.len(),
            None,
            tokens::PLAYER_CLEARANCE,
            |ui, range| {
                let mut artists = Vec::with_capacity(4);
                let mut dur_buf = [0u8; 16];
                for idx in range {
                    let track = &page.tracks[idx];
                    artists.clear();
                    for a in &track.artists {
                        artists.push(a.name.as_str());
                    }
                    let row_in = TrackRowInput {
                        id: egui::Id::new(("preview_v4", &page.id, idx, &track.video_id)),
                        number: Some(idx + 1),
                        artwork: None,
                        title: &track.title,
                        artists: &artists,
                        album: track.album.as_ref().map(|a| a.name.as_str()),
                        duration: track
                            .duration_sec
                            .map(|s| fmt_duration_buf(u64::from(s), &mut dur_buf)),
                        media_type: Some(track.music_video_type.short_label()),
                        track_id: Some(track.video_id.as_str()),
                        play_state: RowPlayState::Idle,
                        unavailable: !track.availability.is_available(),
                        selected: false,
                        fields,
                    };
                    let out = track_row(ui, &pal, lang, &row_in);
                    crate::play_ahead::mark(&out.response, &track.video_id);
                    if matches!(
                        out.action,
                        TrackRowAction::PlayPause | TrackRowAction::RowDoubleClicked
                    ) {
                        play = Some(idx);
                    }
                }
            },
        );
    });
    play
}
