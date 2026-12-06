//! What the map's graticule draws (#1042): latitudes and longitudes, a measured grid of eastings
//! and northings in one projected system, the UTM zones with each zone's own grid, or the MGRS
//! grid with its grid zone designations and 100 km squares named.

use crate::Rgba;
use serde::{Deserialize, Serialize};

/// The lines of the map's graticule (View › Display › Graticule).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum GraticuleType {
    /// Latitudes and longitudes.
    #[default]
    Degrees,
    /// Eastings and northings in one projected system ([`crate::Map::graticule_crs`]): none is
    /// the map's own when it is projected, else the UTM zone (WGS 84) at the view's centre.
    Measured,
    /// The UTM zones (WGS 84) and their latitude bands, with the Norway and Svalbard exceptions,
    /// and in each zone its own eastings and northings once few zones are in view.
    Utm,
    /// The MGRS grid (NGA.STND.0037): the UTM zones and bands as grid zone designations, and in
    /// each of a few in view its own grid at a power of ten that suits the scale (100 km to
    /// 100 m), the 100 km lines heavier, named by grid zone designation or 100 km square. Nothing
    /// is drawn in the polar areas (UPS) yet.
    Mgrs,
}

impl GraticuleType {
    pub const ALL: [GraticuleType; 4] = [GraticuleType::Degrees, GraticuleType::Measured, GraticuleType::Utm, GraticuleType::Mgrs];

    /// The name a command takes.
    pub fn code(self) -> &'static str {
        match self {
            GraticuleType::Degrees => "degrees",
            GraticuleType::Measured => "measured",
            GraticuleType::Utm => "utm",
            GraticuleType::Mgrs => "mgrs",
        }
    }

    /// The name the interface shows.
    pub fn label(self) -> &'static str {
        match self {
            GraticuleType::Degrees => "Latitude and Longitude",
            GraticuleType::Measured => "Measured Grid",
            GraticuleType::Utm => "UTM Zones",
            GraticuleType::Mgrs => "MGRS",
        }
    }

    /// The type named `s` ([`code`](GraticuleType::code), in any case).
    pub fn from_name(s: &str) -> Option<GraticuleType> {
        GraticuleType::ALL.into_iter().find(|t| t.code().eq_ignore_ascii_case(s.trim()))
    }

    pub(crate) fn is_degrees(&self) -> bool {
        *self == GraticuleType::Degrees
    }
}

/// A measured graticule's coordinate system as a message or menu shows it: its first line, cut at
/// 60 characters (a WKT can run to thousands), with "…" where it was cut.
pub fn short_crs(crs: &str) -> String {
    let crs = crs.trim();
    let cut: String = crs.lines().next().unwrap_or_default().chars().take(60).collect();
    if cut.len() < crs.len() { format!("{cut}…") } else { cut }
}

// ----------------------------------------------------------------------------- style

/// The most lines a view shows when it picks the interval itself, as a layout's grid does.
pub const TARGET_LINES: f64 = 8.0;

/// The intervals a view or a user picks between, in degrees: the first of these that keeps a view
/// to [`TARGET_LINES`] lines is the automatic one. The layout grid draws from the same list (the
/// finer 0.001–0.005° are for street-level zooms it never sees).
pub const STEPS: [f64; 17] = [0.001, 0.002, 0.005, 0.01, 0.02, 0.05, 0.1, 0.25, 0.5, 1.0, 2.0, 5.0, 10.0, 15.0, 30.0, 45.0, 60.0];

/// The finest interval a hand-typed one may reach: finer has no meaning on a screen, and a
/// mistyped 1e-7 would hold the renderer all day.
pub const MIN_STEP: f64 = 0.001;
/// The coarsest interval: past 180° no two lines can both show.
pub const MAX_STEP: f64 = 180.0;

/// The line width in points when none is set (the theme's own).
pub const DEFAULT_WIDTH: f64 = 0.6;
pub const MAX_WIDTH: f64 = 4.0;

/// The label size in points when none is set: [`crate::layout::grid`]'s own, so a view and a
/// layout agree on what a degree reads as.
pub const DEFAULT_LABEL_PT: f64 = 10.0;
pub const MAX_LABEL_PT: f64 = 24.0;

/// The most tick values one frame generates, so a wild interval can't spend the memory.
pub const MAX_TICKS: usize = 400;

/// Whether an edge label reads decimal degrees (`112.5°`) or degrees, minutes and seconds
/// (`112°30′`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum CoordFormat {
    #[default]
    Decimal,
    Dms,
}

impl CoordFormat {
    pub const ALL: [CoordFormat; 2] = [CoordFormat::Decimal, CoordFormat::Dms];

    /// The name a command takes.
    pub fn code(self) -> &'static str {
        match self {
            CoordFormat::Decimal => "decimal",
            CoordFormat::Dms => "dms",
        }
    }

    /// The name the interface shows.
    pub fn label(self) -> &'static str {
        match self {
            CoordFormat::Decimal => "Decimal degrees",
            CoordFormat::Dms => "Degrees minutes seconds",
        }
    }

    pub fn from_name(s: &str) -> Option<CoordFormat> {
        match s.trim().to_ascii_lowercase().as_str() {
            "decimal" | "dd" => Some(CoordFormat::Decimal),
            "dms" => Some(CoordFormat::Dms),
            _ => None,
        }
    }
}

/// Which edges carry labels: meridians label the top and bottom, parallels the left and right.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct GridEdges {
    pub top: bool,
    pub bottom: bool,
    pub left: bool,
    pub right: bool,
}

impl Default for GridEdges {
    /// As a layout's grid starts: the bottom and the left.
    fn default() -> GridEdges {
        GridEdges { top: false, bottom: true, left: true, right: false }
    }
}

impl GridEdges {
    /// The menu's choices, in the order they are used.
    pub const ALL: [GridEdges; 5] = [
        GridEdges { top: false, bottom: true, left: true, right: false },
        GridEdges { top: true, bottom: true, left: true, right: true },
        GridEdges { top: false, bottom: true, left: true, right: true },
        GridEdges { top: false, bottom: false, left: false, right: false },
        GridEdges { top: true, bottom: true, left: true, right: false },
    ];

    /// The name a command takes; a combination that is none of the menu's is `custom`.
    pub fn code(&self) -> &'static str {
        match (self.top, self.bottom, self.left, self.right) {
            (false, true, true, false) => "bottomLeft",
            (true, true, true, true) => "all",
            (false, true, true, true) => "bottomLeftRight",
            (false, false, false, false) => "none",
            (true, true, true, false) => "topBottomLeft",
            _ => "custom",
        }
    }

    /// The name the interface shows.
    pub fn label(&self) -> &'static str {
        match self.code() {
            "bottomLeft" => "Bottom and left",
            "all" => "All four edges",
            "bottomLeftRight" => "Bottom, left and right",
            "none" => "None",
            "topBottomLeft" => "Top, bottom and left",
            _ => "Custom",
        }
    }

    /// Reads `"all"`, `"bottomLeft"`, `"bottom_left"` or an edge list such as `"top,right"`.
    pub fn from_name(s: &str) -> Option<GridEdges> {
        let t = s.trim().to_ascii_lowercase();
        let key = t.replace(['_', ' '], "");
        if let Some(e) = GridEdges::ALL.iter().find(|e| e.code().eq_ignore_ascii_case(&key)) {
            return Some(*e);
        }
        // An edge list turns every edge off, then on as each word says.
        if t.contains(',') {
            let mut e = GridEdges { top: false, bottom: false, left: false, right: false };
            for part in t.split(',').map(str::trim).filter(|p| !p.is_empty()) {
                match part {
                    "top" => e.top = true,
                    "bottom" => e.bottom = true,
                    "left" => e.left = true,
                    "right" => e.right = true,
                    _ => return None,
                }
            }
            return Some(e);
        }
        None
    }

    pub fn any(&self) -> bool {
        self.top || self.bottom || self.left || self.right
    }
}

/// The degrees graticule's interval, line width and edge labels. One value rather than seven
/// fields on the map, for they change together, are saved together, and a map that holds none of
/// it draws as it always did.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct GraticuleStyle {
    /// The interval between lines, degrees; 0 picks one for the view.
    pub step: f64,
    /// The line width, points; 0 = 主题默认（[`DEFAULT_WIDTH`]）.
    pub width: f64,
    /// Whether the edges are labelled.
    pub labels: bool,
    /// The label size, points.
    pub label_size: f64,
    /// The labels' color; none follows the lines' (opaque, however transparent they draw).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub label_color: Option<Rgba>,
    /// Whether the labels draw with a halo (the map's own, against what is under them).
    pub halo: bool,
    pub format: CoordFormat,
    /// `112.5°W`, rather than `-112.5°`.
    pub hemisphere: bool,
    pub edges: GridEdges,
}

impl Default for GraticuleStyle {
    fn default() -> GraticuleStyle {
        GraticuleStyle {
            step: 0.0,
            width: 0.0,
            // Labels on: the point of the edge labels is that a view reads its coordinates. Set
            // this false to keep an older project's look to itself until its user asks.
            labels: true,
            label_size: DEFAULT_LABEL_PT,
            label_color: None,
            halo: true,
            format: CoordFormat::Decimal,
            hemisphere: true,
            edges: GridEdges::default(),
        }
    }
}

impl GraticuleStyle {
    /// What a project file checks: a style wholly default is not written into it.
    pub fn is_default(&self) -> bool {
        *self == GraticuleStyle::default()
    }

    pub fn is_auto(&self) -> bool {
        !self.step.is_finite() || self.step <= 0.0
    }

    /// The width the lines draw at, in points.
    pub fn width_pt(&self) -> f64 {
        if self.width.is_finite() && self.width > 0.0 { self.width.clamp(0.1, MAX_WIDTH) } else { DEFAULT_WIDTH }
    }

    /// The size the labels draw at, in points.
    pub fn label_pt(&self) -> f64 {
        let pt = if self.label_size.is_finite() && self.label_size > 0.0 { self.label_size } else { DEFAULT_LABEL_PT };
        pt.clamp(4.0, MAX_LABEL_PT)
    }

    /// The interval this view uses, degrees: a hand-set one wins, clamped to what can be drawn;
    /// otherwise one picked for a view whose greater of longitude and latitude reach is `span`.
    pub fn step_deg(&self, span: f64) -> f64 {
        if self.is_auto() { auto_step(span) } else { self.step.clamp(MIN_STEP, MAX_STEP) }
    }

    /// Whether labels draw at all: asked for, on some edge.
    pub fn draws_labels(&self) -> bool {
        self.labels && self.edges.any()
    }
}

/// The interval for a view `span` degrees across: the first candidate that keeps it to
/// [`TARGET_LINES`] lines. The layout grid's own rule, so the screen and the sheet agree.
pub fn auto_step(span: f64) -> f64 {
    if !span.is_finite() || span.abs() <= 0.0 {
        return 1.0;
    }
    let span = span.abs();
    STEPS.iter().copied().find(|s| span / s <= TARGET_LINES).unwrap_or(MAX_STEP)
}

/// The tick values from `min` to `max` at `step`, at most [`MAX_TICKS`] of them.
///
/// Stepped by whole multiples of the interval rather than by adding it, so 0° stays 0° and a
/// degree doesn't drift into 0.9999….
pub fn ticks(min: f64, max: f64, step: f64) -> Vec<f64> {
    let mut out = Vec::new();
    if !(step.is_finite() && step > 0.0) || !(min.is_finite() && max.is_finite()) || max < min {
        return out;
    }
    let first = (min / step).ceil() as i64;
    let last = (max / step).floor() as i64;
    if last < first {
        return out;
    }
    for k in first..=last {
        if out.len() >= MAX_TICKS {
            break;
        }
        // k * step, and a -0.0 read as 0.0, so a label never says "-0°".
        let v = k as f64 * step;
        out.push(if v == 0.0 { 0.0 } else { v });
    }
    out
}

/// A tick value as its label reads it.
///
/// * `lon`: a longitude (E/W) or a latitude (N/S).
/// * `step`: decides the decimals (`0.25°` keeps two, `5°` keeps none) or the minutes and seconds
///   a DMS label keeps.
/// * The equator, the prime meridian and 180° carry no hemisphere letter, as a layout's grid
///   labels them.
pub fn label_of(v: f64, lon: bool, step: f64, format: CoordFormat, hemisphere: bool) -> String {
    let eps = step.abs().max(1e-9) * 1e-6;
    let a = v.abs();
    let d = match format {
        CoordFormat::Decimal => format!("{}°", decimal(a, step)),
        CoordFormat::Dms => dms(a, step),
    };
    let unsigned = a < eps || (a - 180.0).abs() < eps;
    if unsigned {
        d
    } else if hemisphere {
        let letter = match (lon, v > 0.0) {
            (true, true) => 'E',
            (true, false) => 'W',
            (false, true) => 'N',
            (false, false) => 'S',
        };
        format!("{d}{letter}")
    } else if v < 0.0 {
        format!("-{d}")
    } else {
        d
    }
}

/// `a` with the decimals its interval needs (at most four).
pub fn decimal(a: f64, step: f64) -> String {
    let places = (0..4usize).find(|&n| {
        let k = step * 10f64.powi(n as i32);
        (k - k.round()).abs() < 1e-6
    });
    format!("{a:.prec$}", prec = places.unwrap_or(4))
}

/// `a` degrees as `12°30′15″`, without the minutes or seconds its interval never reaches.
pub fn dms(a: f64, step: f64) -> String {
    let secs = (a * 3600.0).round();
    if !secs.is_finite() {
        return "0°".into();
    }
    let secs = secs as u64;
    let (d, m, s) = (secs / 3600, secs % 3600 / 60, secs % 60);
    let step_secs = (step.abs() * 3600.0).round() as u64;
    if step_secs.is_multiple_of(3600) && m == 0 && s == 0 {
        format!("{d}°")
    } else if step_secs.is_multiple_of(60) && s == 0 {
        format!("{d}°{m:02}′")
    } else {
        format!("{d}°{m:02}′{s:02}″")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn graticule_types_are_named_in_any_case() {
        for t in GraticuleType::ALL {
            assert_eq!(GraticuleType::from_name(&t.code().to_uppercase()), Some(t));
        }
        assert_eq!(GraticuleType::from_name(" utm "), Some(GraticuleType::Utm));
        assert_eq!(GraticuleType::from_name("Mgrs"), Some(GraticuleType::Mgrs));
        assert_eq!(GraticuleType::from_name("ups"), None);
    }

    #[test]
    fn a_long_or_multi_line_system_is_shown_cut() {
        assert_eq!(short_crs(" EPSG:2056 "), "EPSG:2056");
        assert_eq!(short_crs("PROJCS[\"x\",\n  GEOGCS[]]"), "PROJCS[\"x\",…");
        assert_eq!(short_crs(&"x".repeat(100)).chars().count(), 61);
    }

    #[test]
    fn auto_step_follows_the_eight_line_rule() {
        assert_eq!(auto_step(360.0), 45.0);
        assert_eq!(auto_step(180.0), 30.0);
        assert_eq!(auto_step(5.0), 1.0);
        assert_eq!(auto_step(2.0), 0.25);
        assert_eq!(auto_step(0.003), 0.001);
        assert_eq!(auto_step(0.0), 1.0);
    }

    #[test]
    fn a_manual_step_wins_and_is_clamped() {
        let base = GraticuleStyle::default();
        assert_eq!(GraticuleStyle { step: 5.0, ..base }.step_deg(360.0), 5.0);
        assert_eq!(base.step_deg(360.0), 45.0, "0 means auto");
        assert_eq!(GraticuleStyle { step: 0.000_001, ..base }.step_deg(1.0), MIN_STEP);
        assert_eq!(GraticuleStyle { step: 9999.0, ..base }.step_deg(1.0), MAX_STEP);
    }

    #[test]
    fn ticks_do_not_drift() {
        let t = ticks(-2.0, 2.0, 1.0);
        assert_eq!(t, vec![-2.0, -1.0, 0.0, 1.0, 2.0]);
        // A zero from the arithmetic carries no sign: a label never reads "-0°".
        assert!(!t.iter().any(|v| v.is_sign_negative() && *v == 0.0), "no negative zero");
        // A view edge -0.3° lands a hair off the multiple of 0.1, and the tick inside it is what
        // shows; a label exactly on the edge would be dropped for crowding the frame anyway.
        let fine = ticks(-0.3, 0.3, 0.1);
        assert_eq!(fine.len(), 5);
        assert!((fine[2] - 0.0).abs() < 1e-12);
    }

    #[test]
    fn decimal_labels_have_the_decimals_the_step_needs() {
        assert_eq!(label_of(120.0, true, 1.0, CoordFormat::Decimal, true), "120°E");
        assert_eq!(label_of(-112.5, true, 0.5, CoordFormat::Decimal, true), "112.5°W");
        assert_eq!(label_of(-112.5, true, 0.5, CoordFormat::Decimal, false), "-112.5°");
        assert_eq!(label_of(0.0, false, 1.0, CoordFormat::Decimal, true), "0°");
        assert_eq!(label_of(180.0, true, 15.0, CoordFormat::Decimal, true), "180°");
        // A quarter-degree interval keeps its two decimals on the whole degree too, so the labels
        // of one edge read with the same width.
        assert_eq!(label_of(30.0, false, 0.25, CoordFormat::Decimal, true), "30.00°N");
    }

    #[test]
    fn dms_labels_drop_what_the_step_does_not_need() {
        assert_eq!(label_of(112.5, true, 0.5, CoordFormat::Dms, true), "112°30′E");
        assert_eq!(label_of(112.0, true, 1.0, CoordFormat::Dms, true), "112°E");
        assert_eq!(label_of(112.5125, true, 0.0025, CoordFormat::Dms, true), "112°30′45″E");
    }

    #[test]
    fn edges_parse_from_codes_and_lists() {
        assert_eq!(GridEdges::from_name("all"), Some(GridEdges { top: true, bottom: true, left: true, right: true }));
        assert_eq!(GridEdges::from_name("bottom_left"), Some(GridEdges::default()));
        assert_eq!(GridEdges::from_name("top,right"), Some(GridEdges { top: true, bottom: false, left: false, right: true }));
        assert_eq!(GridEdges::from_name("none"), Some(GridEdges { top: false, bottom: false, left: false, right: false }));
        assert_eq!(GridEdges::from_name("sideways"), None);
        assert!(!GridEdges::from_name("none").unwrap().any());
    }

    #[test]
    fn labels_only_draw_when_asked_and_when_an_edge_is_on() {
        let mut s = GraticuleStyle::default();
        assert!(s.draws_labels());
        s.labels = false;
        assert!(!s.draws_labels());
        s.labels = true;
        s.edges = GridEdges { top: false, bottom: false, left: false, right: false };
        assert!(!s.draws_labels());
    }

    #[test]
    fn widths_fall_back_to_the_theme() {
        let s = GraticuleStyle::default();
        assert_eq!(s.width_pt(), DEFAULT_WIDTH);
        assert_eq!(s.label_pt(), DEFAULT_LABEL_PT);
        let wide = GraticuleStyle { width: 99.0, label_size: 99.0, ..s };
        assert_eq!(wide.width_pt(), MAX_WIDTH);
        assert_eq!(wide.label_pt(), MAX_LABEL_PT);
    }

    #[test]
    fn a_default_style_round_trips_and_a_custom_one_names_its_parts() {
        // A wholly default style is what serde skips, and what an old project reads back as.
        assert!(GraticuleStyle::default().is_default());
        let json = serde_json::to_string(&GraticuleStyle { step: 0.25, ..Default::default() }).unwrap();
        assert!(json.contains("\"step\":0.25"), "{json}");
        assert!(json.contains("\"labelSize\":10.0"), "{json}");
        assert!(json.contains("\"format\":\"decimal\""), "{json}");
        let back: GraticuleStyle = serde_json::from_str(&json).unwrap();
        assert_eq!(back, GraticuleStyle { step: 0.25, ..Default::default() });
    }
}
