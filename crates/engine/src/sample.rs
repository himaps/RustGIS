//! The built-in sample project: a world map from Natural Earth (public domain) data.
//! Both worldviews' countries are built in; nothing is ever downloaded.

use rustgis_data::io::read_geojson;
use rustgis_geom::{Coord, lonlat_to_merc};
use rustgis_map::{Bookmark, Camera, ClassMethod, Marker, Ramp, Renderer, Rgba, Symbol};

use crate::Project;

pub use rustgis_render::sample_data::{
    CITIES, COUNTRIES, COUNTRIES_CHN, LAKES, RIVERS, View, Worldview, countries, dataset, set_view, text, view, worldview,
};

/// Whether [`system_worldview`] gives China's view, the default: on unless a test turns it off.
/// The engine's unit tests give China's view without asking (their samples are written for it);
/// its integration tests, which link the library as it ships, turn this off with
/// [`detect_worldview`] and get the world view, as upstream's are written for. Nothing is ever
/// downloaded: both views are built in.
static DETECT: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(!cfg!(test));

/// Turns giving China's view on or off, for the engine's integration tests, which call it before
/// their first session: off, they get the world view unless `RUSTGIS_WORLDVIEW` names another,
/// which always comes first.
#[doc(hidden)]
pub fn detect_worldview(on: bool) {
    DETECT.store(on, std::sync::atomic::Ordering::Relaxed);
}

/// The worldview this system calls for: `RUSTGIS_WORLDVIEW` (a view's code, `chn` or `default`)
/// when set and known, else China's. Nothing is looked up over the network, and nothing is
/// downloaded: both views are built in. Test builds of the engine don't look at the system.
pub fn system_worldview() -> Worldview {
    if cfg!(test) {
        return Worldview::CHINA;
    }
    if !DETECT.load(std::sync::atomic::Ordering::Relaxed) {
        return Worldview::WORLD;
    }
    std::env::var("RUSTGIS_WORLDVIEW").ok().and_then(|v| Worldview::from_code(&v)).unwrap_or(Worldview::CHINA)
}

/// The worldview a preference asks for: a view's code, or the system's for `auto` (or anything
/// unknown).
pub fn wanted_worldview(pref: &str) -> Worldview {
    Worldview::from_code(pref).unwrap_or_else(system_worldview)
}

/// The view the preferences ask for: the worldview's (see [`wanted_worldview`]).
pub fn wanted_view(pref: &str) -> View {
    View::new(wanted_worldview(pref))
}

/// Applies the worldview preferences (see [`wanted_view`]) and returns the view asked for. Both
/// views are built in, so it shows at once.
pub fn apply_view(pref: &str) -> View {
    let v = wanted_view(pref);
    set_view(v);
    v
}

fn cam(lon: f64, lat: f64, res: f64) -> Camera {
    Camera { center: lonlat_to_merc(Coord::new(lon, lat)), res, bearing: 0.0, pitch: 0.0 }
}

/// Whether the project has a layer named `Countries` holding exactly the built-in countries of
/// view `v` (the sample's, whether or not it may be swapped).
pub fn holds_countries(s: &crate::Session, v: View) -> bool {
    dataset(v).is_some_and(|d| s.map().layers.iter().any(|l| l.name == "Countries" && l.dataset.features == d.features))
}

/// Swaps an untouched sample project's countries from view `from` to `to`: only in a project
/// that is unsaved, unchanged and has nothing to undo, and only a layer named `Countries` holding
/// exactly the built-in countries of `from`. Returns whether a layer was swapped.
///
/// It runs on the UI thread, where the app applies a chosen worldview, and copies the view's
/// countries read ahead of time. The copy shares the features (`Features` is copy on write):
/// measured at 15 µs for a built-in view.
pub fn swap_countries(s: &mut crate::Session, from: View, to: View) -> bool {
    if from == to || s.dirty() || s.path.is_some() || s.can_undo() {
        return false;
    }
    let (Some(old), Some(new)) = (dataset(from), dataset(to)) else {
        return false;
    };
    let Some(l) = s.map_mut().layers.iter_mut().find(|l| l.name == "Countries" && l.dataset.features == old.features) else {
        return false;
    };
    l.dataset = new.clone();
    l.selection.clear();
    l.touch_geometry();
    true
}

/// Slate gray country borders: visible against both the near-white lowest population class and the ocean.
const COUNTRY_BORDER: Rgba = Rgba::rgb(0x7D, 0x8C, 0x96);

/// "World Atlas": countries by population, cities sized by population, rivers and lakes.
pub fn world_project() -> Project {
    // The China view (the default) never changes, and `Features` is copy-on-write, so caching
    // the built project avoids re-parsing the five GeoJSON files and recomputing Jenks breaks on
    // every sample open and test. Renew live map and layer instance ids on each copy so a fresh
    // sample session never shares identities with an earlier one.
    if view() == View::CHINA {
        static CHINA_WORLD: std::sync::OnceLock<Project> = std::sync::OnceLock::new();
        let mut p = CHINA_WORLD
            .get_or_init(|| {
                // This bundled project is shared by later sessions, even if its first caller cancels.
                let _probe = rustgis_data::progress::install(None);
                build_world_project(COUNTRIES_CHN)
            })
            .clone();
        for map in &mut p.maps {
            map.renew_instance_id();
            for layer in &mut map.layers {
                layer.renew_instance_id();
            }
        }
        return p;
    }
    build_world_project(COUNTRIES)
}

fn build_world_project(countries_text: &str) -> Project {
    let mut p = Project::new("World Atlas");
    // A finished atlas drawn in Web Mercator, not a new project: a layer added to it doesn't give
    // it a system.
    p.crs_from_first_layer = false;
    let map = p.map_mut();
    map.name = "World".into();
    map.basemap = rustgis_map::Basemap::Ocean;
    let mut add = |name: &str, text: &str| read_geojson(text, name).ok().map(|(ds, _)| map.add_dataset(ds));
    let countries = add("Countries", countries_text);
    let lakes = add("Lakes", LAKES);
    let rivers = add("Rivers", RIVERS);
    let cities = add("Cities", CITIES);
    if let Some(l) = countries.and_then(|id| map.layer_mut(id)) {
        let base = Symbol { fill: Rgba::rgb(200, 200, 200), stroke: COUNTRY_BORDER, stroke_width: 0.6, size: 0.0, marker: Marker::Circle };
        if let Ok(r) = Renderer::graduated(&l.dataset, &[], "pop_est", 5, ClassMethod::NaturalBreaks, Ramp::Lagoon, base) {
            l.renderer = r;
            l.renderer.map_symbols(|s| {
                s.stroke = COUNTRY_BORDER;
                s.stroke_width = 0.6;
            });
        }
        l.labels.enabled = true;
        l.labels.default.field = "name".into();
        l.labels.default.size = 8.5;
        l.labels.default.color = Rgba::rgb(0x33, 0x3A, 0x44);
    }
    if let Some(l) = lakes.and_then(|id| map.layer_mut(id)) {
        l.renderer = Renderer::Single(Symbol {
            fill: Rgba::rgb(0x9C, 0xC6, 0xE0),
            stroke: Rgba::rgb(0x6E, 0xA4, 0xC8),
            stroke_width: 0.5,
            size: 0.0,
            marker: Marker::Circle,
        });
    }
    if let Some(l) = rivers.and_then(|id| map.layer_mut(id)) {
        l.renderer = Renderer::Single(Symbol {
            fill: Rgba::rgb(0x4F, 0x8F, 0xC6),
            stroke: Rgba::rgb(0x4F, 0x8F, 0xC6),
            stroke_width: 1.2,
            size: 0.0,
            marker: Marker::Circle,
        });
    }
    if let Some(l) = cities.and_then(|id| map.layer_mut(id)) {
        let base = Symbol {
            fill: Rgba::new(0xE0, 0x6A, 0x3B, 220),
            stroke: Rgba::rgb(255, 255, 255),
            stroke_width: 0.8,
            size: 6.0,
            marker: Marker::Circle,
        };
        if let Ok(r) = Renderer::proportional(&l.dataset, &[], "pop_max", base) {
            l.renderer = r;
            if let Renderer::Proportional { min_size, max_size, .. } = &mut l.renderer {
                *min_size = 3.5;
                *max_size = 18.0;
            }
        }
        l.labels.default.field = "name".into();
        l.labels.default.size = 8.0;
        l.labels.default.bold = true;
        l.labels.default.color = Rgba::rgb(0x5A, 0x2A, 0x14);
        l.max_scale = None;
    }
    map.bookmarks = vec![
        Bookmark::new("World", cam(10.0, 15.0, 26_000.0)),
        Bookmark::new("Europe", cam(12.0, 50.0, 5_200.0)),
        Bookmark::new("Africa", cam(19.0, 2.0, 8_500.0)),
        Bookmark::new("Americas", cam(-80.0, 12.0, 15_000.0)),
        Bookmark::new("East Asia", cam(118.0, 32.0, 6_500.0)),
    ];
    map.camera = cam(10.0, 18.0, 26_000.0);
    p
}
