//! Times map renders with a built-in worldview (#1750): the world outline every basemap draws
//! and a Countries layer, both from one countries file, at world, Europe and city zoom.
//!
//! `cargo run --release -p rustgis-render --example worldview_bench [chn|default]`
//!
//! Both views' countries are built in (China's, the distribution's default, or Natural Earth's);
//! a view with a larger countries file would draw its world outline from levels of detail, part
//! by part.
use rustgis_geom::{Coord, lonlat_to_merc};
use rustgis_map::{Basemap, Camera, Map};
use rustgis_render::sample_data::View as WorldView;
use rustgis_render::{View, render};

fn main() {
    let wv = match std::env::args().nth(1).as_deref() {
        Some("default") | Some("world") => WorldView::WORLD,
        _ => WorldView::CHINA,
    };
    let t = std::time::Instant::now();
    rustgis_render::prepare_world(wv);
    println!("prepare_world: {:.0} ms", t.elapsed().as_secs_f64() * 1000.0);
    let Some(ds) = rustgis_render::sample_data::dataset(wv) else { return };
    let mut m = Map::new("m");
    let id = m.add_dataset(ds.clone());
    if let Some(l) = m.layer_mut(id) {
        l.labels.enabled = true;
    }
    let views = [("world", 0.0, 20.0, 27_000.0), ("Europe", 10.0, 50.0, 5_000.0), ("city", 2.35, 48.85, 150.0)];
    let variants: [(&str, bool, bool); 3] = [("both", true, true), ("outline only", true, false), ("layer only", false, true)];
    for (vname, lon, lat, res) in views {
        for (name, outline, layer) in variants {
            m.basemap = if outline { Basemap::default() } else { Basemap::Blank };
            if let Some(l) = m.layer_mut(id) {
                l.visible = layer;
            }
            let frame = |i: usize| {
                let c = lonlat_to_merc(Coord::new(lon, lat));
                let camera = Camera { center: Coord::new(c.x + i as f64 * res * 3.0, c.y), res, bearing: 0.0, pitch: 0.0 };
                View { width: 1480.0, height: 900.0, pixels_per_point: 1.0, camera, sky: false }
            };
            // The first frame at a zoom builds its display level; then the caches are warm.
            let t = std::time::Instant::now();
            let _ = render(&mut m, &frame(0));
            let cold = t.elapsed().as_secs_f64() * 1000.0;
            for i in 1..3 {
                let _ = render(&mut m, &frame(i));
            }
            let n = 15;
            let t = std::time::Instant::now();
            for i in 0..n {
                let _ = render(&mut m, &frame(i));
            }
            let warm = t.elapsed().as_secs_f64() * 1000.0 / n as f64;
            if outline && layer {
                println!("{vname:7} {name:13}: {warm:6.1} ms/frame, first {cold:6.1} ms");
            } else {
                println!("{vname:7} {name:13}: {warm:6.1} ms/frame");
            }
        }
    }
}
