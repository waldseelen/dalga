//! Pending-changes pill for the top bar (V9).
//! Replaces the old permanent bottom Staged Action Bar. Clicking the pill only toggles the
//! review drawer (`sync_drawer_open`); applying changes always requires explicit review and
//! confirmation inside `views::sync`.

use eframe::egui::{self, CornerRadius, Stroke, Vec2};

use crate::i18n::{ResolvedLang, txt};
use crate::icons::Icon;
use crate::state::PendingMutation;
use crate::sync_queue::SyncQueue;
use crate::theme::Palette;
use crate::tokens;
use crate::views::layout_helpers::paint_focus_ring;
use crate::views::sync::build_sync_confirmation;

/// Outcome of a staged-changes control interaction (kept for explicit safety testing).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StagedBarAction {
    None,
    ApplyNow,
    ToggleReview,
    UndoLast,
}

/// Apply a staged-changes interaction without dispatching any remote mutation directly.
pub fn apply_action(
    action: StagedBarAction,
    sync_queue: &mut SyncQueue,
    sync_drawer_open: &mut bool,
    pending_modal: &mut Option<PendingMutation>,
    lang: ResolvedLang,
) {
    match action {
        StagedBarAction::None => {}
        StagedBarAction::ToggleReview => {
            *sync_drawer_open = !*sync_drawer_open;
        }
        StagedBarAction::UndoLast => {
            if let Some(last) = sync_queue.entries().last().map(|e| e.id) {
                sync_queue.remove_entry(last);
            }
        }
        StagedBarAction::ApplyNow => {
            if let Some(modal) = build_sync_confirmation(sync_queue, lang) {
                *sync_drawer_open = true;
                if pending_modal.is_none() {
                    *pending_modal = Some(modal);
                }
            }
        }
    }
}

/// Handle a click on the top-bar pending-changes pill.
/// Strictly toggles the review drawer; never creates `ExecuteSync` or dispatches mutations.
pub fn on_pill_clicked(sync_drawer_open: &mut bool) {
    *sync_drawer_open = !*sync_drawer_open;
}

/// Render the top-bar pending-changes pill ONLY when `sync_queue` is non-empty.
/// Returns `true` if the pill was rendered.
pub fn show_pill(
    ui: &mut egui::Ui,
    lang: ResolvedLang,
    pal: &Palette,
    sync_queue: &SyncQueue,
    sync_drawer_open: &mut bool,
    compact: bool,
) -> bool {
    if sync_queue.is_empty() {
        return false;
    }
    let count = sync_queue.len();
    let label = if compact {
        count.to_string()
    } else {
        format!("{count} {}", txt(lang, "değişiklik", "pending"))
    };
    let font_id = egui::FontId::new(tokens::FONT_SMALL, crate::fonts::semibold_family());
    let fg = pal.text_primary;
    let galley = ui.fonts(|f| f.layout_no_wrap(label.clone(), font_id, fg));
    let pad_x = tokens::SPACE_MD;
    let icon_w = tokens::ICON_SM + tokens::SPACE_XS;
    let w = pad_x * 2.0 + icon_w + galley.size().x;
    let (rect, resp) =
        ui.allocate_exact_size(Vec2::new(w, tokens::CONTROL_H - 4.0), egui::Sense::click());
    let active = *sync_drawer_open;
    let hovered = resp.hovered();
    let fill = if active || hovered {
        pal.selection_bg
    } else {
        pal.bg_elevated
    };
    let stroke_col = if active || hovered {
        pal.selection_border
    } else {
        pal.border_subtle
    };
    ui.painter().rect(
        rect,
        CornerRadius::same(tokens::RADIUS_CONTROL),
        fill,
        Stroke::new(1.0_f32, stroke_col),
        egui::StrokeKind::Inside,
    );
    let icon_rect = egui::Rect::from_center_size(
        egui::pos2(rect.left() + pad_x + tokens::ICON_SM * 0.5, rect.center().y),
        Vec2::splat(tokens::ICON_SM),
    );
    Icon::Sync
        .image(tokens::ICON_SM, fg)
        .paint_at(ui, icon_rect);
    ui.painter().galley(
        egui::pos2(
            icon_rect.right() + tokens::SPACE_XS,
            rect.center().y - galley.size().y * 0.5,
        ),
        galley,
        fg,
    );
    if hovered {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    paint_focus_ring(ui, &resp, pal.focus_ring());
    let tip = txt(
        lang,
        "Bekleyen değişiklikleri incele (Ctrl+Shift+S)",
        "Review pending changes (Ctrl+Shift+S)",
    );
    let resp = resp.on_hover_text(tip);
    resp.widget_info(|| {
        egui::WidgetInfo::selected(
            egui::WidgetType::Button,
            true,
            active,
            format!("{count} pending changes"),
        )
    });
    if resp.clicked() {
        on_pill_clicked(sync_drawer_open);
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::state::ConfirmedMutation;
    use crate::sync_queue::StagedOp;

    #[test]
    fn pill_is_hidden_when_queue_is_empty_and_visible_with_pending_changes() {
        let ctx = egui::Context::default();
        crate::fonts::install(&ctx);
        egui_extras::install_image_loaders(&ctx);
        let pal = Palette::ultra_dark(crate::contracts::AccentPalette::Emerald);
        let mut queue = SyncQueue::default();
        let mut drawer_open = false;

        let mut shown_empty = true;
        let _ = ctx.run(Default::default(), |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| {
                shown_empty =
                    show_pill(ui, ResolvedLang::En, &pal, &queue, &mut drawer_open, false);
            });
        });
        assert!(!shown_empty);

        queue.push(StagedOp::DeletePlaylist {
            playlist_id: "PL1".into(),
            playlist_title: "Mix".into(),
        });
        let mut shown_pending = false;
        let _ = ctx.run(Default::default(), |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| {
                shown_pending =
                    show_pill(ui, ResolvedLang::En, &pal, &queue, &mut drawer_open, false);
            });
        });
        assert!(shown_pending);
    }

    #[test]
    fn pill_only_toggles_review_drawer_and_never_triggers_execute_sync() {
        let mut queue = SyncQueue::default();
        queue.push(StagedOp::DeletePlaylist {
            playlist_id: "PL_TEST".to_string(),
            playlist_title: "Old Mix".to_string(),
        });
        let mut drawer_open = false;
        let mut modal: Option<PendingMutation> = None;

        apply_action(
            StagedBarAction::ToggleReview,
            &mut queue,
            &mut drawer_open,
            &mut modal,
            ResolvedLang::En,
        );
        assert!(drawer_open);
        assert!(
            modal.is_none(),
            "pill must never open ExecuteSync confirmation"
        );
        assert_eq!(queue.len(), 1);

        on_pill_clicked(&mut drawer_open);
        assert!(!drawer_open);
        assert!(modal.is_none());
    }

    #[test]
    fn apply_now_routes_delete_playlist_through_review_and_confirmation_modal() {
        let mut queue = SyncQueue::default();
        queue.push(StagedOp::DeletePlaylist {
            playlist_id: "PL_TEST".to_string(),
            playlist_title: "Old Mix".to_string(),
        });
        let mut drawer_open = false;
        let mut modal = None;

        apply_action(
            StagedBarAction::ApplyNow,
            &mut queue,
            &mut drawer_open,
            &mut modal,
            ResolvedLang::En,
        );

        assert!(drawer_open, "review drawer must open on Apply Now");
        let pending = modal.expect("confirmation modal must be populated");
        assert!(
            pending.title.contains("deletion"),
            "unexpected modal title: {}",
            pending.title
        );
        assert!(matches!(
            pending.action,
            ConfirmedMutation::ExecuteSync { ref entries } if entries.len() == 1
        ));
        assert_eq!(queue.len(), 1, "staged entry stays queued until confirmed");
    }

    #[test]
    fn apply_now_with_no_selected_entries_does_not_open_modal_or_drawer() {
        let mut queue = SyncQueue::default();
        let id = queue.push(StagedOp::DeletePlaylist {
            playlist_id: "PL_TEST".to_string(),
            playlist_title: "Old Mix".to_string(),
        });
        queue.toggle_selected(id);
        let mut drawer_open = false;
        let mut modal = None;

        apply_action(
            StagedBarAction::ApplyNow,
            &mut queue,
            &mut drawer_open,
            &mut modal,
            ResolvedLang::En,
        );

        assert!(!drawer_open);
        assert!(modal.is_none());
    }
}
