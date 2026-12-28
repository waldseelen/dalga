//! Remaining Settings sections (Playback, Downloads, Radio, Integrations, System).

use eframe::egui;

use super::SettingsSectionsCtx;
use crate::i18n::{Key, tr, txt};
use crate::icons::Icon;
use crate::state::WindowCloseAction;
use crate::tokens;
use crate::views::buttons;
use crate::views::settings_diagnostics::render_logs_section;
use crate::views::tool_frame::{setting_row, status_notice};

pub(super) fn render_playback(ui: &mut egui::Ui, s: &mut SettingsSectionsCtx<'_>) {
    setting_row(
        ui,
        s.pal,
        tr(s.lang, Key::SettingsTrayEnabled),
        Some(txt(
            s.lang,
            "Sistem tepsisinde Dalga simgesini gösterir.",
            "Keeps a Dalga icon in the system tray.",
        )),
        |ui| {
            ui.checkbox(&mut s.cfg.tray_enabled, "");
        },
    );
    let tray_on = s.cfg.tray_enabled;
    setting_row(
        ui,
        s.pal,
        tr(s.lang, Key::SettingsCloseAction),
        Some(txt(
            s.lang,
            "Kapat düğmesine basıldığında yapılacak işlem.",
            "What happens when you close the main window.",
        )),
        |ui| {
            ui.add_enabled_ui(tray_on, |ui| {
                egui::ComboBox::from_id_salt("close_action_combo")
                    .selected_text(match s.cfg.close_action {
                        WindowCloseAction::Quit => tr(s.lang, Key::CloseActionQuit),
                        WindowCloseAction::HideToTray => tr(s.lang, Key::CloseActionHideToTray),
                        WindowCloseAction::Minimize => tr(s.lang, Key::CloseActionMinimize),
                        WindowCloseAction::HideWindow => tr(s.lang, Key::CloseActionHideWindow),
                    })
                    .show_ui(ui, |ui| {
                        ui.selectable_value(
                            &mut s.cfg.close_action,
                            WindowCloseAction::Quit,
                            tr(s.lang, Key::CloseActionQuit),
                        );
                        ui.selectable_value(
                            &mut s.cfg.close_action,
                            WindowCloseAction::HideToTray,
                            tr(s.lang, Key::CloseActionHideToTray),
                        );
                        ui.selectable_value(
                            &mut s.cfg.close_action,
                            WindowCloseAction::Minimize,
                            tr(s.lang, Key::CloseActionMinimize),
                        );
                        ui.selectable_value(
                            &mut s.cfg.close_action,
                            WindowCloseAction::HideWindow,
                            tr(s.lang, Key::CloseActionHideWindow),
                        );
                    });
            });
        },
    );
    setting_row(
        ui,
        s.pal,
        tr(s.lang, Key::MiniPlayerOpacityIdle),
        Some(txt(
            s.lang,
            "İmleç dışarıdayken mini oynatıcıyı hafifçe saydamlaştırır.",
            "Gently fades the mini player when idle.",
        )),
        |ui| {
            ui.checkbox(&mut s.cfg.mini_player_opacity_on_idle, "");
        },
    );
    setting_row(
        ui,
        s.pal,
        txt(
            s.lang,
            "Mini oynatıcıda şarkı sözleri",
            "Mini player lyrics",
        ),
        Some(txt(
            s.lang,
            "Mini oynatıcıda geçerli ve sonraki senkron satırı gösterir.",
            "Shows the current and next synced lyric line in the mini player.",
        )),
        |ui| {
            ui.checkbox(&mut s.cfg.mini_player_lyrics_strip, "");
        },
    );
    setting_row(
        ui,
        s.pal,
        txt(s.lang, "Bildirimler", "Notifications"),
        Some(txt(
            s.lang,
            "Şarkı değişikliklerinde masaüstü bildirimi gösterir.",
            "Shows desktop notifications on track changes.",
        )),
        |ui| {
            ui.checkbox(&mut s.cfg.notifications_enabled, "");
        },
    );
    setting_row(
        ui,
        s.pal,
        tr(s.lang, Key::SettingsBrowserLabel),
        Some(txt(
            s.lang,
            "Bağlantıları açmak için tercih edilen harici tarayıcı.",
            "Browser used when opening links externally.",
        )),
        |ui| {
            let cur = s
                .cfg
                .preferred_external_browser
                .as_deref()
                .unwrap_or(tr(s.lang, Key::SettingsBrowserDefault));
            egui::ComboBox::from_id_salt("settings_ext_browser")
                .selected_text(cur)
                .show_ui(ui, |ui| {
                    if ui
                        .selectable_label(
                            s.cfg.preferred_external_browser.is_none(),
                            tr(s.lang, Key::SettingsBrowserDefault),
                        )
                        .clicked()
                    {
                        s.cfg.preferred_external_browser = None;
                    }
                    for b in ["brave", "firefox", "chromium", "google-chrome", "msedge"] {
                        if ui
                            .selectable_label(
                                s.cfg.preferred_external_browser.as_deref() == Some(b),
                                b,
                            )
                            .clicked()
                        {
                            s.cfg.preferred_external_browser = Some(b.to_string());
                        }
                    }
                });
        },
    );
}

pub(super) fn render_downloads(ui: &mut egui::Ui, s: &mut SettingsSectionsCtx<'_>) {
    setting_row(
        ui,
        s.pal,
        txt(
            s.lang,
            "İndirme konumu ve kalite",
            "Download folder and format",
        ),
        Some(txt(
            s.lang,
            "Klasör ve format seçimi İndirmeler sayfasındaki seçenekler panelinden yapılır.",
            "Output folder and format options are configured directly in the Downloads page.",
        )),
        |ui| {
            if buttons::secondary(ui, s.pal, None, tr(s.lang, Key::DlSystemCheckBtn), true)
                .clicked()
            {
                *s.open_system_check = true;
            }
        },
    );
}

pub(super) fn render_radio(ui: &mut egui::Ui, s: &mut SettingsSectionsCtx<'_>) {
    setting_row(
        ui,
        s.pal,
        tr(s.lang, Key::SettingsAllowLanStreams),
        Some(tr(s.lang, Key::SettingsAllowLanWarning)),
        |ui| {
            ui.checkbox(&mut s.cfg.allow_lan_streams, "");
        },
    );
    if s.cfg.allow_lan_streams {
        status_notice(
            ui,
            Icon::Warn,
            s.pal.status_warn,
            tr(s.lang, Key::SettingsAllowLanWarning),
        );
        ui.add_space(tokens::SPACE_SM);
    }
}

pub(super) fn render_integrations(ui: &mut egui::Ui, s: &mut SettingsSectionsCtx<'_>) {
    setting_row(
        ui,
        s.pal,
        tr(s.lang, Key::SettingsFastMode),
        Some(txt(
            s.lang,
            "Önbellekteki sanatçı etiketlerini önce kullanır.",
            "Reuses cached artist tags before calling external APIs.",
        )),
        |ui| {
            ui.checkbox(&mut s.cfg.enrichment.artist_cache_first, "");
        },
    );
    setting_row(
        ui,
        s.pal,
        tr(s.lang, Key::SettingsDeezerFallback),
        None,
        |ui| {
            ui.checkbox(&mut s.cfg.enrichment.enable_deezer_fallback, "");
        },
    );
    setting_row(
        ui,
        s.pal,
        tr(s.lang, Key::SettingsListenBrainzFallback),
        None,
        |ui| {
            ui.checkbox(&mut s.cfg.enrichment.enable_listenbrainz_fallback, "");
        },
    );
    setting_row(
        ui,
        s.pal,
        tr(s.lang, Key::SettingsLastfmKey),
        Some(txt(
            s.lang,
            "Maskeli olarak saklanır; arayüzde düz metin gösterilmez.",
            "Stored masked and never displayed in plain text.",
        )),
        |ui| {
            let mut lfm = s.cfg.enrichment.lastfm_api_key.clone().unwrap_or_default();
            let w = ui.available_width().clamp(120.0, 220.0);
            if ui
                .add(
                    egui::TextEdit::singleline(&mut lfm)
                        .id_salt("settings_lastfm_api_key")
                        .password(true)
                        .desired_width(w),
                )
                .changed()
            {
                s.cfg.enrichment.lastfm_api_key =
                    (!lfm.trim().is_empty()).then(|| lfm.trim().to_string());
            }
        },
    );

    egui::CollapsingHeader::new(tr(s.lang, Key::SettingsProtocolHeading))
        .id_salt("settings_protocol_advanced")
        .default_open(false)
        .show(ui, |ui| {
            setting_row(
                ui,
                s.pal,
                "hl",
                Some(txt(
                    s.lang,
                    "YouTube Music dil kodu",
                    "YouTube Music language code",
                )),
                |ui| {
                    ui.add(egui::TextEdit::singleline(&mut s.cfg.innertube.hl).desired_width(64.0));
                },
            );
            setting_row(
                ui,
                s.pal,
                "gl",
                Some(txt(
                    s.lang,
                    "YouTube Music bölge kodu",
                    "YouTube Music region code",
                )),
                |ui| {
                    if ui
                        .add(
                            egui::TextEdit::singleline(&mut s.cfg.innertube.gl).desired_width(64.0),
                        )
                        .changed()
                    {
                        s.cfg.innertube.gl = s.cfg.innertube.gl.to_ascii_uppercase();
                    }
                },
            );
            setting_row(
                ui,
                s.pal,
                txt(s.lang, "Parça boyutu", "Chunk size"),
                Some(txt(
                    s.lang,
                    "Bir istekteki öğe sayısı (1–50)",
                    "Items per request (1–50)",
                )),
                |ui| {
                    ui.add(
                        egui::DragValue::new(&mut s.cfg.innertube.mutation_chunk_size)
                            .range(1..=50),
                    );
                },
            );
            setting_row(
                ui,
                s.pal,
                txt(s.lang, "Bekleme (ms)", "Delay (ms)"),
                Some(txt(
                    s.lang,
                    "İstekler arası bekleme",
                    "Pause between requests",
                )),
                |ui| {
                    ui.add(
                        egui::DragValue::new(&mut s.cfg.innertube.mutation_delay_ms)
                            .range(0..=5000),
                    );
                },
            );
            setting_row(
                ui,
                s.pal,
                txt(s.lang, "En çok sayfa", "Max pages"),
                Some(txt(
                    s.lang,
                    "Bir listede okunacak sayfa sınırı",
                    "Page limit when reading a playlist",
                )),
                |ui| {
                    ui.add(
                        egui::DragValue::new(&mut s.cfg.innertube.max_pagination_pages)
                            .range(5..=2000),
                    );
                },
            );
        });
}

pub(super) fn render_system(ui: &mut egui::Ui, s: &mut SettingsSectionsCtx<'_>) {
    setting_row(
        ui,
        s.pal,
        txt(s.lang, "Bağımlılıklar", "Dependencies"),
        Some("mpv, yt-dlp, ffmpeg, deno"),
        |ui| {
            if buttons::secondary(ui, s.pal, None, tr(s.lang, Key::DlSystemCheckBtn), true)
                .clicked()
            {
                *s.open_system_check = true;
            }
        },
    );
    ui.add_space(tokens::SPACE_SM);
    render_logs_section(ui, s.lang, s.pal, s.cfg, s.cmd_tx);
    ui.add_space(tokens::SPACE_LG);
    crate::shortcuts::show_shortcuts_table(ui, s.lang);
}
