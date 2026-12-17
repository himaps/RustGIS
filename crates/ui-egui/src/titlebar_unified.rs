//! The title bar the app draws itself (Windows and Linux): the metrics the app reports, the band
//! the map tabs take inside the header, and the eight-way resize border.
//!
//! Everything that is *new* lives here, so `chrome::header()` only grows one hook line and the
//! upstream file stays cheap to rebase.

use egui::Rect;

// The members only a title bar the app draws needs (the metrics' answer, the caption buttons) are
// the only users of chrome's layout types; the tab strip the web page shares needs none of them.
#[cfg(any(target_os = "windows", target_os = "linux"))]
use crate::chrome::{HeaderLayout, TitlebarMetrics};
use crate::{RustGisApp, mapview, theme::Tokens};

/// The least width the tab strip is worth drawing: narrower and the tabs would be all arrows.
/// Below this the header falls back to the old centred title, so nothing ever "half renders".
pub const MIN_TAB_STRIP: f32 = 180.0;
/// Gap kept between the tabs and the command search box.
pub const TAB_SEARCH_GAP: f32 = 8.0;
/// What a title bar the app draws itself reports: no native caption is drawn, so the 34pt header
/// *is* it, and the three buttons take the right end. Double-click always zooms; neither Windows
/// nor a Linux desktop hands egui its own "double-click the title bar" preference. The constant
/// behind it lives in the window buttons, so this is the answer on those two systems only.
#[cfg(any(target_os = "windows", target_os = "linux"))]
pub fn metrics() -> TitlebarMetrics {
    TitlebarMetrics::UNIFIED
}

/// The band the map tabs may use: from the end of the Quick Access Toolbar to just left of the
/// command search box. `None` when that is too narrow to be useful.
pub fn tabs_band(full: Rect, qat_end: f32, search_left: f32) -> Option<Rect> {
    let right = search_left - TAB_SEARCH_GAP;
    (right - qat_end >= MIN_TAB_STRIP).then(|| Rect::from_min_max(egui::pos2(qat_end, full.min.y), egui::pos2(right, full.max.y)))
}

/// Draws the map tabs into `band`. The header paints its own background, so this is the map view's
/// strip without its fill; everything else (drag, overflow arrows, close, context menu) is shared.
pub fn draw_tabs(app: &mut RustGisApp, ui: &mut egui::Ui, t: &Tokens, band: Rect) {
    mapview::view_tabs_at(app, ui, t, band);
}

/// Draws the caption buttons in the band reserved by `layout.right_pad`. The buttons are a
/// window's caption; the web page has none, and its build doesn't carry them.
#[cfg(any(target_os = "windows", target_os = "linux"))]
pub fn draw_buttons(ui: &mut egui::Ui, layout: HeaderLayout, full: Rect, dark: bool) {
    use crate::chrome::HEADER_PAD;

    if layout.right_pad <= 0.0 {
        return;
    }
    // `full` is the header's content rect; the panel's right margin is HEADER_PAD, so the window's
    // right edge is `full.max.x + HEADER_PAD` — the same expression the drag region uses.
    let right = full.max.x + HEADER_PAD;
    let area = Rect::from_min_max(egui::pos2(right - layout.right_pad, full.min.y), egui::pos2(right, full.max.y));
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

#[cfg(test)]
mod tests {
    use super::*;
    use egui::pos2;

    /// A band `width` wide: `search_left` sits `TAB_SEARCH_GAP` past its right edge.
    fn band(width: f32) -> Option<Rect> {
        tabs_band(Rect::from_min_max(pos2(0.0, 0.0), pos2(1480.0, 34.0)), 210.0, 210.0 + width + TAB_SEARCH_GAP)
    }

    #[test]
    fn a_narrow_band_is_not_used_at_all() {
        assert!(band(MIN_TAB_STRIP - 1.0).is_none());
        assert!(band(MIN_TAB_STRIP + 1.0).is_some());
    }

    #[test]
    fn the_band_stops_short_of_the_search_box() {
        let r = band(400.0).unwrap();
        assert_eq!(r.min.x, 210.0);
        assert_eq!(r.max.x, 210.0 + 400.0);
    }
}
