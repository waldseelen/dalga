use std::sync::mpsc::Sender;

use eframe::egui::{self, Color32, RichText, ScrollArea, Vec2};
use ytm_core::{RadioStation, validate_public_http_url};

use crate::artwork::ArtworkCache;
use crate::i18n::{Key, ResolvedLang, tr};
use crate::icons::{Icon, Named, paint_icon};
use crate::media_source::MediaSource;
use crate::play_intent::{ClickIntent, StatusLabel, click_intent, row_activated, status_label};
use crate::player::{PlayerSnapshot, PlayerState};
use crate::radio_state::RadioState;
use crate::state::WorkerCmd;

const ROW_HEIGHT: f32 = 46.0;
const AVATAR: f32 = 34.0;
const ACTION_W: f32 = 30.0;

/// User intent emitted by the virtualized radio station list.
#[derive(Debug, Clone)]
pub enum RadioListAction {
    Play(RadioStation),
    Select(RadioStation),
}

/// Virtualized station list (`ScrollArea::show_rows`).
///
/// A single click anywhere on a row plays the station (hover shows ▶ on the artwork); on the
/// station that is already current it only selects it for the detail panel. The favourite star
/// lives in a fixed right column so it can never overflow the viewport and keeps its own click.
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
            RichText::new(tr(lang, Key::RadioNoMatches)).color(ui.visuals().weak_text_color()),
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

                // Hover is resolved before painting so the row fill and the artwork overlay agree.
                let row_rect = egui::Rect::from_min_size(
                    ui.cursor().min,
                    Vec2::new(ui.available_width(), ROW_HEIGHT),
                );
                let hovered = ui
                    .ctx()
                    .pointer_hover_pos()
                    .is_some_and(|p| row_rect.contains(p));

                let fill = if is_active {
                    ui.visuals().selection.bg_fill.gamma_multiply(0.35)
                } else if is_selected {
                    ui.visuals().faint_bg_color
                } else if hovered {
                    ui.visuals().widgets.hovered.bg_fill
                } else {
                    Color32::TRANSPARENT
                };

                // Registered before the row's widgets, so the star on top keeps its own click.
                let row_resp = ui
                    .interact(
                        row_rect,
                        ui.id().with(("station_row", idx)),
                        egui::Sense::click(),
                    )
                    .on_hover_cursor(egui::CursorIcon::PointingHand);
                if row_activated(ui, &row_resp) {
                    action = Some(match click_intent(is_active, &player_snap.state) {
                        ClickIntent::Play => RadioListAction::Play(st.clone()),
                        ClickIntent::NoOp => RadioListAction::Select(st.clone()),
                    });
                }
                let state = is_active.then_some(&player_snap.state);

                egui::Frame::NONE
                    .fill(fill)
                    .corner_radius(6.0)
                    .inner_margin(egui::Margin::symmetric(10, 6))
                    .show(ui, |ui| {
                        ui.set_min_height(ROW_HEIGHT - 12.0);
                        ui.horizontal(|ui| {
                            let text_w =
                                (ui.available_width() - ACTION_W - ui.spacing().item_spacing.x)
                                    .max(80.0);
                            ui.allocate_ui_with_layout(
                                Vec2::new(text_w, ROW_HEIGHT - 12.0),
                                egui::Layout::left_to_right(egui::Align::Center),
                                |ui| {
                                    station_avatar(ui, st, artwork, state, hovered);
                                    ui.add_space(8.0);
                                    ui.vertical(|ui| {
                                        // Two text lines must fit inside the fixed row height or
                                        // `show_rows` virtualization would overlap rows.
                                        ui.spacing_mut().item_spacing.y = 0.0;
                                        ui.set_max_width((text_w - AVATAR - 8.0).max(40.0));
                                        ui.horizontal(|ui| {
                                            ui.add(
                                                egui::Label::new(RichText::new(&st.name).strong())
                                                    .truncate()
                                                    .selectable(false),
                                            );
                                            if let Some(state) = state {
                                                paint_active_stream_badge(ui, lang, state);
                                            }
                                        });
                                        let meta = format_station_meta(st);
                                        ui.add(
                                            egui::Label::new(
                                                RichText::new(meta)
                                                    .small()
                                                    .color(ui.visuals().weak_text_color()),
                                            )
                                            .truncate()
                                            .selectable(false),
                                        );
                                    });
                                },
                            );

                            ui.with_layout(
                                egui::Layout::right_to_left(egui::Align::Center),
                                |ui| {
                                    let star_tint = if is_fav {
                                        Color32::from_rgb(234, 179, 8)
                                    } else {
                                        ui.visuals().weak_text_color()
                                    };
                                    let star_resp = ui
                                        .allocate_response(Vec2::splat(26.0), egui::Sense::click())
                                        .named_toggle(is_fav, tr(lang, Key::PlayerLike));
                                    if star_resp.has_focus() {
                                        let ring = ui.visuals().selection.stroke;
                                        let kind = egui::StrokeKind::Inside;
                                        ui.painter().rect_stroke(star_resp.rect, 4.0, ring, kind);
                                    }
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

                if is_active {
                    ui.painter().rect_filled(
                        egui::Rect::from_min_size(
                            row_rect.min + egui::vec2(1.0, 9.0),
                            egui::vec2(2.0, ROW_HEIGHT - 18.0),
                        ),
                        1.0,
                        ui.visuals().selection.stroke.color,
                    );
                }
            }
        });

    action
}

fn paint_active_stream_badge(ui: &mut egui::Ui, lang: ResolvedLang, state: &PlayerState) {
    let badge = match (state, status_label(state)) {
        (PlayerState::Offline, _) => RichText::new(tr(lang, Key::RadioOfflineBadge))
            .strong()
            .color(Color32::from_rgb(239, 68, 68)),
        (PlayerState::Retrying { attempt, .. }, _) => RichText::new(format!(
            "{} ({attempt}/2)",
            tr(lang, Key::RadioRetryingBadge)
        ))
        .color(Color32::from_rgb(245, 158, 11)),
        (_, StatusLabel::Live) => RichText::new("LIVE")
            .strong()
            .color(Color32::from_rgb(34, 197, 94)),
        (_, label) => match label.key() {
            Some(key) => RichText::new(tr(lang, key)).color(ui.visuals().weak_text_color()),
            None => return,
        },
    };
    ui.add(egui::Label::new(badge.small()).selectable(false));
}

/// Station artwork: favicon or deterministic letter avatar. ❚❚ marks the station that is audibly
/// current, ▶ shows on row hover when a click would start it, nothing while connecting.
fn station_avatar(
    ui: &mut egui::Ui,
    st: &RadioStation,
    artwork: &mut ArtworkCache,
    state: Option<&PlayerState>,
    row_hovered: bool,
) {
    let (rect, _) = ui.allocate_exact_size(Vec2::splat(AVATAR), egui::Sense::hover());
    let favicon = st.favicon.trim();
    let texture = if !favicon.is_empty() && validate_public_http_url(favicon).is_ok() {
        artwork.texture_for(ui.ctx(), favicon)
    } else {
        None
    };

    if let Some(tex) = texture {
        egui::Image::from_texture(tex)
            .fit_to_exact_size(Vec2::splat(AVATAR))
            .corner_radius(6.0)
            .paint_at(ui, rect);
    } else {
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
            egui::FontId::proportional(14.0),
            Color32::WHITE,
        );
    }

    let icon = match state {
        Some(s) if s.is_connecting() => return,
        Some(s) if s.is_active() => Icon::Pause,
        _ if row_hovered => Icon::Play,
        _ => return,
    };
    ui.painter()
        .rect_filled(rect, 6.0, Color32::from_black_alpha(150));
    icon.image(14.0, Color32::WHITE).paint_at(
        ui,
        egui::Rect::from_center_size(rect.center(), Vec2::splat(14.0)),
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
