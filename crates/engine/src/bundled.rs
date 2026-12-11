//! The bundled standard maps the installation carries (`china/` beside the executable, or
//! `/usr/share/rustgis/china` in the deb): each bundle is a `manifest.json` naming its GeoPackage,
//! its approval number and the tables to read, and `layer.addBundle` turns one into a layer group
//! whose credit shows at the map's bottom right while the group is visible.

use std::path::PathBuf;

/// One bundled standard map, read from its `manifest.json`.
#[derive(serde::Deserialize)]
pub struct Manifest {
    pub id: String,
    pub name: String,
    /// The approval number the map was published under ("GS(2026)4921号"): the credit's head.
    pub approval: String,
    pub source: String,
    /// The GeoPackage file name inside the bundle's folder.
    pub geometry: String,
    #[serde(default)]
    pub crs: Option<String>,
    /// Bottom first: each one is added over the last, so the array is the drawing order.
    pub layers: Vec<BundleLayer>,
    /// Subgroups the layers gather into, made once every layer has landed: the Layers pane shows
    /// a six-tier annotation set as one row. None leaves every layer at the group's own level.
    #[serde(default)]
    pub groups: Vec<BundleGroup>,
    #[serde(default)]
    pub license: Option<String>,
    /// The basemap the map takes when the bundle lands, as `map.basemap` takes it
    /// (`{"name":"blank","color":"#AAC6EE"}`: the sea under the land). None keeps the map's.
    #[serde(default)]
    pub basemap: Option<serde_json::Value>,
    /// The view the bundle frames itself to, `[min_x, min_y, max_x, max_y]`; none frames its
    /// layers' own extent (which for a map with the South China Sea in it is most of the sea).
    #[serde(default)]
    pub extent: Option<[f64; 4]>,
}

/// One table of a bundled GeoPackage: the name the layer shows and the name the reader asks for.
#[derive(serde::Deserialize)]
pub struct BundleLayer {
    /// The layer's name in the panel: 省级行政区界.
    pub name: String,
    /// The GeoPackage table: 中国_省_A_审图号GS（2026）4921号.
    pub table: String,
    /// A definition query the layer takes as it lands (`tier = 0`): one table arrives as several
    /// layers, each showing a part of it. None shows every feature.
    #[serde(default)]
    pub r#where: Option<String>,
    /// The style it takes as it lands, in the keys `cmd::bundle::apply_style` reads
    /// (`fill`, `outline`, `width`, `scale`, `marker`, `lineStrokes`, `labels`). None takes the
    /// reader's own.
    #[serde(default)]
    pub style: Option<serde_json::Value>,
}

/// A subgroup the bundle's layers gather into, so the Layers pane shows one row for them rather
/// than one per tier (`注记·海岛` for six island layers).
#[derive(serde::Deserialize)]
pub struct BundleGroup {
    /// The subgroup's name in the pane.
    pub name: String,
    /// The bundle's layer names that go into it, as `layers[].name` spells them.
    pub layers: Vec<String>,
}

impl Manifest {
    /// The bundle's GeoPackage, inside its folder.
    pub fn file(&self) -> PathBuf {
        dir().join(&self.geometry)
    }

    /// The credit line a group built from this bundle carries: approval first, then the source.
    pub fn credit_line(&self) -> String {
        format!("{} · {}", self.approval, self.source)
    }
}

/// Where the bundles live: `RUSTGIS_BUNDLES` says so for a test or a portable arrangement;
/// otherwise the `china/` folder beside the executable (the source tree, the portable zip and
/// the NSIS install all have it there), else the deb's folder.
fn dir() -> PathBuf {
    // A test points this at the repository's own packaging/china (setting an environment
    // variable needs unsafe, which this crate forbids).
    #[cfg(test)]
    if let Some(p) = test_dir().lock().unwrap_or_else(|e| e.into_inner()).clone() {
        return p;
    }
    if let Some(d) = std::env::var_os("RUSTGIS_BUNDLES") {
        return PathBuf::from(d);
    }
    if let Ok(exe) = std::env::current_exe()
        && let Some(p) = exe.parent().map(|p| p.join("china"))
        && p.is_dir()
    {
        return p;
    }
    if cfg!(windows) { PathBuf::from(r"C:\Program Files\RustGIS\china") } else { PathBuf::from("/usr/share/rustgis/china") }
}

/// The folder a test's bundles are read from, over everything else.
#[cfg(test)]
fn test_dir() -> &'static std::sync::Mutex<Option<PathBuf>> {
    use std::sync::Mutex;
    static DIR: Mutex<Option<PathBuf>> = Mutex::new(None);
    &DIR
}

/// The bundle named `id`, if the installation carries it.
pub fn manifest(id: &str) -> Option<Manifest> {
    let m: Manifest = serde_json::from_str(&std::fs::read_to_string(dir().join("manifest.json")).ok()?).ok()?;
    (m.id == id).then_some(m)
}

/// Every bundle the installation carries, in name order. The menu lists what this returns, so a
/// bundle added to the folder appears there without a code change.
pub fn installed() -> Vec<Manifest> {
    let mut out: Vec<Manifest> = std::fs::read_dir(dir())
        .into_iter()
        .flatten()
        .filter_map(|e| e.ok())
        .filter(|e| e.path().extension().is_some_and(|x| x == "json"))
        .filter_map(|e| std::fs::read_to_string(e.path()).ok())
        .filter_map(|text| serde_json::from_str(&text).ok())
        .collect();
    out.sort_by(|a, b| a.name.cmp(&b.name));
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Project, Session};
    use serde_json::json;

    /// The repository's own payload, as the installers ship it.
    fn repo_china() -> PathBuf {
        let mut p = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
        p.pop();
        p.pop();
        p.join("packaging").join("china")
    }

    #[test]
    fn the_china_bundle_becomes_one_credited_group() {
        *test_dir().lock().unwrap_or_else(|e| e.into_inner()) = Some(repo_china());
        assert_eq!(installed().len(), 1, "the payload carries one manifest");
        let m = manifest("china-admin-2026").expect("the china bundle");
        assert_eq!(m.credit_line(), "GS(2026)4921号 · 自然资源部标准地图服务系统");

        let mut s = Session::new(Project::default());
        let r = s.run("layer.addBundle", &json!({ "id": "china-admin-2026" })).unwrap();
        assert_eq!(r["added"], json!(11), "five boundary tables and six island tiers");
        let g = &s.map().groups[0];
        assert_eq!(g.name, "中国标准地图（2026）");
        assert_eq!(g.credit.as_deref(), Some("GS(2026)4921号 · 自然资源部标准地图服务系统"));
        assert_eq!(g.children.len(), 5, "the boundary layers; the island tiers live in their subgroup");
        let sub = s.map().groups.iter().find(|x| x.name.starts_with("注记·海岛")).expect("the island subgroup");
        assert_eq!(sub.children.len(), 6, "the six island tiers");
        assert_eq!(sub.parent, Some(g.id));
        // A second add shows the group it already made, rather than duplicating it.
        let r2 = s.run("layer.addBundle", &json!({ "id": "china-admin-2026" })).unwrap();
        assert_eq!(r2["added"], json!(0));
        // The subgroup is its own entry, linked to the group by parent: two entries in all.
        assert_eq!(s.map().groups.len(), 2);
        // project.china replaces the project and adds the bundle into the fresh one.
        s.run("project.china", &serde_json::Value::Null).unwrap();
        assert_eq!(s.project.name, "中国标准地图（2026）");
        assert_eq!(s.map().groups.len(), 2);
        assert_eq!(s.map().groups[0].children.len(), 5, "the boundary layers; the island tiers live in their subgroup");
        let sub = s.map().groups.iter().find(|x| x.name.starts_with("注记·海岛")).expect("the island subgroup");
        assert_eq!(sub.children.len(), 6);
        assert!(!sub.expanded, "the island subgroup arrives folded");
        // An unknown id is refused, naming itself.
        assert!(s.run("layer.addBundle", &json!({ "id": "world" })).is_err());

        // The island tiers carry real geometry: the tier-3 layer reads every one of its rows
        // (a wrong GeoPackage blob version once emptied all of them, silently), and shows its
        // tier through the definition query.
        let island = s.map().layer_by_name("海岛·沿岸主岛").expect("the tier-3 island layer");
        assert_eq!(island.dataset.features.len(), 5785, "every island row read");
        assert_eq!(island.definition_query.as_deref(), Some("tier = 3"), "the tier filter is on the layer");

        // A feature search on the bundle's layers, then the click on its row (the same command
        // with `go` = the hit's index in the list): the view must jump to the feature, and no
        // "has changed" error may come out.
        let r = s.run("map.search", &json!({ "query": "玉溪市", "limit": 10 })).unwrap();
        let hits = r["hits"].as_array().expect("hits");
        let i = hits.iter().enumerate().find_map(|(i, h)| (h["layerName"] == "市级行政区界").then_some(i)).expect("a city hit for 玉溪市");
        let before = (s.map().camera.center.x, s.map().camera.center.y);
        s.run("map.search", &json!({ "query": "玉溪市", "limit": 10, "go": i })).unwrap();
        let after = (s.map().camera.center.x, s.map().camera.center.y);
        assert!(
            (before.0 - after.0).abs() > 0.1 || (before.1 - after.1).abs() > 0.1,
            "the view must jump to the feature: {before:?} -> {after:?}"
        );
    }
}
