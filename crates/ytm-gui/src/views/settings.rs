use std::sync::mpsc::Sender;

use eframe::egui;

use crate::contracts::{AccentPalette, ThemeMode, UiLang};
use crate::i18n::{Key, ResolvedLang, tr};
use crate::icons::Icon;
use crate::state::{AppMode, GuiAppConfig, MutationPolicy, WindowCloseAction, WorkerCmd};
use crate::theme::Palette;
use crate::views::layout_helpers::{centered_container, page_header, section_card};
use crate::views::settings_diagnostics::{SettingsSubTab, render_changelog_tab, render_logs_tab};

/// Dedicated Settings panel editing `config.toml` governance, appearance, changelog, and logs.
pub fn show(
    ui: &mut egui::Ui,
    lang: ResolvedLang,
    pal: &Palette,
    cfg: &mut GuiAppConfig,
    cmd_tx: &Sender<WorkerCmd>,
    open_mode_picker: &mut bool,
    ui_scale: &mut f32,
) -> bool {
    let mut open_system_check = false;
    let tab_id = egui::Id::new("dalga_settings_sub_tab");
    let mut active_sub = ui.ctx().data_mut(|d| {
        d.get_temp::<SettingsSubTab>(tab_id)
            .unwrap_or(SettingsSubTab::General)
    });

    centered_container(ui, crate::tokens::CONTENT_MAX_FORM, |ui| {
        page_header(
            ui,
            pal,
            Some(Icon::Settings),
            tr(lang, Key::SettingsTitle),
            |ui| {
                if active_sub == SettingsSubTab::General
                    && ui
                        .add(
                            egui::Button::new(
                                egui::RichText::new(tr(lang, Key::SettingsSave))
                                    .color(pal.accent_text)
                                    .strong(),
                            )
                            .fill(pal.accent_primary),
                        )
                        .clicked()
                {
                    let _ = cmd_tx.send(WorkerCmd::UpdateGuiConfig(cfg.clone()));
                }
                if ui
                    .button(tr(lang, Key::DlSystemCheckBtn))
                    .on_hover_text("Check mpv, yt-dlp, ffmpeg, deno")
                    .clicked()
                {
                    open_system_check = true;
                }
            },
        );
        ui.horizontal_wrapped(|ui| {
            ui.selectable_value(
                &mut active_sub,
                SettingsSubTab::General,
                tr(lang, Key::SettingsTabGeneral),
            );
            ui.selectable_value(
                &mut active_sub,
                SettingsSubTab::Changelog,
                tr(lang, Key::SettingsTabChangelog),
            );
            ui.selectable_value(
                &mut active_sub,
                SettingsSubTab::Logs,
                tr(lang, Key::SettingsTabLogs),
            );
        });
        ui.ctx().data_mut(|d| d.insert_temp(tab_id, active_sub));
        ui.add_space(4.0);
        ui.separator();
        ui.add_space(6.0);

        match active_sub {
            SettingsSubTab::Changelog => {
                render_changelog_tab(ui, lang);
            }
            SettingsSubTab::Logs => {
                render_logs_tab(ui, lang, cfg, cmd_tx);
            }
            SettingsSubTab::General => {
                egui::ScrollArea::vertical()
                    .id_salt("settings_panel_scroll")
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        render_general_cards(ui, lang, pal, cfg, open_mode_picker, ui_scale);
                    });
            }
        }
    });
    open_system_check
}

fn render_general_cards(
    ui: &mut egui::Ui,
    lang: ResolvedLang,
    pal: &Palette,
    cfg: &mut GuiAppConfig,
    open_mode_picker: &mut bool,
    ui_scale: &mut f32,
) {
    section_card(ui, Some(tr(lang, Key::SettingsAppMode)), pal, |ui| {
        ui.horizontal(|ui| {
            let current = match cfg.app_mode {
                Some(AppMode::Radio) => tr(lang, Key::ModeRadio),
                Some(AppMode::LocalMusic) => tr(lang, Key::ModeLocal),
                Some(AppMode::YouTubeMusic) => tr(lang, Key::ModeYt),
                Some(AppMode::WatchDownload) => tr(lang, Key::ModeWatch),
                None => tr(lang, Key::SettingsAppModeUnset),
            };
            ui.label(current);
            if ui.button(tr(lang, Key::SettingsAppModeChange)).clicked() {
                *open_mode_picker = true;
            }
        });
    });
    ui.add_space(10.0);

    section_card(ui, Some(tr(lang, Key::SettingsRadioHeading)), pal, |ui| {
        ui.checkbox(
            &mut cfg.allow_lan_streams,
            tr(lang, Key::SettingsAllowLanStreams),
        );
        ui.label(
            egui::RichText::new(tr(lang, Key::SettingsAllowLanWarning)).color(pal.status_warn),
        );
    });
    ui.add_space(10.0);

    section_card(ui, Some(tr(lang, Key::SettingsRibbonHeading)), pal, |ui| {
        ui.horizontal_wrapped(|ui| {
            ui.label(format!("{}:", tr(lang, Key::SettingsLangLabel)));
            ui.radio_value(&mut cfg.ui_lang, UiLang::System, tr(lang, Key::LangSystem));
            ui.radio_value(&mut cfg.ui_lang, UiLang::En, tr(lang, Key::LangEnglish));
            ui.radio_value(&mut cfg.ui_lang, UiLang::Tr, tr(lang, Key::LangTurkish));
        });
        ui.horizontal_wrapped(|ui| {
            ui.label(format!("{}:", tr(lang, Key::ThemeModeLabel)));
            ui.radio_value(
                &mut cfg.theme_mode,
                ThemeMode::System,
                tr(lang, Key::ThemeSystem),
            );
            ui.radio_value(
                &mut cfg.theme_mode,
                ThemeMode::Dark,
                tr(lang, Key::ThemeDark),
            );
            ui.radio_value(
                &mut cfg.theme_mode,
                ThemeMode::Light,
                tr(lang, Key::ThemeLight),
            );
        });
        ui.horizontal_wrapped(|ui| {
            ui.label(format!("{}:", tr(lang, Key::AccentLabel)));
            ui.radio_value(
                &mut cfg.accent_palette,
                AccentPalette::Emerald,
                tr(lang, Key::AccentEmerald),
            );
            ui.radio_value(
                &mut cfg.accent_palette,
                AccentPalette::Gold,
                tr(lang, Key::AccentGold),
            );
            ui.radio_value(
                &mut cfg.accent_palette,
                AccentPalette::YtmPink,
                tr(lang, Key::AccentYtmPink),
            );
        });
        ui.checkbox(&mut cfg.dynamic_accent, tr(lang, Key::DynamicAccentLabel));
        ui.checkbox(
            &mut cfg.greetings_enabled,
            tr(lang, Key::SettingsGreetingsToggle),
        );
        ui.horizontal(|ui| {
            ui.label(tr(lang, Key::SettingsTickerSpeed));
            ui.add(egui::DragValue::new(&mut cfg.ticker_speed).range(16.0..=160.0));
        });
        ui.horizontal_wrapped(|ui| {
            ui.label(format!("{}:", tr(lang, Key::SettingsUiScale)));
            for choice in crate::gui_config::UI_SCALE_CHOICES {
                let label = format!("{}%", (choice * 100.0).round());
                let selected = (*ui_scale - choice).abs() < 0.01;
                if ui.selectable_label(selected, label).clicked() {
                    *ui_scale = choice;
                }
            }
            ui.weak(tr(lang, Key::SettingsUiScaleHint));
        });
        ui.checkbox(
            &mut cfg.reduced_motion,
            tr(lang, Key::SettingsReducedMotion),
        );
        ui.horizontal(|ui| {
            ui.label(tr(lang, Key::SettingsBrowserLabel));
            let cur = cfg
                .preferred_external_browser
                .as_deref()
                .unwrap_or(tr(lang, Key::SettingsBrowserDefault));
            egui::ComboBox::from_id_salt("settings_ext_browser")
                .selected_text(cur)
                .show_ui(ui, |ui| {
                    if ui
                        .selectable_label(
                            cfg.preferred_external_browser.is_none(),
                            tr(lang, Key::SettingsBrowserDefault),
                        )
                        .clicked()
                    {
                        cfg.preferred_external_browser = None;
                    }
                    for b in ["brave", "firefox", "chromium", "google-chrome", "msedge"] {
                        if ui
                            .selectable_label(
                                cfg.preferred_external_browser.as_deref() == Some(b),
                                b,
                            )
                            .clicked()
                        {
                            cfg.preferred_external_browser = Some(b.to_string());
                        }
                    }
                });
        });
    });
    ui.add_space(10.0);

    section_card(ui, Some(tr(lang, Key::SettingsTrayHeading)), pal, |ui| {
        ui.checkbox(&mut cfg.tray_enabled, tr(lang, Key::SettingsTrayEnabled));
        ui.add_enabled_ui(cfg.tray_enabled, |ui| {
            ui.horizontal(|ui| {
                ui.label(tr(lang, Key::SettingsCloseAction));
                egui::ComboBox::from_id_salt("close_action_combo")
                    .selected_text(match cfg.close_action {
                        WindowCloseAction::Quit => tr(lang, Key::CloseActionQuit),
                        WindowCloseAction::HideToTray => tr(lang, Key::CloseActionHideToTray),
                        WindowCloseAction::Minimize => tr(lang, Key::CloseActionMinimize),
                        WindowCloseAction::HideWindow => tr(lang, Key::CloseActionHideWindow),
                    })
                    .show_ui(ui, |ui| {
                        ui.selectable_value(
                            &mut cfg.close_action,
                            WindowCloseAction::Quit,
                            tr(lang, Key::CloseActionQuit),
                        );
                        ui.selectable_value(
                            &mut cfg.close_action,
                            WindowCloseAction::HideToTray,
                            tr(lang, Key::CloseActionHideToTray),
                        );
                        ui.selectable_value(
                            &mut cfg.close_action,
                            WindowCloseAction::Minimize,
                            tr(lang, Key::CloseActionMinimize),
                        );
                        ui.selectable_value(
                            &mut cfg.close_action,
                            WindowCloseAction::HideWindow,
                            tr(lang, Key::CloseActionHideWindow),
                        );
                    });
            });
        });
        ui.checkbox(
            &mut cfg.mini_player_opacity_on_idle,
            tr(lang, Key::MiniPlayerOpacityIdle),
        );
    });
    ui.add_space(10.0);

    section_card(ui, Some(tr(lang, Key::SettingsSafetyHeading)), pal, |ui| {
        ui.horizontal_wrapped(|ui| {
            ui.radio_value(
                &mut cfg.mutation_policy,
                MutationPolicy::StrictLock,
                tr(lang, Key::SettingsStrictLock),
            );
            ui.radio_value(
                &mut cfg.mutation_policy,
                MutationPolicy::QuickLike,
                tr(lang, Key::SettingsQuickLike),
            );
        });
        ui.checkbox(
            &mut cfg.auto_refresh_browser_cookies,
            tr(lang, Key::SettingsAutoRefreshCookies),
        );
    });
    ui.add_space(10.0);

    section_card(
        ui,
        Some(tr(lang, Key::SettingsProtocolHeading)),
        pal,
        |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.label("hl:");
                ui.add(egui::TextEdit::singleline(&mut cfg.innertube.hl).desired_width(60.0));
                ui.label("gl:");
                if ui
                    .add(egui::TextEdit::singleline(&mut cfg.innertube.gl).desired_width(60.0))
                    .changed()
                {
                    cfg.innertube.gl = cfg.innertube.gl.to_ascii_uppercase();
                }
                ui.separator();
                ui.label("Chunk:");
                ui.add(egui::DragValue::new(&mut cfg.innertube.mutation_chunk_size).range(1..=50));
                ui.label("Delay (ms):");
                ui.add(egui::DragValue::new(&mut cfg.innertube.mutation_delay_ms).range(0..=5000));
                ui.label("Max pages:");
                ui.add(
                    egui::DragValue::new(&mut cfg.innertube.max_pagination_pages).range(5..=2000),
                );
            });
        },
    );
    ui.add_space(10.0);

    section_card(ui, Some(tr(lang, Key::SettingsEnrichHeading)), pal, |ui| {
        ui.checkbox(
            &mut cfg.enrichment.artist_cache_first,
            tr(lang, Key::SettingsFastMode),
        );
        ui.checkbox(
            &mut cfg.enrichment.enable_deezer_fallback,
            tr(lang, Key::SettingsDeezerFallback),
        );
        ui.checkbox(
            &mut cfg.enrichment.enable_listenbrainz_fallback,
            tr(lang, Key::SettingsListenBrainzFallback),
        );
        ui.horizontal(|ui| {
            ui.label(tr(lang, Key::SettingsLastfmKey));
            let mut lfm = cfg.enrichment.lastfm_api_key.clone().unwrap_or_default();
            if ui
                .add(
                    egui::TextEdit::singleline(&mut lfm)
                        .password(true)
                        .desired_width(240.0),
                )
                .changed()
            {
                cfg.enrichment.lastfm_api_key =
                    (!lfm.trim().is_empty()).then(|| lfm.trim().to_string());
            }
        });
    });
    ui.add_space(10.0);

    section_card(ui, None, pal, |ui| {
        crate::shortcuts::show_shortcuts_table(ui, lang);
    });
    ui.add_space(16.0);
}
