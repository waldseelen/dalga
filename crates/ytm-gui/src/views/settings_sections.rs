//! Grouped sections (Account & Appearance) for the single-page scrollable Settings view.

use std::sync::mpsc::Sender;

use eframe::egui;

use super::settings_track_list::render_track_list_settings;
use crate::contracts::{AccentPalette, ThemeMode, UiLang};
use crate::i18n::{Key, ResolvedLang, tr, txt};
use crate::state::{AppMode, GuiAppConfig, MutationPolicy, WorkerCmd};
use crate::theme::Palette;
use crate::views::buttons;
use crate::views::settings_diagnostics::render_changelog_section;
use crate::views::tool_frame::{section_heading, setting_row};

#[path = "settings_sections_more.rs"]
mod more;
use more::{render_downloads, render_integrations, render_playback, render_radio, render_system};

/// Ordered Settings sections shown in the in-page navigation list.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum SettingsSection {
    #[default]
    Account,
    Appearance,
    Playback,
    Downloads,
    Radio,
    Integrations,
    System,
    About,
}

impl SettingsSection {
    pub const ALL: [Self; 8] = [
        Self::Account,
        Self::Appearance,
        Self::Playback,
        Self::Downloads,
        Self::Radio,
        Self::Integrations,
        Self::System,
        Self::About,
    ];

    #[must_use]
    pub const fn label(self, lang: ResolvedLang) -> &'static str {
        match self {
            Self::Account => txt(lang, "Hesap ve kaynak", "Account and source"),
            Self::Appearance => txt(lang, "Görünüm", "Appearance"),
            Self::Playback => txt(lang, "Oynatma", "Playback"),
            Self::Downloads => txt(lang, "İndirmeler", "Downloads"),
            Self::Radio => txt(lang, "Radyo", "Radio"),
            Self::Integrations => txt(lang, "Entegrasyonlar", "Integrations"),
            Self::System => txt(lang, "Sistem", "System"),
            Self::About => txt(lang, "Hakkında", "About"),
        }
    }
}

pub(crate) fn section_anchor_id(section: SettingsSection) -> &'static str {
    match section {
        SettingsSection::Account => "settings_sec_account",
        SettingsSection::Appearance => "settings_sec_appearance",
        SettingsSection::Playback => "settings_sec_playback",
        SettingsSection::Downloads => "settings_sec_downloads",
        SettingsSection::Radio => "settings_sec_radio",
        SettingsSection::Integrations => "settings_sec_integrations",
        SettingsSection::System => "settings_sec_system",
        SettingsSection::About => "settings_sec_about",
    }
}

pub(crate) struct SettingsSectionsCtx<'a> {
    pub lang: ResolvedLang,
    pub pal: &'a Palette,
    pub cfg: &'a mut GuiAppConfig,
    pub cmd_tx: &'a Sender<WorkerCmd>,
    pub open_mode_picker: &'a mut bool,
    pub ui_scale: &'a mut f32,
    pub open_system_check: &'a mut bool,
}

pub(crate) fn render_section(
    ui: &mut egui::Ui,
    sec: SettingsSection,
    s: &mut SettingsSectionsCtx<'_>,
) {
    section_heading(ui, s.pal, sec.label(s.lang));
    ui.add_space(crate::tokens::SPACE_SM);
    match sec {
        SettingsSection::Account => render_account(ui, s),
        SettingsSection::Appearance => render_appearance(ui, s),
        SettingsSection::Playback => render_playback(ui, s),
        SettingsSection::Downloads => render_downloads(ui, s),
        SettingsSection::Radio => render_radio(ui, s),
        SettingsSection::Integrations => render_integrations(ui, s),
        SettingsSection::System => render_system(ui, s),
        SettingsSection::About => render_changelog_section(ui, s.lang, s.pal),
    }
}

fn render_account(ui: &mut egui::Ui, s: &mut SettingsSectionsCtx<'_>) {
    let current = match s.cfg.app_mode {
        Some(AppMode::Radio) => tr(s.lang, Key::ModeRadio),
        Some(AppMode::LocalMusic) => tr(s.lang, Key::ModeLocal),
        Some(AppMode::YouTubeMusic) => tr(s.lang, Key::ModeYt),
        Some(AppMode::WatchDownload) => tr(s.lang, Key::ModeWatch),
        None => tr(s.lang, Key::SettingsAppModeUnset),
    };
    setting_row(
        ui,
        s.pal,
        tr(s.lang, Key::SettingsAppMode),
        Some(current),
        |ui| {
            if buttons::secondary(
                ui,
                s.pal,
                None,
                tr(s.lang, Key::SettingsAppModeChange),
                true,
            )
            .clicked()
            {
                *s.open_mode_picker = true;
            }
        },
    );
    setting_row(
        ui,
        s.pal,
        tr(s.lang, Key::SettingsSafetyHeading),
        Some(txt(
            s.lang,
            "Liste değişikliklerinin nasıl onaylanacağını belirler.",
            "Controls how playlist mutations are approved.",
        )),
        |ui| {
            ui.radio_value(
                &mut s.cfg.mutation_policy,
                MutationPolicy::QuickLike,
                tr(s.lang, Key::SettingsQuickLike),
            );
            ui.radio_value(
                &mut s.cfg.mutation_policy,
                MutationPolicy::StrictLock,
                tr(s.lang, Key::SettingsStrictLock),
            );
        },
    );
    setting_row(
        ui,
        s.pal,
        tr(s.lang, Key::SettingsAutoRefreshCookies),
        Some(txt(
            s.lang,
            "Oturum süresi dolduğunda tarayıcı çerezlerini yeniden dener.",
            "Retries browser cookie import when the session expires.",
        )),
        |ui| {
            ui.checkbox(&mut s.cfg.auto_refresh_browser_cookies, "");
        },
    );
}

fn render_appearance(ui: &mut egui::Ui, s: &mut SettingsSectionsCtx<'_>) {
    setting_row(
        ui,
        s.pal,
        tr(s.lang, Key::ThemeModeLabel),
        Some(txt(
            s.lang,
            "Aydınlık, karanlık veya sistem teması.",
            "Follow system or pick light or dark.",
        )),
        |ui| {
            ui.radio_value(
                &mut s.cfg.theme_mode,
                ThemeMode::Light,
                tr(s.lang, Key::ThemeLight),
            );
            ui.radio_value(
                &mut s.cfg.theme_mode,
                ThemeMode::Dark,
                tr(s.lang, Key::ThemeDark),
            );
            ui.radio_value(
                &mut s.cfg.theme_mode,
                ThemeMode::System,
                tr(s.lang, Key::ThemeSystem),
            );
        },
    );
    setting_row(
        ui,
        s.pal,
        tr(s.lang, Key::SettingsUiScale),
        Some(tr(s.lang, Key::SettingsUiScaleHint)),
        |ui| {
            for choice in crate::gui_config::UI_SCALE_CHOICES.into_iter().rev() {
                let label = format!("{}%", (choice * 100.0).round());
                let selected = (*s.ui_scale - choice).abs() < 0.01;
                if ui.selectable_label(selected, label).clicked() {
                    *s.ui_scale = choice;
                }
            }
        },
    );
    setting_row(
        ui,
        s.pal,
        tr(s.lang, Key::SettingsLangLabel),
        Some(txt(s.lang, "Arayüz dili.", "Interface display language.")),
        |ui| {
            ui.radio_value(&mut s.cfg.ui_lang, UiLang::Tr, tr(s.lang, Key::LangTurkish));
            ui.radio_value(&mut s.cfg.ui_lang, UiLang::En, tr(s.lang, Key::LangEnglish));
            ui.radio_value(
                &mut s.cfg.ui_lang,
                UiLang::System,
                tr(s.lang, Key::LangSystem),
            );
        },
    );
    setting_row(
        ui,
        s.pal,
        tr(s.lang, Key::AccentLabel),
        Some(txt(
            s.lang,
            "Yalnızca çalan parça ve ilerleme çubuğunda kullanılır.",
            "Used only on active playback progress and the playing track.",
        )),
        |ui| {
            ui.radio_value(
                &mut s.cfg.accent_palette,
                AccentPalette::YtmPink,
                tr(s.lang, Key::AccentYtmPink),
            );
            ui.radio_value(
                &mut s.cfg.accent_palette,
                AccentPalette::Gold,
                tr(s.lang, Key::AccentGold),
            );
            ui.radio_value(
                &mut s.cfg.accent_palette,
                AccentPalette::Emerald,
                tr(s.lang, Key::AccentEmerald),
            );
        },
    );
    setting_row(
        ui,
        s.pal,
        tr(s.lang, Key::DynamicAccentLabel),
        Some(txt(
            s.lang,
            "Albüm kapağından renk alarak oynatma vurgusunu günceller.",
            "Derives the playback accent from the current album cover.",
        )),
        |ui| {
            ui.checkbox(&mut s.cfg.dynamic_accent, "");
        },
    );
    setting_row(
        ui,
        s.pal,
        tr(s.lang, Key::SettingsReducedMotion),
        Some(txt(
            s.lang,
            "Geçiş animasyonlarını kapatır.",
            "Disables UI transition easing.",
        )),
        |ui| {
            ui.checkbox(&mut s.cfg.reduced_motion, "");
        },
    );
    setting_row(
        ui,
        s.pal,
        txt(s.lang, "Yüksek kontrast", "High contrast"),
        Some(txt(
            s.lang,
            "Metin, çizgi ve odak halkalarını güçlendirir.",
            "Strengthens text, borders, and focus rings.",
        )),
        |ui| {
            ui.checkbox(&mut s.cfg.high_contrast, "");
        },
    );
    setting_row(
        ui,
        s.pal,
        txt(s.lang, "Yazı boyutu ölçeği", "Font scale"),
        Some(txt(
            s.lang,
            "Ek erişilebilirlik yazı ölçeği.",
            "Additional accessibility text multiplier.",
        )),
        |ui| {
            ui.add(
                egui::DragValue::new(&mut s.cfg.font_scale)
                    .range(0.8..=1.6)
                    .speed(0.05)
                    .fixed_decimals(2),
            );
        },
    );
    setting_row(
        ui,
        s.pal,
        tr(s.lang, Key::SettingsGreetingsToggle),
        Some(txt(
            s.lang,
            "Ana ekranda selamlama mesajı gösterir.",
            "Shows a brief greeting on Home.",
        )),
        |ui| {
            ui.checkbox(&mut s.cfg.greetings_enabled, "");
        },
    );
    setting_row(
        ui,
        s.pal,
        tr(s.lang, Key::SettingsTickerSpeed),
        Some(txt(
            s.lang,
            "Kayan metin hızı (16–160).",
            "Marquee scroll speed (16–160).",
        )),
        |ui| {
            ui.add(egui::DragValue::new(&mut s.cfg.ticker_speed).range(16.0..=160.0));
        },
    );

    render_track_list_settings(ui, s.lang, s.pal, &mut s.cfg.inspect_columns);
}
