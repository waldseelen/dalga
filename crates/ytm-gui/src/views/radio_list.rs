//! Virtualized V4-rhythm radio station rows (44 pt, art, name, country/tags, favorite, `…`).
//! Single click tunes immediately; active station is marked with `pal.playing_accent`.

use std::sync::mpsc::Sender;

use eframe::egui::{self, Color32, CornerRadius, FontId, Rect, RichText, Vec2};
use ytm_core::RadioStation;

use crate::artwork::ArtworkCache;
use crate::contracts::AccentPalette;
use crate::i18n::{Key, ResolvedLang, tr, txt};
use crate::icons::Icon;
use crate::media_source::MediaSource;
use crate::play_intent::{ClickIntent, click_intent, row_activated};
use crate::player::PlayerSnapshot;
use crate::radio_state::RadioState;
use crate::state::WorkerCmd;
use crate::theme::Palette;
use crate::tokens;
use crate::views::buttons::{IconBtn, icon_button_at};
use crate::views::layout_helpers::paint_focus_ring;
use crate::views::track_row_scroll::{paint_reveal_highlight, scroll_rows_with_clearance};

#[path = "radio_row_paint.rs"]
mod paint;
use paint::{format_station_meta, paint_active_stream_badge, paint_station_avatar};

const ROW_HEIGHT: f32 = tokens::ROW_HEIGHT;
const AVATAR: f32 = tokens::ROW_ART_SIZE;

/// User intent emitted by the virtualized radio station list.
#[derive(Debug, Clone)]
pub enum RadioListAction {
    Play(RadioStation),
    Select(RadioStation),
}

/// Public virtualized station list wrapper using default palette from `ui`.
pub fn show_station_rows(
    ui: &mut egui::Ui,
    lang: ResolvedLang,
    stations: &[&RadioStation],
    radio: &RadioState,
    player_snap: &PlayerSnapshot,
    artwork: &mut ArtworkCache,
    cmd_tx: &Sender<WorkerCmd>,
) -> Option<RadioListAction> {
    let pal = if ui.visuals().dark_mode {
        Palette::ultra_dark(AccentPalette::Emerald)
    } else {
        Palette::light(AccentPalette::Emerald)
    };
    show_station_rows_with_reveal(
        ui,
        &pal,
        lang,
        stations,
        radio,
        player_snap,
        artwork,
        cmd_tx,
        None,
        None,
    )
}

/// Virtualized station list with palette, `PLAYER_CLEARANCE`, and optional one-shot reveal.
#[allow(clippy::too_many_arguments)]
pub(crate) fn show_station_rows_with_reveal(
    ui: &mut egui::Ui,
    pal: &Palette,
    lang: ResolvedLang,
    stations: &[&RadioStation],
    radio: &RadioState,
    player_snap: &PlayerSnapshot,
    artwork: &mut ArtworkCache,
    cmd_tx: &Sender<WorkerCmd>,
    scroll_to: Option<usize>,
    highlight_row: Option<usize>,
) -> Option<RadioListAction> {
    if stations.is_empty() {
        ui.add_space(tokens::SPACE_XL);
        ui.label(
            RichText::new(tr(lang, Key::RadioNoMatches))
                .font(FontId::proportional(tokens::FONT_BODY))
                .color(pal.text_muted),
        );
        return None;
    }

    let active_uuid = match player_snap.current_source.as_ref() {
        Some(MediaSource::Radio { stationuuid, .. }) => Some(stationuuid.as_str()),
        _ => None,
    };

    let mut action = None;
    scroll_rows_with_clearance(
        ui,
        "radio_station_rows",
        ROW_HEIGHT,
        stations.len(),
        scroll_to,
        tokens::PLAYER_CLEARANCE,
        |ui, range| {
            for idx in range {
                let st = stations[idx];
                let is_active = active_uuid == Some(st.stationuuid.as_str());
                let is_selected = radio
                    .selected_station
                    .as_ref()
                    .is_some_and(|s| s.stationuuid == st.stationuuid);
                let is_fav = radio.is_favorite(&st.stationuuid);
                let row_id = ui.make_persistent_id(("station_row", idx, &st.stationuuid));
                let star_id = row_id.with("star");
                let menu_id = row_id.with("menu");
                let popup_id = row_id.with("popup");

                let (row_rect, _) = ui.allocate_exact_size(
                    Vec2::new(ui.available_width(), ROW_HEIGHT),
                    egui::Sense::hover(),
                );
                if !ui.is_rect_visible(row_rect) {
                    continue;
                }
                let row_resp = ui.interact(row_rect, row_id, egui::Sense::click());
                let popup_open = ui.memory(|m| m.is_popup_open(popup_id));
                let hovered = row_resp.hovered() || ui.rect_contains_pointer(row_rect);
                let focused = row_resp.has_focus()
                    || ui
                        .ctx()
                        .memory(|m| m.has_focus(star_id) || m.has_focus(menu_id));
                let show_menu = hovered || focused || popup_open;

                let fill = if is_selected {
                    pal.selection_bg
                } else if hovered {
                    pal.bg_hover
                } else {
                    Color32::TRANSPARENT
                };
                if fill != Color32::TRANSPARENT {
                    ui.painter().rect_filled(
                        row_rect,
                        CornerRadius::same(tokens::RADIUS_CONTROL),
                        fill,
                    );
                }
                if highlight_row == Some(idx) {
                    paint_reveal_highlight(ui, row_rect, pal);
                }
                paint_focus_ring(ui, &row_resp, pal.focus_ring());

                let state = is_active.then_some(&player_snap.state);
                let avatar_rect = Rect::from_center_size(
                    egui::pos2(
                        row_rect.left() + tokens::ROW_PAD_X + AVATAR * 0.5,
                        row_rect.center().y,
                    ),
                    Vec2::splat(AVATAR),
                );
                paint_station_avatar(ui, pal, avatar_rect, st, artwork, state, hovered);

                let trail_w = tokens::ICON_TARGET * 2.0 + tokens::ROW_PAD_X;
                let text_left = avatar_rect.right() + tokens::ROW_COLUMN_GAP;
                let text_w = (row_rect.right() - text_left - trail_w - tokens::SPACE_SM).max(40.0);
                let text_rect = Rect::from_min_max(
                    egui::pos2(text_left, row_rect.top() + 4.0),
                    egui::pos2(text_left + text_w, row_rect.bottom() - 4.0),
                );
                let mut text_ui = ui.new_child(
                    egui::UiBuilder::new()
                        .max_rect(text_rect)
                        .layout(egui::Layout::top_down(egui::Align::Min)),
                );
                text_ui.spacing_mut().item_spacing.y = 0.0;
                text_ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = tokens::SPACE_SM;
                    let name_color = if is_active {
                        pal.playing_accent
                    } else {
                        pal.text_primary
                    };
                    ui.add(
                        egui::Label::new(
                            RichText::new(&st.name)
                                .font(FontId::proportional(tokens::FONT_BODY))
                                .color(name_color),
                        )
                        .truncate()
                        .selectable(false),
                    );
                    if let Some(s) = state {
                        paint_active_stream_badge(ui, pal, lang, s);
                    }
                });
                let meta = format_station_meta(st);
                text_ui.add(
                    egui::Label::new(
                        RichText::new(meta)
                            .font(FontId::proportional(tokens::FONT_SMALL))
                            .color(pal.text_muted),
                    )
                    .truncate()
                    .selectable(false),
                );

                // Trailing favourite + `…` menu buttons stay fixed so rows never shift.
                let menu_rect = Rect::from_center_size(
                    egui::pos2(
                        row_rect.right() - tokens::ROW_PAD_X - tokens::ICON_TARGET * 0.5,
                        row_rect.center().y,
                    ),
                    Vec2::splat(tokens::ICON_TARGET),
                );
                let star_rect = Rect::from_center_size(
                    egui::pos2(
                        menu_rect.left() - tokens::ICON_TARGET * 0.5,
                        row_rect.center().y,
                    ),
                    Vec2::splat(tokens::ICON_TARGET),
                );

                let fav_tip = if is_fav {
                    txt(lang, "Favorilerden çıkar", "Remove favorite")
                } else {
                    txt(lang, "Favorilere ekle", "Add favorite")
                };
                let star_resp = ui.interact(star_rect, star_id, egui::Sense::click());
                if star_resp.hovered() {
                    ui.painter().rect_filled(
                        star_rect,
                        CornerRadius::same(tokens::RADIUS_CONTROL),
                        pal.bg_hover,
                    );
                    ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                }
                let star_tint = if is_fav {
                    pal.text_primary
                } else if star_resp.hovered() {
                    pal.text_muted
                } else {
                    pal.text_subtle
                };
                let star_ic =
                    Rect::from_center_size(star_rect.center(), Vec2::splat(tokens::ICON_MD));
                Icon::Star
                    .image(tokens::ICON_MD, star_tint)
                    .paint_at(ui, star_ic);
                paint_focus_ring(ui, &star_resp, pal.focus_ring());
                star_resp.widget_info(|| {
                    egui::WidgetInfo::selected(egui::WidgetType::Button, true, is_fav, fav_tip)
                });
                let star_clicked = star_resp.on_hover_text(fav_tip).clicked();
                if star_clicked {
                    let _ = cmd_tx.send(WorkerCmd::RadioToggleFavorite(st.clone()));
                }

                let mut menu_clicked = false;
                if show_menu {
                    let menu_btn = IconBtn {
                        icon: Icon::More,
                        tooltip: txt(lang, "Diğer seçenekler", "More options"),
                        active: false,
                        enabled: true,
                    };
                    let menu_resp = icon_button_at(ui, menu_rect, menu_id, pal, menu_btn);
                    if menu_resp.clicked() {
                        menu_clicked = true;
                        ui.memory_mut(|m| m.toggle_popup(popup_id));
                    }
                    egui::popup_below_widget(
                        ui,
                        popup_id,
                        &menu_resp,
                        egui::PopupCloseBehavior::CloseOnClickOutside,
                        |ui| {
                            ui.set_min_width(170.0);
                            if ui.button(txt(lang, "Dinle", "Tune in")).clicked() {
                                action = Some(RadioListAction::Play(st.clone()));
                                ui.memory_mut(|m| m.close_popup());
                            }
                            if ui.button(fav_tip).clicked() {
                                let _ = cmd_tx.send(WorkerCmd::RadioToggleFavorite(st.clone()));
                                ui.memory_mut(|m| m.close_popup());
                            }
                            if ui.button(txt(lang, "Ayrıntılar", "Details")).clicked() {
                                action = Some(RadioListAction::Select(st.clone()));
                                ui.memory_mut(|m| m.close_popup());
                            }
                        },
                    );
                }

                if hovered && !star_clicked && !menu_clicked {
                    ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                }
                let enter = row_resp.has_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
                if !star_clicked && !menu_clicked && (row_activated(ui, &row_resp) || enter) {
                    action = Some(match click_intent(is_active, &player_snap.state) {
                        ClickIntent::Play => RadioListAction::Play(st.clone()),
                        ClickIntent::NoOp => RadioListAction::Select(st.clone()),
                    });
                }
            }
        },
    );

    action
}
