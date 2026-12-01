//! Phase 5.6 Watch workspace: stream video URLs via the single mpv instance + yt-dlp (K3, W-D4).

use eframe::egui::{self, RichText};

use crate::app::YtmGuiApp;
use crate::i18n::{Key, tr};
use crate::icons::{Icon, paint_icon};
use crate::media_dl_state::WatchQuality;
use crate::state::WorkerCmd;

/// Render the Watch workspace (Task 5.6.4).
pub fn show(ui: &mut egui::Ui, app: &mut YtmGuiApp) {
    let lang = app.lang();
    ui.horizontal(|ui| {
        paint_icon(ui, Icon::Monitor, 16.0, ui.visuals().selection.stroke.color);
        ui.heading(tr(lang, Key::WatchTitle));
    });
    ui.separator();

    ui.label(RichText::new(tr(lang, Key::WatchSubtitle)).color(ui.visuals().weak_text_color()));
    ui.add_space(8.0);

    ui.horizontal_wrapped(|ui| {
        let resp = ui.add(
            egui::TextEdit::singleline(&mut app.watch_ui.url_input)
                .hint_text(tr(lang, Key::WatchUrlHint))
                .desired_width(380.0),
        );
        let enter = resp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));

        egui::ComboBox::from_id_salt("watch_quality_combo")
            .selected_text(app.watch_ui.quality.label())
            .show_ui(ui, |ui| {
                for q in WatchQuality::ALL {
                    ui.selectable_value(&mut app.watch_ui.quality, q, q.label());
                }
            });

        let url = app.watch_ui.url_input.trim().to_string();
        if ui
            .add_enabled(
                !url.is_empty() && !app.watch_ui.resolving,
                egui::Button::new(tr(lang, Key::WatchPlayBtn)),
            )
            .clicked()
            || (enter && !url.is_empty() && !app.watch_ui.resolving)
        {
            app.watch_ui.resolving = true;
            let _ = app.cmd_tx.send(WorkerCmd::WatchOpen {
                url,
                add_to_queue: false,
            });
        } else if ui
            .add_enabled(
                !url.is_empty() && !app.watch_ui.resolving,
                egui::Button::new(tr(lang, Key::WatchQueueBtn)),
            )
            .clicked()
        {
            app.watch_ui.resolving = true;
            let _ = app.cmd_tx.send(WorkerCmd::WatchOpen {
                url,
                add_to_queue: true,
            });
        }
    });

    if app.watch_ui.resolving {
        ui.add_space(6.0);
        ui.horizontal(|ui| {
            ui.spinner();
            ui.label(tr(lang, Key::PlayerLoading));
        });
    }
}
