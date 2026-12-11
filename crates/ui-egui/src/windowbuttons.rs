//! The caption buttons of a window the app draws itself, on Windows and on Linux: minimise,
//! maximise/restore, close. Nothing here is Windows-only; the module is left out of the web page
//! and the phone, which have no window to caption.
//!
//! The window is created without decorations (`with_decorations(false)`), so nothing draws a caption
//! but us. Drop this file at `crates/ui-egui/src/windowbuttons.rs` and add `pub mod windowbuttons;`
//! to `crates/ui-egui/src/lib.rs`.
//!
//! `BUTTON_W` is a *logical* width: Windows scales the physical box (46 at 100%, 69 at 150%) and
//! the logical size stays 46, so this constant is DPI invariant and needs no `scale_factor`.

use egui::{Color32, CornerRadius, Rect, Sense, Stroke, StrokeKind, Ui, ViewportCommand, pos2, vec2};

/// One caption button's width, in points.
pub const BUTTON_W: f32 = 46.0;
/// The three buttons together: what `TitlebarMetrics::right_inset` must report.
pub const STRIP_W: f32 = BUTTON_W * 3.0;

/// Size of the glyph inside each button.
const GLYPH: f32 = 10.0;

/// Draws the three buttons right-aligned in `area` and runs the one clicked.
///
/// Call it **after** the header's drag region is registered (`chrome::header` does that first), so
/// these win the pointer: egui gives an overlapping press to the widget registered last.
pub fn show(ui: &mut Ui, area: Rect, dark: bool) {
    let maximized = ui.ctx().input(|i| i.viewport().maximized).unwrap_or(false);

    let close = Rect::from_min_max(pos2(area.max.x - BUTTON_W, area.min.y), area.max);
    let zoom = Rect::from_min_max(pos2(close.min.x - BUTTON_W, area.min.y), pos2(close.min.x, area.max.y));
    let mini = Rect::from_min_max(pos2(zoom.min.x - BUTTON_W, area.min.y), pos2(zoom.min.x, area.max.y));

    let hover = if dark { Color32::from_rgb(0x2e, 0x2e, 0x2e) } else { Color32::from_rgb(0xe9, 0xe9, 0xe9) };
    let close_hover = Color32::from_rgb(0xc4, 0x2b, 0x1c);
    let glyph = if dark { Color32::from_rgb(0xea, 0xea, 0xea) } else { Color32::from_rgb(0x1f, 0x1f, 0x1f) };

    let (h_mini, h_zoom, h_close) = (ui.rect_contains_pointer(mini), ui.rect_contains_pointer(zoom), ui.rect_contains_pointer(close));

    // 1) fills, before the glyphs
    if h_mini {
        ui.painter().rect_filled(mini, CornerRadius::ZERO, hover);
    }
    if h_zoom {
        ui.painter().rect_filled(zoom, CornerRadius::ZERO, hover);
    }
    if h_close {
        ui.painter().rect_filled(close, CornerRadius::ZERO, close_hover);
    }
    let close_glyph = if h_close { Color32::WHITE } else { glyph };

    // 2) glyphs, painted as lines: × − □ differ by font, Windows' own do not
    let c = mini.center();
    ui.painter().line_segment([pos2(c.x - GLYPH / 2.0, c.y), pos2(c.x + GLYPH / 2.0, c.y)], Stroke::new(1.0, glyph));

    let c = zoom.center();
    if maximized {
        let behind = Rect::from_center_size(pos2(c.x + 1.5, c.y + 1.5), vec2(GLYPH, GLYPH));
        let front = Rect::from_center_size(pos2(c.x - 1.0, c.y - 1.0), vec2(GLYPH, GLYPH));
        ui.painter().rect_stroke(behind, CornerRadius::ZERO, Stroke::new(1.0, glyph), StrokeKind::Inside);
        ui.painter().rect_stroke(front, CornerRadius::ZERO, Stroke::new(1.0, glyph), StrokeKind::Inside);
    } else {
        let box_ = Rect::from_center_size(c, vec2(GLYPH, GLYPH));
        ui.painter().rect_stroke(box_, CornerRadius::ZERO, Stroke::new(1.0, glyph), StrokeKind::Inside);
    }

    let c = close.center();
    let x = GLYPH / 2.0;
    ui.painter().line_segment([pos2(c.x - x, c.y - x), pos2(c.x + x, c.y + x)], Stroke::new(1.2, close_glyph));
    ui.painter().line_segment([pos2(c.x - x, c.y + x), pos2(c.x + x, c.y - x)], Stroke::new(1.2, close_glyph));

    // 3) hit tests last: they beat the drag region registered earlier
    let press = |ui: &mut Ui, r: Rect, id: &str, label: &str| -> bool {
        let resp = ui.interact(r, egui::Id::unique(id), Sense::click());
        resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, label));
        resp.on_hover_text(label).clicked()
    };
    if press(ui, mini, "win_min", tl!("Minimize")) {
        ui.ctx().send_viewport_cmd(ViewportCommand::Minimized(true));
    }
    if press(ui, zoom, "win_zoom", tl!("Maximize")) {
        ui.ctx().send_viewport_cmd(ViewportCommand::Maximized(!maximized));
    }
    if press(ui, close, "win_close", tl!("Close")) {
        ui.ctx().send_viewport_cmd(ViewportCommand::Close);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_strip_is_three_buttons_wide() {
        assert_eq!(STRIP_W, 138.0);
        assert_eq!(STRIP_W, BUTTON_W * 3.0);
    }
}
