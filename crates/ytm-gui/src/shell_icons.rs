//! Minimal Lucide-style inline SVGs used strictly by the V2 navigation shell.
//! Keeps `icons.rs` untouched while avoiding emojis or font-dependent glyphs.

use eframe::egui::{self, Color32, ImageSource, Vec2};

const HOME_SVG: &[u8] = br##"<svg xmlns="http://www.w3.org/2000/svg" width="24" height="24" viewBox="0 0 24 24" fill="none" stroke="#FFFFFF" stroke-width="1.75" stroke-linecap="round" stroke-linejoin="round"><path d="M3 11l9-8 9 8v10h-6v-6H9v6H3z"/></svg>"##;
const DISC_SVG: &[u8] = br##"<svg xmlns="http://www.w3.org/2000/svg" width="24" height="24" viewBox="0 0 24 24" fill="none" stroke="#FFFFFF" stroke-width="1.75" stroke-linecap="round" stroke-linejoin="round"><circle cx="12" cy="12" r="9"/><circle cx="12" cy="12" r="2"/></svg>"##;
const SLIDERS_SVG: &[u8] = br##"<svg xmlns="http://www.w3.org/2000/svg" width="24" height="24" viewBox="0 0 24 24" fill="none" stroke="#FFFFFF" stroke-width="1.75" stroke-linecap="round" stroke-linejoin="round"><path d="M4 6h10M18 6h2M4 12h3M11 12h9M4 18h8M16 18h4"/><circle cx="16" cy="6" r="2"/><circle cx="9" cy="12" r="2"/><circle cx="14" cy="18" r="2"/></svg>"##;
const PANEL_LEFT_SVG: &[u8] = br##"<svg xmlns="http://www.w3.org/2000/svg" width="24" height="24" viewBox="0 0 24 24" fill="none" stroke="#FFFFFF" stroke-width="1.75" stroke-linecap="round" stroke-linejoin="round"><rect x="3" y="4" width="18" height="16" rx="2"/><path d="M9 4v16"/></svg>"##;

/// Shell-only navigation icons (all other icons come from `crate::icons::Icon`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ShellIcon {
    Home,
    Disc,
    Sliders,
    PanelLeft,
}

impl ShellIcon {
    #[must_use]
    pub const fn uri(self) -> &'static str {
        match self {
            Self::Home => "bytes://dalga-shell/home.svg",
            Self::Disc => "bytes://dalga-shell/disc.svg",
            Self::Sliders => "bytes://dalga-shell/sliders.svg",
            Self::PanelLeft => "bytes://dalga-shell/panel-left.svg",
        }
    }

    #[must_use]
    pub const fn svg_bytes(self) -> &'static [u8] {
        match self {
            Self::Home => HOME_SVG,
            Self::Disc => DISC_SVG,
            Self::Sliders => SLIDERS_SVG,
            Self::PanelLeft => PANEL_LEFT_SVG,
        }
    }

    #[must_use]
    pub const fn source(self) -> ImageSource<'static> {
        ImageSource::Bytes {
            uri: std::borrow::Cow::Borrowed(self.uri()),
            bytes: egui::load::Bytes::Static(self.svg_bytes()),
        }
    }

    pub fn image(self, size: f32, tint: Color32) -> egui::Image<'static> {
        egui::Image::new(self.source())
            .fit_to_exact_size(Vec2::splat(size))
            .tint(tint)
    }
}

/// Unified icon reference so sidebar rows can mix `Icon` and `ShellIcon` seamlessly.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum NavGlyph {
    Std(crate::icons::Icon),
    Shell(ShellIcon),
}

impl NavGlyph {
    pub fn image(self, size: f32, tint: Color32) -> egui::Image<'static> {
        match self {
            Self::Std(icon) => icon.image(size, tint),
            Self::Shell(icon) => icon.image(size, tint),
        }
    }
}

/// Frameless 32×32 icon button using a `ShellIcon` (matches `views::buttons::icon_button`).
pub(crate) fn shell_icon_button(
    ui: &mut egui::Ui,
    icon: ShellIcon,
    pal: &crate::theme::Palette,
    tooltip: &str,
    active: bool,
) -> egui::Response {
    let size = Vec2::splat(crate::tokens::ICON_TARGET);
    let (rect, resp) = ui.allocate_exact_size(size, egui::Sense::click());
    let hovered = resp.hovered();
    let pressed = resp.is_pointer_button_down_on();
    if pressed || hovered {
        let bg = if pressed {
            pal.selection_bg
        } else {
            pal.bg_hover
        };
        ui.painter().rect_filled(
            rect,
            egui::CornerRadius::same(crate::tokens::RADIUS_CONTROL),
            bg,
        );
    }
    let tint = if active || hovered {
        pal.text_primary
    } else {
        pal.text_muted
    };
    let icon_rect = Rect::from_center_size(rect.center(), Vec2::splat(crate::tokens::ICON_MD));
    icon.image(crate::tokens::ICON_MD, tint)
        .paint_at(ui, icon_rect);
    if hovered {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    crate::views::layout_helpers::paint_focus_ring(ui, &resp, pal.focus_ring());
    resp.widget_info(|| {
        egui::WidgetInfo::selected(egui::WidgetType::Button, true, active, tooltip)
    });
    resp.on_hover_text(tooltip)
}

use eframe::egui::Rect;
