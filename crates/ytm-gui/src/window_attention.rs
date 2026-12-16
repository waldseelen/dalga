//! Points the user back at Dalga once the browser has delivered the sign-in.

use eframe::egui::{Context, UserAttentionType, ViewportCommand, ViewportId};

/// Flash the taskbar entry; restore the window only if it is minimized or hidden, so a visible
/// window never takes focus from the browser. Hidden is detectable on Windows only.
pub(crate) fn sign_in_delivered(ctx: &Context) {
    let send = |cmd| ctx.send_viewport_cmd_to(ViewportId::ROOT, cmd);
    send(ViewportCommand::RequestUserAttention(
        UserAttentionType::Informational,
    ));
    let minimized = ctx.input_for(ViewportId::ROOT, |i| i.viewport().minimized) == Some(true);
    if minimized || crate::win_reveal::is_main_window_out_of_sight() {
        // The direct Win32 call also wakes a hidden window that no longer pumps frames.
        crate::win_reveal::force_show_and_focus_main_window("extension connect");
        send(ViewportCommand::Visible(true));
        send(ViewportCommand::Minimized(false));
        send(ViewportCommand::Focus);
        ctx.request_repaint();
    }
}
