//! First page of a long playlist while the rest is still loading. Play only: every edit, sort
//! or export needs the whole list.

use eframe::egui;
use ytm_core::Playlist;

use crate::i18n::{Key, ResolvedLang, tr};
use crate::icons::{Icon, icon_button};
use crate::views::inspect_helpers::format_duration;

const ROW_HEIGHT: f32 = 22.0;

/// Returns the row the person asked to play.
pub(crate) fn show(ui: &mut egui::Ui, lang: ResolvedLang, page: &Playlist) -> Option<usize> {
    ui.horizontal(|ui| {
        ui.spinner();
        ui.heading(&page.title);
    });
    let count = page.tracks.len().to_string();
    ui.weak(tr(lang, Key::PlaylistPartialFmt).replace("{}", &count));
    ui.separator();

    let mut play = None;
    egui::ScrollArea::vertical()
        .id_salt("playlist_preview_scroll")
        .auto_shrink([false, false])
        .show_rows(ui, ROW_HEIGHT, page.tracks.len(), |ui, range| {
            for idx in range {
                let track = &page.tracks[idx];
                let line = ui.horizontal(|ui| {
                    let label = tr(lang, Key::PlayerPlay);
                    if icon_button(ui, Icon::Play, 12.0, true, label).clicked() {
                        play = Some(idx);
                    }
                    if let Some(secs) = track.duration_sec {
                        ui.weak(format_duration(u64::from(secs)));
                    }
                    let artists: Vec<&str> =
                        track.artists.iter().map(|a| a.name.as_str()).collect();
                    let text = format!("{} · {}", track.title, artists.join(", "));
                    let row = egui::Label::new(text)
                        .truncate()
                        .sense(egui::Sense::click());
                    let title = ui.add(row);
                    crate::play_ahead::mark(&title, &track.video_id);
                    if title.double_clicked() {
                        play = Some(idx);
                    }
                });
                crate::play_ahead::mark(&line.response, &track.video_id);
            }
        });
    play
}
