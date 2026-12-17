//! The latitude and longitude graticule's edge labels: where each meridian and parallel meets the
//! view's edges, placed along them and kept from crowding.
//!
//! The counterpart of [`crate::mapgrid::labels`] (the MGRS names), for the degrees graticule,
//! whose lines the graticule draws itself and whose labels this works out. Pure geometry: the
//! projection is handed in as a closure, so this is testable without a renderer.
//!
//! Why not the simpler "project the view's centre latitude once": with a bearing or a pitch the
//! meridians are not straight up the screen, and a label worked out that way lands off its edge.
//! Sampling each line and finding where it crosses the edge holds under both, at nine projections
//! a line.

use rustgis_map::graticule::{GraticuleStyle, label_of, ticks};

/// The view's four edges.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Edge {
    Top,
    Bottom,
    Left,
    Right,
}

/// An edge label placed: its text, its centre in points, and the edge it sits on.
#[derive(Clone, Debug, PartialEq)]
pub struct EdgeLabel {
    pub text: String,
    pub x: f64,
    pub y: f64,
    pub edge: Edge,
}

/// The view's size, in points.
#[derive(Clone, Copy, Debug)]
pub struct Canvas {
    pub width: f64,
    pub height: f64,
}

/// How many points a line is sampled at. Nine find the crossing on Mercator or a conic, whose
/// curvature over a view is small.
const SAMPLES: usize = 8;
/// A label's distance from the view's edge, in points.
const INSET: f64 = 3.0;
/// The least room between two labels of one edge, in points.
const GAP: f64 = 6.0;

/// The view's longitude and latitude reach (degrees), for the sampling interval.
#[derive(Clone, Copy, Debug)]
pub struct Span {
    pub lon_min: f64,
    pub lon_max: f64,
    pub lat_min: f64,
    pub lat_max: f64,
}

/// Longitude/latitude to the view, in points; both ways come from the caller (the view's own
/// projection, the globe included). `None` for a place the projection can't show.
pub struct Projection<'a> {
    pub to_screen: &'a dyn Fn(f64, f64) -> Option<(f64, f64)>,
}

impl Projection<'_> {
    fn sample(&self, lon: f64, lat: f64) -> Option<(f64, f64)> {
        (self.to_screen)(lon, lat).filter(|(x, y)| x.is_finite() && y.is_finite())
    }
}

/// Works out a frame's edge labels.
///
/// * `view`: the view's size, in points.
/// * `span`: the longitude and latitude the view covers.
/// * `step`: the interval, degrees, from [`GraticuleStyle::step_deg`].
/// * `style`: the format, the edges and the label size.
/// * `measure`: a text's width in points, as `text::measure` gives it.
/// * `proj`: the projection.
///
/// The labels come back edge by edge, top, bottom, left, right, each edge's own from left to
/// right or top to bottom.
pub fn place(
    view: Canvas,
    span: Span,
    step: f64,
    style: &GraticuleStyle,
    measure: &dyn Fn(&str) -> f64,
    proj: &Projection<'_>,
) -> Vec<EdgeLabel> {
    let mut out = Vec::new();
    if !style.draws_labels() || step <= 0.0 {
        return out;
    }
    let pt = style.label_pt();
    // The text box in points. Its height is egui's line height for the size, as mapgrid's is.
    let text_h = pt * 1.33 * 1.2;
    let edges = style.edges;

    // ---- Meridians, against the top and bottom edges.
    if edges.top || edges.bottom {
        let lons = ticks(span.lon_min, span.lon_max, step);
        // Each edge collects its own and is thinned on its own: labels of one edge must not
        // crowd each other, and one edge's loss is no other edge's.
        for (edge, want) in [(Edge::Top, edges.top), (Edge::Bottom, edges.bottom)] {
            if !want {
                continue;
            }
            let edge_y = if edge == Edge::Top { 0.0 } else { view.height };
            let mut placed: Vec<(f64, f64)> = Vec::new(); // (centre, half width)
            for lon in lons.iter().copied() {
                let Some(x) = meridian_crossing(lon, span.lat_min, span.lat_max, edge_y, proj) else {
                    continue;
                };
                let text = label_of(lon, true, step, style.format, style.hemisphere);
                let hw = measure(&text) / 2.0;
                if !fits(x, hw, view.width) || crowded(x, hw, &placed, GAP) {
                    continue;
                }
                let y = match edge {
                    Edge::Top => INSET + text_h / 2.0,
                    _ => view.height - INSET - text_h / 2.0,
                };
                placed.push((x, hw));
                out.push(EdgeLabel { text, x, y, edge });
            }
        }
    }

    // ---- Parallels, against the left and right edges. The polar caps draw no parallels, as the
    // lines themselves don't there.
    if edges.left || edges.right {
        let lats = ticks(span.lat_min.max(-89.9), span.lat_max.min(89.9), step);
        for (edge, want) in [(Edge::Left, edges.left), (Edge::Right, edges.right)] {
            if !want {
                continue;
            }
            let edge_x = if edge == Edge::Left { 0.0 } else { view.width };
            let mut placed: Vec<(f64, f64)> = Vec::new(); // (centre, half width)
            for lat in lats.iter().copied() {
                let Some(y) = parallel_crossing(lat, span.lon_min, span.lon_max, edge_x, proj) else {
                    continue;
                };
                let text = label_of(lat, false, step, style.format, style.hemisphere);
                let hw = measure(&text) / 2.0;
                if !fits(y, hw, view.height) || crowded(y, hw, &placed, GAP) {
                    continue;
                }
                let x = match edge {
                    Edge::Left => INSET + hw,
                    _ => view.width - INSET - hw,
                };
                placed.push((y, hw));
                out.push(EdgeLabel { text, x, y, edge });
            }
        }
    }
    out
}

/// Where meridian `lon` crosses the horizontal `y = edge_y`, in view points; `None` when it
/// doesn't cross in the view. The line is sampled and the crossing interpolated between the two
/// samples it lies between, so a turned or tilted meridian finds its edge all the same.
fn meridian_crossing(lon: f64, lat_min: f64, lat_max: f64, edge_y: f64, proj: &Projection<'_>) -> Option<f64> {
    let mut prev: Option<(f64, f64)> = None;
    for i in 0..=SAMPLES {
        let lat = lat_min + (lat_max - lat_min) * i as f64 / SAMPLES as f64;
        let Some(p) = proj.sample(lon, lat) else {
            prev = None;
            continue;
        };
        if let Some(q) = prev {
            if (q.1 - edge_y).abs() < 1e-9 {
                return Some(q.0);
            }
            // A sample sitting exactly on the edge is its own crossing too (a north-up view ends
            // its meridians there, and +0.0 carries the same signum as every other sample).
            if (p.1 - edge_y).abs() < 1e-9 {
                return Some(p.0);
            }
            if (q.1 - edge_y).signum() != (p.1 - edge_y).signum() {
                let t = (edge_y - q.1) / (p.1 - q.1);
                return Some(q.0 + (p.0 - q.0) * t);
            }
        }
        prev = Some(p);
    }
    None
}

/// Where parallel `lat` crosses the vertical `x = edge_x`; `None` when it doesn't in the view.
fn parallel_crossing(lat: f64, lon_min: f64, lon_max: f64, edge_x: f64, proj: &Projection<'_>) -> Option<f64> {
    let mut prev: Option<(f64, f64)> = None;
    for i in 0..=SAMPLES {
        let lon = lon_min + (lon_max - lon_min) * i as f64 / SAMPLES as f64;
        let Some(p) = proj.sample(lon, lat) else {
            prev = None;
            continue;
        };
        if let Some(q) = prev {
            if (q.0 - edge_x).abs() < 1e-9 {
                return Some(q.1);
            }
            // As above: a sample exactly on the edge is its own crossing.
            if (p.0 - edge_x).abs() < 1e-9 {
                return Some(p.1);
            }
            if (q.0 - edge_x).signum() != (p.0 - edge_x).signum() {
                let t = (edge_x - q.0) / (p.0 - q.0);
                return Some(q.1 + (p.1 - q.1) * t);
            }
        }
        prev = Some(p);
    }
    None
}

/// A label centred this near an edge stays whole inside the view.
fn fits(centre: f64, half: f64, side: f64) -> bool {
    centre - half >= INSET && centre + half <= side - INSET
}

/// Whether a label here would lie over one already placed on the same edge.
fn crowded(centre: f64, half: f64, placed: &[(f64, f64)], gap: f64) -> bool {
    placed.iter().any(|&(c, h)| (c - centre).abs() < h + half + gap)
}

#[cfg(test)]
mod tests {
    use super::*;
    use rustgis_map::graticule::GridEdges;

    /// A linear projection, longitude across and latitude down (north up), so the crossings are
    /// known exactly.
    fn linear(view: Canvas, span: Span) -> impl Fn(f64, f64) -> Option<(f64, f64)> {
        move |lon, lat| {
            let x = (lon - span.lon_min) / (span.lon_max - span.lon_min) * view.width;
            let y = (span.lat_max - lat) / (span.lat_max - span.lat_min) * view.height;
            (x.is_finite() && y.is_finite()).then_some((x, y))
        }
    }

    fn setup() -> (Canvas, Span) {
        (Canvas { width: 800.0, height: 600.0 }, Span { lon_min: 100.0, lon_max: 120.0, lat_min: 20.0, lat_max: 35.0 })
    }

    #[test]
    fn all_four_edges_get_labels() {
        let (view, span) = setup();
        let proj_fn = linear(view, span);
        let proj = Projection { to_screen: &proj_fn };
        let style = GraticuleStyle { edges: GridEdges { top: true, bottom: true, left: true, right: true }, ..Default::default() };
        let labels = place(view, span, 5.0, &style, &|t: &str| t.chars().count() as f64 * 6.0, &proj);
        assert!(labels.iter().any(|l| l.edge == Edge::Top));
        assert!(labels.iter().any(|l| l.edge == Edge::Bottom));
        assert!(labels.iter().any(|l| l.edge == Edge::Left));
        assert!(labels.iter().any(|l| l.edge == Edge::Right));
    }

    #[test]
    fn labels_sit_on_their_edge_and_inside_the_view() {
        let (view, span) = setup();
        let proj_fn = linear(view, span);
        let proj = Projection { to_screen: &proj_fn };
        let style = GraticuleStyle { edges: GridEdges { top: true, bottom: true, left: true, right: true }, ..Default::default() };
        let labels = place(view, span, 5.0, &style, &|t: &str| t.chars().count() as f64 * 6.0, &proj);
        for l in &labels {
            match l.edge {
                Edge::Top => assert!(l.y < view.height / 2.0, "top label near the top: {}", l.y),
                Edge::Bottom => assert!(l.y > view.height / 2.0),
                Edge::Left => assert!(l.x < view.width / 2.0),
                Edge::Right => assert!(l.x > view.width / 2.0),
            }
            assert!(l.x >= 0.0 && l.x <= view.width && l.y >= 0.0 && l.y <= view.height);
        }
    }

    #[test]
    fn a_crowded_edge_drops_labels_instead_of_overlapping() {
        let (view, span) = setup();
        let proj_fn = linear(view, span);
        let proj = Projection { to_screen: &proj_fn };
        // A degree of interval and a 60 point label: 800 points can't hold all 21.
        let style = GraticuleStyle { edges: GridEdges { top: false, bottom: true, left: false, right: false }, ..Default::default() };
        let labels = place(view, span, 1.0, &style, &|_| 60.0, &proj);
        let xs: Vec<f64> = labels.iter().map(|l| l.x).collect();
        for w in xs.windows(2) {
            assert!((w[1] - w[0]) >= 60.0, "labels keep a gap: {:?}", w);
        }
        assert!(labels.len() < 20, "some were dropped: {}", labels.len());
    }

    #[test]
    fn no_edges_means_no_labels() {
        let (view, span) = setup();
        let proj_fn = linear(view, span);
        let proj = Projection { to_screen: &proj_fn };
        let style = GraticuleStyle { edges: GridEdges { top: false, bottom: false, left: false, right: false }, ..Default::default() };
        assert!(place(view, span, 5.0, &style, &|_| 10.0, &proj).is_empty());
    }

    #[test]
    fn a_steeply_leaning_meridian_still_finds_its_crossing() {
        // A meridian that leans as it goes, so the crossing needs samples, not a centre latitude.
        let view = Canvas { width: 400.0, height: 400.0 };
        let span = Span { lon_min: 0.0, lon_max: 10.0, lat_min: 0.0, lat_max: 10.0 };
        let to_screen = |lon: f64, lat: f64| Some((lon * 40.0 + lat * 10.0, 400.0 - lat * 40.0));
        let proj = Projection { to_screen: &to_screen };
        let style = GraticuleStyle { edges: GridEdges { top: true, bottom: false, left: false, right: false }, ..Default::default() };
        let labels = place(view, span, 5.0, &style, &|_| 8.0, &proj);
        assert!(!labels.is_empty());
    }
}
