use eframe::egui::{self, Vec2};

/// Paint a crisp 20×15 country flag, or a legible 2-letter ISO badge when no art exists.
///
/// Uses clean geometric 4:3 SVGs for the 25 supported countries. The SVG `<text>` element is
/// not rendered by the egui loader, so unsupported codes are painted with the egui painter
/// instead of an SVG badge (otherwise they degrade to blank grey chips).
pub fn paint_country_flag(ui: &mut egui::Ui, country_code: &str) {
    let cc = country_code.trim().to_ascii_uppercase();
    let (rect, _) = ui.allocate_exact_size(Vec2::new(20.0, 15.0), egui::Sense::hover());
    paint_flag_at(ui, rect, &cc);
}

/// Paint a flag (or ISO text badge) into an existing rect.
fn paint_flag_at(ui: &egui::Ui, rect: egui::Rect, cc: &str) {
    if has_flag_art(cc) {
        egui::Image::from_bytes(format!("bytes://dalga-flag-{cc}.svg"), flag_svg_bytes(cc))
            .fit_to_exact_size(Vec2::new(20.0, 15.0))
            .corner_radius(2.0)
            .paint_at(ui, rect);
        return;
    }
    let painter = ui.painter();
    painter.rect_filled(rect, 2.0, ui.visuals().widgets.inactive.bg_fill);
    let safe: String = cc
        .chars()
        .filter(char::is_ascii_alphanumeric)
        .take(2)
        .collect();
    let label = if safe.is_empty() { "??" } else { &safe };
    painter.text(
        rect.center(),
        egui::Align2::CENTER_CENTER,
        label,
        egui::FontId::proportional(7.5),
        ui.visuals().weak_text_color(),
    );
}

/// True when `country_code` has hand-drawn flag art; other codes render as a text badge.
#[must_use]
pub fn has_flag_art(country_code: &str) -> bool {
    flag_body(&country_code.trim().to_ascii_uppercase()).is_some()
}

/// Clickable flag button; `name` is shown as a hover tooltip only (H-D5: no code text on the button).
pub fn flag_button(ui: &mut egui::Ui, code: &str, name: &str, selected: bool) -> egui::Response {
    let cc = code.trim().to_ascii_uppercase();
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(30.0, 22.0), egui::Sense::click());
    if selected || resp.hovered() {
        ui.painter().rect_stroke(
            rect,
            3.0,
            ui.visuals().selection.stroke,
            egui::StrokeKind::Inside,
        );
    }
    let flag_rect = egui::Rect::from_center_size(rect.center(), Vec2::new(20.0, 15.0));
    paint_flag_at(ui, flag_rect, &cc);
    resp.on_hover_text(name)
}

/// Generate a 20×15 SVG document for `country_code` (uppercase ISO-3166-1 alpha-2).
#[must_use]
/// Hand-drawn flag body for a supported ISO-3166-1 alpha-2 code (`None` when unsupported).
fn flag_body(cc: &str) -> Option<&'static str> {
    let body = match cc {
        "TR" => {
            r##"<rect width="20" height="15" fill="#E30A17"/><circle cx="8.5" cy="7.5" r="3.6" fill="#FFF"/><circle cx="9.6" cy="7.5" r="2.9" fill="#E30A17"/><polygon points="12.2,7.5 14.3,6.8 13.0,8.6 13.0,6.4 14.3,8.2" fill="#FFF"/>"##
        }
        "DE" => {
            r##"<rect width="20" height="5" y="0" fill="#111"/><rect width="20" height="5" y="5" fill="#DD0000"/><rect width="20" height="5" y="10" fill="#FFCE00"/>"##
        }
        "FR" => {
            r##"<rect width="6.7" height="15" x="0" fill="#002395"/><rect width="6.7" height="15" x="6.7" fill="#FFF"/><rect width="6.7" height="15" x="13.3" fill="#ED2939"/>"##
        }
        "IT" => {
            r##"<rect width="6.7" height="15" x="0" fill="#009246"/><rect width="6.7" height="15" x="6.7" fill="#FFF"/><rect width="6.7" height="15" x="13.3" fill="#CE2B37"/>"##
        }
        "ES" => {
            r##"<rect width="20" height="3.75" y="0" fill="#AA151B"/><rect width="20" height="7.5" y="3.75" fill="#F1BF00"/><rect width="20" height="3.75" y="11.25" fill="#AA151B"/>"##
        }
        "NL" => {
            r##"<rect width="20" height="5" y="0" fill="#AE1C28"/><rect width="20" height="5" y="5" fill="#FFF"/><rect width="20" height="5" y="10" fill="#21468B"/>"##
        }
        "US" => {
            r##"<rect width="20" height="15" fill="#FFF"/><rect width="20" height="2.2" y="0" fill="#B22234"/><rect width="20" height="2.2" y="4.4" fill="#B22234"/><rect width="20" height="2.2" y="8.8" fill="#B22234"/><rect width="20" height="2.2" y="12.8" fill="#B22234"/><rect width="9" height="8" fill="#3C3B6E"/>"##
        }
        "GB" => {
            r##"<rect width="20" height="15" fill="#012169"/><path d="M0,0 L20,15 M20,0 L0,15" stroke="#FFF" stroke-width="2.6"/><path d="M0,0 L20,15 M20,0 L0,15" stroke="#C8102E" stroke-width="1.2"/><path d="M10,0 V15 M0,7.5 H20" stroke="#FFF" stroke-width="4"/><path d="M10,0 V15 M0,7.5 H20" stroke="#C8102E" stroke-width="2.2"/>"##
        }
        "JP" => {
            r##"<rect width="20" height="15" fill="#FFF"/><circle cx="10" cy="7.5" r="4.2" fill="#BC002D"/>"##
        }
        "PL" => {
            r##"<rect width="20" height="7.5" y="0" fill="#FFF"/><rect width="20" height="7.5" y="7.5" fill="#DC143C"/>"##
        }
        "UA" => {
            r##"<rect width="20" height="7.5" y="0" fill="#0057B7"/><rect width="20" height="7.5" y="7.5" fill="#FFD700"/>"##
        }
        "SE" => {
            r##"<rect width="20" height="15" fill="#006AA7"/><rect width="2.8" height="15" x="6" fill="#FECC00"/><rect width="20" height="2.8" y="6.1" fill="#FECC00"/>"##
        }
        "NO" => {
            r##"<rect width="20" height="15" fill="#BA0C2F"/><rect width="3.8" height="15" x="5.5" fill="#FFF"/><rect width="20" height="3.8" y="5.6" fill="#FFF"/><rect width="2" height="15" x="6.4" fill="#00205B"/><rect width="20" height="2" y="6.5" fill="#00205B"/>"##
        }
        "FI" => {
            r##"<rect width="20" height="15" fill="#FFF"/><rect width="3.2" height="15" x="5.8" fill="#003580"/><rect width="20" height="3.2" y="5.9" fill="#003580"/>"##
        }
        "CH" => {
            r##"<rect width="20" height="15" fill="#D52B1E"/><rect width="2.8" height="9" x="8.6" y="3" fill="#FFF"/><rect width="9" height="2.8" x="5.5" y="6.1" fill="#FFF"/>"##
        }
        "AT" => {
            r##"<rect width="20" height="5" y="0" fill="#ED2939"/><rect width="20" height="5" y="5" fill="#FFF"/><rect width="20" height="5" y="10" fill="#ED2939"/>"##
        }
        "BE" => {
            r##"<rect width="6.7" height="15" x="0" fill="#111"/><rect width="6.7" height="15" x="6.7" fill="#FDDA24"/><rect width="6.7" height="15" x="13.3" fill="#EF3340"/>"##
        }
        "CA" => {
            r##"<rect width="5" height="15" x="0" fill="#FF0000"/><rect width="10" height="15" x="5" fill="#FFF"/><rect width="5" height="15" x="15" fill="#FF0000"/><circle cx="10" cy="7.5" r="2.6" fill="#FF0000"/>"##
        }
        "BR" => {
            r##"<rect width="20" height="15" fill="#009C3B"/><polygon points="10,2 18,7.5 10,13 2,7.5" fill="#FFDF00"/><circle cx="10" cy="7.5" r="2.8" fill="#002776"/>"##
        }
        "GR" => {
            r##"<rect width="20" height="15" fill="#0D5EAF"/><rect width="20" height="1.8" y="3" fill="#FFF"/><rect width="20" height="1.8" y="6.6" fill="#FFF"/><rect width="20" height="1.8" y="10.2" fill="#FFF"/><rect width="8" height="8" fill="#0D5EAF"/><rect width="1.8" height="8" x="3.1" fill="#FFF"/><rect width="8" height="1.8" y="3.1" fill="#FFF"/>"##
        }
        "RU" => {
            r##"<rect width="20" height="5" y="0" fill="#FFF"/><rect width="20" height="5" y="5" fill="#0039A6"/><rect width="20" height="5" y="10" fill="#D52B1E"/>"##
        }
        "KR" => {
            r##"<rect width="20" height="15" fill="#FFF"/><circle cx="10" cy="7.5" r="3.6" fill="#C60C30"/><path d="M6.4,7.5 A3.6,3.6 0 0,0 13.6,7.5 Z" fill="#003478"/>"##
        }
        "AU" => {
            r##"<rect width="20" height="15" fill="#00008B"/><rect width="9" height="7" fill="#012169"/><path d="M4.5,0 V7 M0,3.5 H9" stroke="#FFF" stroke-width="1.8"/><path d="M4.5,0 V7 M0,3.5 H9" stroke="#C8102E" stroke-width="0.9"/><circle cx="15" cy="10" r="1.2" fill="#FFF"/>"##
        }
        "IN" => {
            r##"<rect width="20" height="5" y="0" fill="#FF9933"/><rect width="20" height="5" y="5" fill="#FFF"/><rect width="20" height="5" y="10" fill="#138808"/><circle cx="10" cy="7.5" r="1.6" fill="none" stroke="#000080" stroke-width="0.8"/>"##
        }
        "MX" => {
            r##"<rect width="6.7" height="15" x="0" fill="#006847"/><rect width="6.7" height="15" x="6.7" fill="#FFF"/><rect width="6.7" height="15" x="13.3" fill="#CE1126"/><circle cx="10" cy="7.5" r="1.5" fill="#8B5A2B"/>"##
        }
        _ => return None,
    };
    Some(body)
}

/// Serialize the SVG for `cc`; unsupported codes fall back to a self-describing ISO badge SVG.
#[must_use]
pub fn flag_svg_bytes(cc: &str) -> Vec<u8> {
    let cc = cc.trim().to_ascii_uppercase();
    let Some(body) = flag_body(&cc) else {
        let safe: String = cc
            .chars()
            .filter(char::is_ascii_alphanumeric)
            .take(2)
            .collect();
        let label = if safe.is_empty() { "??" } else { &safe };
        return format!(
            r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 20 15" width="20" height="15"><rect width="20" height="15" rx="2" fill="#334155"/><text x="10" y="10.5" text-anchor="middle" font-family="sans-serif" font-size="8" font-weight="700" fill="#E2E8F0">{label}</text></svg>"##
        )
        .into_bytes();
    };
    format!(
        r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 20 15" width="20" height="15">{body}</svg>"##
    )
    .into_bytes()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn flag_svg_produces_valid_svg_for_known_and_fallback_codes() {
        let tr = String::from_utf8(flag_svg_bytes("TR")).expect("utf8");
        assert!(tr.starts_with("<svg"));
        assert!(tr.contains("#E30A17"));

        let zz = String::from_utf8(flag_svg_bytes("ZZ")).expect("utf8");
        assert!(zz.starts_with("<svg"));
        assert!(zz.contains(">ZZ<"));
    }

    #[test]
    fn flag_art_detection_covers_only_painted_flags() {
        assert!(has_flag_art("tr"));
        assert!(has_flag_art("US"));
        assert!(!has_flag_art("AF"));
        assert!(!has_flag_art(""));
    }
}
