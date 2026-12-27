//! One popup per menu: a submenu would open on top of its parent when the window has no room
//! beside it, so groups unfold in place, and a list taller than the window scrolls.

use eframe::egui;

/// Menu contents that scroll once they are taller than the window.
pub(crate) fn scroll(ui: &mut egui::Ui, add_contents: impl FnOnce(&mut egui::Ui)) {
    let max_height = (ui.ctx().screen_rect().height() - 32.0).max(120.0);
    // egui remembers the offset after the menu closes; a menu opens at its first entry.
    let id = ui.id().with("menu_scroll");
    let pass = ui.ctx().cumulative_pass_nr();
    let drawn = ui.data_mut(|data| {
        let last = data.get_temp::<u64>(id);
        data.insert_temp(id, pass);
        last
    });
    let mut area = egui::ScrollArea::vertical();
    if drawn.is_none_or(|last| last + 1 < pass) {
        area = area.vertical_scroll_offset(0.0);
    }
    area.max_height(max_height)
        // A menu offers only the size it had last frame: without this it can never grow.
        .min_scrolled_height(max_height)
        .show(ui, |ui| {
            ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Extend);
            add_contents(ui);
        });
}

/// A group of entries that opens and closes inside the menu.
pub(crate) fn section(
    ui: &mut egui::Ui,
    title: impl Into<egui::WidgetText>,
    add_contents: impl FnOnce(&mut egui::Ui),
) {
    egui::CollapsingHeader::new(title).show(ui, add_contents);
}
