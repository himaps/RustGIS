//! Windows' unified title bar: the metrics the app reports, and the eight-way resize border.
//!
//! Everything that is *new* lives here, so `chrome::header()` only grows one hook line and the
//! upstream file stays cheap to rebase.

use egui::Rect;

use crate::chrome::{HeaderLayout, HEADER_PAD, TitlebarMetrics};
use crate::RustGisApp;

/// What Windows reports: no native caption is drawn, so the 34pt header *is* it, and the three
/// buttons take the right end. Double-click always zooms; Windows has no such preference.
pub fn metrics() -> TitlebarMetrics {
    TitlebarMetrics::WINDOWS
}

/// Draws the caption buttons in the band reserved by `layout.right_pad`.
pub fn draw_buttons(ui: &mut egui::Ui, layout: HeaderLayout, full: Rect, dark: bool) {
    if layout.right_pad <= 0.0 {
        return;
    }
    // `full` is the header's content rect; the panel's right margin is HEADER_PAD, so the window's
    // right edge is `full.max.x + HEADER_PAD` — the same expression the drag region uses.
    let right = full.max.x + HEADER_PAD;
    let area = Rect::from_min_max(
        egui::pos2(right - layout.right_pad, full.min.y),
        egui::pos2(right, full.max.y),
    );
    crate::windowbuttons::show(ui, area, dark);
}

/// The resize band at the window's edges, in points.
const RESIZE_BAND: f32 = 6.0;

/// With no decorations there is no system border: hit-test the eight directions and hand the drag
/// to the window system (`BeginResize`), which keeps the resize loop native (and DPI aware).
///
/// Call **after** every panel is drawn, so the band sits above the header's own controls.
pub fn resize_borders(app: &RustGisApp, ctx: &egui::Context) {
    if app.ui.titlebar.is_none() {
        return;
    }
    if ctx.input(|i| i.viewport().maximized.unwrap_or(false)) {
        return; // A maximised window has no border to drag.
    }
    let Some(p) = ctx.input(|i| i.pointer.hover_pos()) else {
        return;
    };
    let r = ctx.content_rect();
    if !r.contains(p) {
        return;
    }
    let (west, east) = (p.x - r.min.x < RESIZE_BAND, r.max.x - p.x < RESIZE_BAND);
    let (north, south) = (p.y - r.min.y < RESIZE_BAND, r.max.y - p.y < RESIZE_BAND);

    use egui::viewport::ResizeDirection as Dir;
    let dir = match (west, east, north, south) {
        (true, _, true, _) => Dir::NorthWest,
        (_, true, true, _) => Dir::NorthEast,
        (true, _, _, true) => Dir::SouthWest,
        (_, true, _, true) => Dir::SouthEast,
        (true, _, _, _) => Dir::West,
        (_, true, _, _) => Dir::East,
        (_, _, true, _) => Dir::North,
        (_, _, _, true) => Dir::South,
        _ => return,
    };
    ctx.set_cursor_icon(match dir {
        Dir::North | Dir::South => egui::CursorIcon::ResizeVertical,
        Dir::East | Dir::West => egui::CursorIcon::ResizeHorizontal,
        Dir::NorthEast | Dir::SouthWest => egui::CursorIcon::ResizeNeSw,
        Dir::NorthWest | Dir::SouthEast => egui::CursorIcon::ResizeNwSe,
    });
    if ctx.input(|i| i.pointer.any_pressed()) {
        ctx.send_viewport_cmd(egui::ViewportCommand::BeginResize(dir));
    }
}
