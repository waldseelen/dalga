//! Single scrollable `…` overflow menu for the floating V2 player bar.
//!
//! Contains stream info (codec/bitrate when known), pending stream config, narrow-mode playback
//! controls (Like, Shuffle, Repeat, Queue/Lyrics/Mini/Mute when folded), Video window toggle,
//! Radio, Add to Playlist, YouTube links, Audio FX / EQ, Speed, and Sleep Timer.

use eframe::egui::{self, Color32, CornerRadius, Rect, Vec2};
use ytm_core::{PlaylistAccess, PlaylistSummary, Track};

use super::fx::{render_fx_menu, render_yt_menu};
use crate::audio_fx::AudioEffects;
use crate::i18n::{Key, ResolvedLang, tr, txt};
use crate::icons::{Icon, Named};
use crate::media_source::PlayableItem;
use crate::play_queue::{PlayQueue, RepeatMode};
use crate::playback_ops::PlayAction;
use crate::player::PlayerSnapshot;
use crate::right_drawer::RightDrawerTab;
use crate::theme::Palette;
use crate::tokens;
use crate::views::layout_helpers::paint_focus_ring;
use crate::views::menu_layout;
use crate::views::player_bar::PlayerBarOutcome;

pub(super) struct MoreMenuCtx<'a> {
    pub lang: ResolvedLang,
    pub pal: &'a Palette,
    pub current: Option<&'a PlayableItem>,
    pub liked: bool,
    pub queue: &'a PlayQueue,
    pub snap: &'a PlayerSnapshot,
    pub muted: bool,
    pub right_drawer: RightDrawerTab,
    pub mini_player_open: bool,
    pub favourite_playlist_id: Option<&'a str>,
    pub playlists: &'a [PlaylistSummary],
    pub current_effects: &'a mut AudioEffects,
    pub include_right_extras: bool,
    pub include_shuffle_repeat: bool,
    pub include_like: bool,
}

/// Format live codec & bitrate only when reported by `mpv` (V11).
pub(super) fn format_codec_badge(snap: &PlayerSnapshot) -> Option<String> {
    snap.codec_name
        .as_ref()
        .map(|codec| match snap.bitrate_kbps {
            Some(kbps) if kbps > 0 => format!("{} {kbps}k", codec.to_ascii_uppercase()),
            _ => codec.to_ascii_uppercase(),
        })
}

pub(super) fn render_more_menu(
    ui: &mut egui::Ui,
    ctx: MoreMenuCtx<'_>,
    out: &mut PlayerBarOutcome,
) {
    let tip = txt(
        ctx.lang,
        "Diğer — Yayın, radyo, listeye ekle, YouTube, ses efektleri, hız, uyku zamanlayıcı",
        "More — Stream, radio, add to playlist, YouTube, audio FX, speed, sleep timer",
    );
    let more_id = ui.make_persistent_id("player_bar_more_menu");
    let (btn_rect, resp) =
        ui.allocate_exact_size(Vec2::splat(tokens::ICON_TARGET), egui::Sense::click());
    let is_open = ui.memory(|m| m.is_popup_open(more_id));
    let hovered = resp.hovered();
    let bg = if is_open {
        ctx.pal.selection_bg
    } else if hovered {
        ctx.pal.bg_hover
    } else {
        Color32::TRANSPARENT
    };
    if bg != Color32::TRANSPARENT {
        ui.painter()
            .rect_filled(btn_rect, CornerRadius::same(tokens::RADIUS_CONTROL), bg);
    }
    let tint = if is_open || hovered {
        ctx.pal.text_primary
    } else {
        ctx.pal.text_muted
    };
    Icon::More.image(tokens::ICON_MD, tint).paint_at(
        ui,
        Rect::from_center_size(btn_rect.center(), Vec2::splat(tokens::ICON_MD)),
    );
    if hovered {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    paint_focus_ring(ui, &resp, ctx.pal.focus_ring());
    if resp.clicked() {
        ui.memory_mut(|m| m.toggle_popup(more_id));
    }
    let resp = resp.named(tip);

    egui::popup_above_or_below_widget(
        ui,
        more_id,
        &resp,
        egui::AboveOrBelow::Above,
        egui::PopupCloseBehavior::CloseOnClickOutside,
        |ui| {
            ui.set_min_width(220.0);
            menu_layout::scroll(ui, |ui| render_menu_body(ui, ctx, out));
        },
    );
}

fn render_menu_body(ui: &mut egui::Ui, ctx: MoreMenuCtx<'_>, out: &mut PlayerBarOutcome) {
    let MoreMenuCtx {
        lang,
        pal,
        current,
        liked,
        queue,
        snap,
        muted,
        right_drawer,
        mini_player_open,
        favourite_playlist_id,
        playlists,
        current_effects,
        include_right_extras,
        include_shuffle_repeat,
        include_like,
    } = ctx;

    if let Some(badge) = format_codec_badge(snap) {
        ui.label(
            egui::RichText::new(format!("{}: {badge}", txt(lang, "Yayın", "Stream")))
                .size(tokens::FONT_SMALL)
                .color(pal.text_muted),
        );
        ui.separator();
    }
    if let Some(pq) = snap.pending_configure
        && snap.state.is_active()
    {
        ui.label(
            egui::RichText::new(format!(
                "{} ({})",
                txt(lang, "Bekleyen yayın ayarı", "Pending stream config"),
                pq.label(lang)
            ))
            .size(tokens::FONT_SMALL)
            .color(pal.status_warn),
        );
        if ui.button(txt(lang, "Şimdi uygula", "Apply Now")).clicked() {
            out.apply_pending_configure = true;
            ui.close_menu();
        }
        ui.separator();
    }

    if include_shuffle_repeat || include_like || include_right_extras {
        let folded = FoldedFlags {
            liked,
            muted,
            right_drawer,
            mini_player_open,
            include_like,
            include_shuffle_repeat,
            include_right_extras,
        };
        render_folded_controls(ui, lang, current, queue, folded, out);
        ui.separator();
    }

    if let Some(track) = current {
        if track.source.supports_video() {
            let label = if snap.video_mode {
                txt(lang, "Video penceresini kapat", "Close video window")
            } else {
                txt(lang, "Video penceresini aç", "Open video window")
            };
            if ui.selectable_label(snap.video_mode, label).clicked() {
                out.toggle_video_mode = true;
                ui.close_menu();
            }
        }
        if track.source.is_remote_account() {
            if ui.button(tr(lang, Key::PlayerRadio)).clicked() {
                out.actions.push(PlayAction::StartRadio(Track::from(track)));
                ui.close_menu();
            }
            let add_title = txt(lang, "Listeye ekle", "Add to playlist");
            menu_layout::section(ui, add_title, |ui| {
                render_add_to_playlist(ui, lang, track, favourite_playlist_id, playlists, out);
            });
            let links = txt(lang, "YouTube Bağlantıları", "YouTube Links");
            menu_layout::section(ui, links, |ui| render_yt_menu(ui, lang, track, snap, out));
        }
        ui.separator();
    }

    let fx = txt(
        lang,
        "Ses Efektleri / EQ / Zamanlayıcı",
        "Audio FX / EQ / Timer",
    );
    menu_layout::section(ui, fx, |ui| {
        render_fx_menu(ui, lang, current_effects, snap.sleep_deadline, out);
    });
}

struct FoldedFlags {
    liked: bool,
    muted: bool,
    right_drawer: RightDrawerTab,
    mini_player_open: bool,
    include_like: bool,
    include_shuffle_repeat: bool,
    include_right_extras: bool,
}

fn render_folded_controls(
    ui: &mut egui::Ui,
    lang: ResolvedLang,
    current: Option<&PlayableItem>,
    queue: &PlayQueue,
    flags: FoldedFlags,
    out: &mut PlayerBarOutcome,
) {
    let FoldedFlags {
        liked,
        muted,
        right_drawer,
        mini_player_open,
        include_like,
        include_shuffle_repeat,
        include_right_extras,
    } = flags;
    if include_like && let Some(track) = current {
        let label = if liked {
            tr(lang, Key::PlayerUnlike)
        } else {
            tr(lang, Key::PlayerLike)
        };
        if ui.button(label).clicked() {
            if track.source.is_remote_account() {
                out.actions.push(PlayAction::ToggleLike(Track::from(track)));
            } else {
                out.toggle_local_favorite = Some(track.source.clone());
            }
            ui.close_menu();
        }
    }
    if include_shuffle_repeat {
        if ui
            .selectable_label(queue.is_shuffle(), tr(lang, Key::PlayerShuffle))
            .clicked()
        {
            out.toggle_shuffle = true;
            ui.close_menu();
        }
        let rep_label = match queue.repeat_mode() {
            RepeatMode::Off => txt(lang, "Yinele: Kapalı", "Repeat: Off"),
            RepeatMode::All => txt(lang, "Yinele: Tümü", "Repeat: All"),
            RepeatMode::One => txt(lang, "Yinele: Tek", "Repeat: One"),
        };
        if ui.button(rep_label).clicked() {
            out.cycle_repeat = true;
            ui.close_menu();
        }
    }
    if include_right_extras {
        let q_len = queue.tracks().len();
        if ui
            .selectable_label(
                right_drawer == RightDrawerTab::Queue,
                format!("{} ({q_len})", tr(lang, Key::PlayerQueue)),
            )
            .clicked()
        {
            out.toggle_queue_drawer = true;
            ui.close_menu();
        }
        if ui
            .selectable_label(
                right_drawer == RightDrawerTab::Lyrics,
                tr(lang, Key::PlayerLyrics),
            )
            .clicked()
        {
            out.toggle_lyrics_drawer = true;
            ui.close_menu();
        }
        if ui
            .selectable_label(mini_player_open, tr(lang, Key::MiniPlayerToggle))
            .clicked()
        {
            out.toggle_mini_player = true;
            ui.close_menu();
        }
        if ui
            .selectable_label(muted, tr(lang, Key::PlayerMute))
            .clicked()
        {
            out.toggle_mute = true;
            ui.close_menu();
        }
    }
}

fn render_add_to_playlist(
    ui: &mut egui::Ui,
    lang: ResolvedLang,
    track: &PlayableItem,
    favourite_playlist_id: Option<&str>,
    playlists: &[PlaylistSummary],
    out: &mut PlayerBarOutcome,
) {
    if let Some(fav_id) = favourite_playlist_id
        && !fav_id.is_empty()
    {
        let fav_title = playlists
            .iter()
            .find(|p| p.id == fav_id)
            .map(|p| p.title.as_str())
            .unwrap_or(txt(lang, "Favori liste", "Favourite Playlist"));
        if ui.button(format!("+ {fav_title}")).clicked() {
            out.stage_add = Some((
                fav_id.to_string(),
                fav_title.to_string(),
                Track::from(track),
            ));
            ui.close_menu();
        }
    }
    for pl in playlists
        .iter()
        .filter(|p| p.access() == PlaylistAccess::EditableOwned)
    {
        if ui.button(&pl.title).clicked() {
            out.stage_add = Some((pl.id.clone(), pl.title.clone(), Track::from(track)));
            ui.close_menu();
        }
    }
}
