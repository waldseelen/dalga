//! Playlists sub-view for Local Library (V2): quiet create & M3U8 export controls,
//! calm 44 pt rows with hover `…` menu.

use std::path::PathBuf;

use eframe::egui::{self, CornerRadius, FontId, Margin, Rect, RichText, Vec2};
use ytm_store::LocalPlaylist;

use crate::app::YtmGuiApp;
use crate::i18n::{Key, ResolvedLang, tr, txt};
use crate::icons::Icon;
use crate::local_state::search_local_cached;
use crate::play_origin::ListOrigin;
use crate::state::WorkerCmd;
use crate::theme::Palette;
use crate::tokens;
use crate::views::buttons::{self, IconBtn, icon_button_at};
use crate::views::layout_helpers::paint_focus_ring;
use crate::views::local_library_detail::{LocalDetail, show_detail};

fn new_playlist_open_id() -> egui::Id {
    egui::Id::new("local_new_playlist_open")
}

pub(super) fn show_playlists_view(
    ui: &mut egui::Ui,
    pal: &Palette,
    lang: ResolvedLang,
    app: &mut YtmGuiApp,
) {
    if let Some(target) = app.reveal.target.as_ref()
        && let ListOrigin::LocalPlaylist { id } = &target.list
        && !target.awaiting_load
        && let Some(pl) = app.local_lib.playlists.iter().find(|p| &p.id == id)
    {
        LocalDetail::open(
            ui.ctx(),
            LocalDetail::Playlist {
                id: pl.id.clone(),
                name: pl.name.clone(),
            },
        );
    }

    if let Some(LocalDetail::Playlist { id, name }) = LocalDetail::load(ui.ctx())
        && let Some(pl) = app.local_lib.playlists.iter().find(|p| p.id == id)
    {
        let tracks = app
            .local_lib
            .playlist_rows
            .rows(&app.local_lib.tracks, &pl.track_paths);
        let tracks: Vec<&ytm_store::LocalTrack> = tracks.iter().collect();
        show_detail(
            ui,
            lang,
            pal,
            &LocalDetail::Playlist { id, name },
            &tracks,
            app,
        );
        return;
    }

    let mut new_open = ui
        .ctx()
        .data(|d| d.get_temp::<bool>(new_playlist_open_id()))
        .unwrap_or(false);

    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = tokens::GAP_BUTTONS;
        if buttons::quiet(
            ui,
            pal,
            Some(Icon::Plus),
            txt(lang, "Yeni liste", "New playlist"),
            true,
        )
        .clicked()
        {
            new_open = !new_open;
        }
        let resp =
            buttons::icon_button(ui, pal, Icon::More, txt(lang, "Diğer", "More"), false, true);
        let popup_id = ui.make_persistent_id("local_playlists_more");
        if resp.clicked() {
            ui.memory_mut(|m| m.toggle_popup(popup_id));
        }
        egui::popup_below_widget(
            ui,
            popup_id,
            &resp,
            egui::PopupCloseBehavior::CloseOnClickOutside,
            |ui| {
                ui.set_min_width(220.0);
                ui.label(
                    RichText::new(tr(lang, Key::LocalExportM3u8))
                        .font(FontId::proportional(tokens::FONT_SMALL))
                        .color(pal.text_muted),
                );
                ui.add_space(tokens::SPACE_XS);
                ui.add(
                    egui::TextEdit::singleline(&mut app.local_lib.export_path)
                        .hint_text("/path/to/local.m3u8")
                        .margin(Margin {
                            left: 8,
                            right: 8,
                            top: 4,
                            bottom: 4,
                        })
                        .desired_width(196.0),
                );
            },
        );
    });

    if new_open {
        ui.add_space(tokens::SPACE_SM);
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = egui::vec2(tokens::GAP_BUTTONS, tokens::SPACE_XS);
            ui.add(
                egui::TextEdit::singleline(&mut app.local_lib.new_playlist_name)
                    .hint_text(tr(lang, Key::LocalNewPlaylistHint))
                    .margin(Margin {
                        left: 8,
                        right: 8,
                        top: 4,
                        bottom: 4,
                    })
                    .desired_width(200.0_f32.min((ui.available_width() - 32.0).max(100.0))),
            );
            let can_save = !app.local_lib.new_playlist_name.trim().is_empty();
            if buttons::secondary(ui, pal, None, tr(lang, Key::LocalSavePlaylistBtn), can_save)
                .clicked()
            {
                let name = app.local_lib.new_playlist_name.trim().to_string();
                let all_tracks = std::sync::Arc::clone(&app.local_lib.tracks);
                let paths: Vec<String> =
                    search_local_cached(&all_tracks, &app.local_lib.filter, all_tracks.len())
                        .into_iter()
                        .map(|t| t.path.clone())
                        .collect();
                let pl = LocalPlaylist {
                    id: format!("local-{}", chrono::Utc::now().timestamp_millis()),
                    name,
                    track_paths: paths,
                };
                app.local_lib.new_playlist_name.clear();
                new_open = false;
                let _ = app.cmd_tx.send(WorkerCmd::LocalSavePlaylist(pl));
            }
        });
    }
    ui.ctx()
        .data_mut(|d| d.insert_temp(new_playlist_open_id(), new_open));
    ui.add_space(tokens::SPACE_SM);

    if app.local_lib.playlists.is_empty() {
        ui.add_space(tokens::SPACE_XL);
        ui.label(
            RichText::new(txt(
                lang,
                "Henüz yerel liste yok.",
                "No local playlists yet.",
            ))
            .font(FontId::proportional(tokens::FONT_BODY))
            .color(pal.text_muted),
        );
        return;
    }

    let suffix = tr(lang, Key::LocalTracksSuffix);
    let mut open_pl: Option<(String, String)> = None;
    let mut export_req: Option<(PathBuf, Vec<String>)> = None;
    let export_path = app.local_lib.export_path.trim().to_string();
    egui::ScrollArea::vertical()
        .id_salt("local_playlists_list")
        .auto_shrink([false, false])
        .show(ui, |ui| {
            for pl in &app.local_lib.playlists {
                let row_id = ui.make_persistent_id(("local_pl_row", &pl.id));
                let menu_id = row_id.with("menu");
                let popup_id = row_id.with("popup");
                let (rect, _) = ui.allocate_exact_size(
                    Vec2::new(ui.available_width(), tokens::ROW_HEIGHT),
                    egui::Sense::hover(),
                );
                let resp = ui.interact(rect, row_id, egui::Sense::click());
                let popup_open = ui.memory(|m| m.is_popup_open(popup_id));
                let hovered = resp.hovered() || ui.rect_contains_pointer(rect);
                if hovered {
                    ui.painter().rect_filled(
                        rect,
                        CornerRadius::same(tokens::RADIUS_CONTROL),
                        pal.bg_hover,
                    );
                    ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                }
                paint_focus_ring(ui, &resp, pal.focus_ring());

                let text_rect = Rect::from_min_max(
                    egui::pos2(rect.left() + tokens::SPACE_SM, rect.top() + 4.0),
                    egui::pos2(
                        rect.right() - tokens::ICON_TARGET - tokens::SPACE_SM,
                        rect.bottom() - 4.0,
                    ),
                );
                let mut text_ui = ui.new_child(egui::UiBuilder::new().max_rect(text_rect));
                text_ui.spacing_mut().item_spacing.y = 0.0;
                text_ui.add(
                    egui::Label::new(
                        RichText::new(&pl.name)
                            .font(FontId::proportional(tokens::FONT_BODY))
                            .color(pal.text_primary),
                    )
                    .truncate()
                    .selectable(false),
                );
                text_ui.add(
                    egui::Label::new(
                        RichText::new(format!("{} {suffix}", pl.track_paths.len()))
                            .font(FontId::proportional(tokens::FONT_SMALL))
                            .color(pal.text_muted),
                    )
                    .truncate()
                    .selectable(false),
                );

                let mut menu_clicked = false;
                if hovered || resp.has_focus() || popup_open {
                    let menu_rect = Rect::from_center_size(
                        egui::pos2(
                            rect.right() - tokens::ROW_PAD_X - tokens::ICON_TARGET * 0.5,
                            rect.center().y,
                        ),
                        Vec2::splat(tokens::ICON_TARGET),
                    );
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
                            if ui.button(txt(lang, "Aç", "Open")).clicked() {
                                open_pl = Some((pl.id.clone(), pl.name.clone()));
                                ui.memory_mut(|m| m.close_popup());
                            }
                            if ui
                                .add_enabled(
                                    !export_path.is_empty(),
                                    egui::Button::new(tr(lang, Key::LocalExportM3u8)),
                                )
                                .clicked()
                            {
                                export_req =
                                    Some((PathBuf::from(&export_path), pl.track_paths.clone()));
                                ui.memory_mut(|m| m.close_popup());
                            }
                        },
                    );
                }

                let enter = resp.has_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
                if !menu_clicked && (resp.clicked() || enter) {
                    open_pl = Some((pl.id.clone(), pl.name.clone()));
                }
            }
            ui.add_space(tokens::PLAYER_CLEARANCE);
        });
    if let Some((id, name)) = open_pl {
        LocalDetail::open(ui.ctx(), LocalDetail::Playlist { id, name });
    }
    if let Some((path, track_paths)) = export_req {
        let _ = app
            .cmd_tx
            .send(WorkerCmd::LocalExportPlaylistM3u8 { path, track_paths });
    }
}
