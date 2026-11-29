use std::sync::mpsc::Sender;

use eframe::egui::{self, Color32, RichText, ScrollArea, Vec2};
use ytm_core::{RadioStation, validate_public_http_url};

use crate::artwork::ArtworkCache;
use crate::i18n::{Key, ResolvedLang, tr};
use crate::icons::{Icon, paint_icon};
use crate::media_source::MediaSource;
use crate::player::{PlayerSnapshot, PlayerState};
use crate::radio_state::RadioState;
use crate::state::WorkerCmd;

const ROW_HEIGHT: f32 = 44.0;

/// User intent emitted by the virtualized radio station list.
#[derive(Debug, Clone)]
pub enum RadioListAction {
    Play(RadioStation),
    Select(RadioStation),
}

/// Virtualized station list (`ScrollArea::show_rows`) with letter-avatar fallback, lazy favicon,
/// favorite toggle, and live Offline/Retrying status badge (Tasks 27.4 & 27.5).
pub fn show_station_rows(
    ui: &mut egui::Ui,
    lang: ResolvedLang,
    stations: &[&RadioStation],
    radio: &RadioState,
    player_snap: &PlayerSnapshot,
    artwork: &mut ArtworkCache,
    cmd_tx: &Sender<WorkerCmd>,
) -> Option<RadioListAction> {
    if stations.is_empty() {
        ui.add_space(16.0);
        ui.label(
            RichText::new("No stations match the current filter.")
                .color(ui.visuals().weak_text_color()),
        );
        return None;
    }

    let active_uuid = match player_snap.current_source.as_ref() {
        Some(MediaSource::Radio { stationuuid, .. }) => Some(stationuuid.as_str()),
        _ => None,
    };

    let mut action = None;
    ScrollArea::vertical()
        .id_salt("radio_station_rows")
        .auto_shrink([false, false])
        .show_rows(ui, ROW_HEIGHT, stations.len(), |ui, range| {
            for idx in range {
                let st = stations[idx];
                let is_active = active_uuid == Some(st.stationuuid.as_str());
                let is_selected = radio
                    .selected_station
                    .as_ref()
                    .is_some_and(|s| s.stationuuid == st.stationuuid);
                let is_fav = radio.is_favorite(&st.stationuuid);

                let fill = if is_active {
                    ui.visuals().selection.bg_fill.gamma_multiply(0.35)
                } else if is_selected {
                    ui.visuals().faint_bg_color
                } else {
                    Color32::TRANSPARENT
                };

                egui::Frame::NONE
                    .fill(fill)
                    .corner_radius(6.0)
                    .inner_margin(egui::Margin::symmetric(8, 5))
                    .show(ui, |ui| {
                        ui.set_min_height(ROW_HEIGHT - 10.0);
                        ui.horizontal(|ui| {
                            paint_station_avatar(ui, st, artwork);
                            ui.add_space(6.0);

                            let play_btn = ui.add(
                                egui::Button::new(if is_active { "||" } else { ">" })
                                    .min_size(Vec2::new(24.0, 24.0)),
                            );
                            if play_btn.clicked() {
                                action = Some(RadioListAction::Play(st.clone()));
                            }

                            ui.vertical(|ui| {
                                ui.horizontal(|ui| {
                                    let title_text = RichText::new(&st.name).strong();
                                    let title_resp = ui.add(
                                        egui::Label::new(title_text)
                                            .truncate()
                                            .sense(egui::Sense::click()),
                                    );
                                    if title_resp.clicked() {
                                        action = Some(RadioListAction::Select(st.clone()));
                                    }
                                    if title_resp.double_clicked() {
                                        action = Some(RadioListAction::Play(st.clone()));
                                    }
                                    if is_active {
                                        paint_active_stream_badge(ui, lang, &player_snap.state);
                                    }
                                });
                                let meta = format_station_meta(st);
                                ui.add(
                                    egui::Label::new(
                                        RichText::new(meta)
                                            .small()
                                            .color(ui.visuals().weak_text_color()),
                                    )
                                    .truncate(),
                                );
                            });

                            ui.with_layout(
                                egui::Layout::right_to_left(egui::Align::Center),
                                |ui| {
                                    let star_tint = if is_fav {
                                        Color32::from_rgb(234, 179, 8)
                                    } else {
                                        ui.visuals().weak_text_color()
                                    };
                                    let star_resp = ui
                                        .allocate_response(Vec2::splat(22.0), egui::Sense::click());
                                    ui.scope_builder(
                                        egui::UiBuilder::new().max_rect(star_resp.rect),
                                        |ui| {
                                            ui.centered_and_justified(|ui| {
                                                paint_icon(ui, Icon::Star, 14.0, star_tint);
                                            });
                                        },
                                    );
                                    if star_resp.clicked() {
                                        let _ =
                                            cmd_tx.send(WorkerCmd::RadioToggleFavorite(st.clone()));
                                    }
                                },
                            );
                        });
                    });
            }
        });

    action
}

fn paint_active_stream_badge(ui: &mut egui::Ui, lang: ResolvedLang, state: &PlayerState) {
    match state {
        PlayerState::Offline => {
            ui.label(
                RichText::new(tr(lang, Key::RadioOfflineBadge))
                    .small()
                    .strong()
                    .color(Color32::from_rgb(239, 68, 68)),
            );
        }
        PlayerState::Retrying { attempt, .. } => {
            ui.label(
                RichText::new(format!(
                    "{} ({attempt}/2)",
                    tr(lang, Key::RadioRetryingBadge)
                ))
                .small()
                .color(Color32::from_rgb(245, 158, 11)),
            );
        }
        PlayerState::Playing { .. } => {
            ui.label(
                RichText::new("LIVE")
                    .small()
                    .strong()
                    .color(Color32::from_rgb(34, 197, 94)),
            );
        }
        _ => {}
    }
}

fn paint_station_avatar(ui: &mut egui::Ui, st: &RadioStation, artwork: &mut ArtworkCache) {
    let size = Vec2::splat(30.0);
    let favicon = st.favicon.trim();
    if !favicon.is_empty()
        && validate_public_http_url(favicon).is_ok()
        && let Some(tex) = artwork.texture_for(ui.ctx(), favicon)
    {
        ui.add(
            egui::Image::from_texture(tex)
                .fit_to_exact_size(size)
                .corner_radius(6.0),
        );
        return;
    }

    // Deterministic letter-avatar fallback (zero emoji, zero font-dependent glyphs).
    let (rect, _) = ui.allocate_exact_size(size, egui::Sense::hover());
    let bg = letter_avatar_color(&st.name);
    ui.painter().rect_filled(rect, 6.0, bg);
    let initial = st
        .name
        .chars()
        .find(|c| c.is_alphanumeric())
        .map(|c| c.to_ascii_uppercase().to_string())
        .unwrap_or_else(|| "R".to_string());
    ui.painter().text(
        rect.center(),
        egui::Align2::CENTER_CENTER,
        initial,
        egui::FontId::proportional(13.0),
        Color32::WHITE,
    );
}

fn letter_avatar_color(name: &str) -> Color32 {
    const PALETTE: [Color32; 6] = [
        Color32::from_rgb(56, 116, 184),
        Color32::from_rgb(54, 142, 108),
        Color32::from_rgb(168, 104, 52),
        Color32::from_rgb(126, 86, 168),
        Color32::from_rgb(174, 72, 92),
        Color32::from_rgb(66, 134, 152),
    ];
    let hash = name.bytes().fold(0usize, |acc, b| {
        acc.wrapping_mul(31).wrapping_add(b as usize)
    });
    PALETTE[hash % PALETTE.len()]
}

fn format_station_meta(st: &RadioStation) -> String {
    let mut parts = Vec::new();
    if !st.codec.trim().is_empty() {
        parts.push(st.codec.trim().to_ascii_uppercase());
    }
    if st.bitrate > 0 {
        parts.push(format!("{} kbps", st.bitrate));
    }
    if st.hls {
        parts.push("HLS".to_string());
    }
    let tags: Vec<&str> = st.tag_list().into_iter().take(3).collect();
    if !tags.is_empty() {
        parts.push(tags.join(", "));
    }
    if parts.is_empty() {
        st.countrycode.clone()
    } else {
        parts.join(" · ")
    }
}
