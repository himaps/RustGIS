//! The bundled standard maps (`layer.addBundle`): one bundle becomes one layer group carrying
//! its approval number as a credit, so the credit shows at the map's bottom right exactly while
//! the group does. The reader is `layer.addData` itself (it takes a table name); this command is
//! only "make the group, add the tables into it, frame them once".

use serde_json::{Value, json};

use crate::{CmdResult, CommandSpec as C, Session, cmd::ps};

fn add_bundle(s: &mut Session, p: &Value) -> CmdResult {
    let id = ps(p, "id").ok_or("id is required")?;
    let m = crate::bundled::manifest(id).ok_or_else(|| format!("no bundled map named {id}"))?;
    let file = m.file();
    if !file.is_file() {
        return Err(format!("{}: not installed", file.display()));
    }

    // Already in the map: show the group again instead of adding a second copy (a second copy
    // would draw the boundaries twice and carry the credit twice).
    if let Some(g) = s.map().groups.iter().find(|g| g.name == m.name) {
        let gid = g.id;
        if let Some(g) = s.map_mut().groups.iter_mut().find(|g| g.id == gid) {
            g.visible = true;
        }
        s.notify(format!("{} is already in this map", m.name), false);
        return Ok(json!({ "group": gid, "added": 0 }));
    }

    // The group first, with its credit: the credit lives on the group, so it exists from before
    // the first layer lands in the map.
    let mut group = rustgis_map::LayerGroup::new(m.name.clone());
    group.credit = Some(m.credit_line());
    let gid = s.map_mut().add_group(group);

    let mut added = Vec::new();
    for l in &m.layers {
        let before: std::collections::HashSet<u32> = s.map().layers.iter().map(|x| x.id).collect();
        // The table name goes to the reader, the layer name to the panel: two names, both from
        // the manifest.
        super::layer::add_data(
            s,
            &json!({
                "path": file.display().to_string(),
                "layer": l.table,
                "name": l.name,
            }),
        )?;
        let fresh: Vec<u32> = s.map().layers.iter().map(|x| x.id).filter(|id| !before.contains(id)).collect();
        for lid in &fresh {
            s.map_mut().set_group(*lid, Some(gid));
            // The style lands with the layer, before the next table is read over it: the panel
            // shows the bundle as the manifest describes it, not as the file drew it.
            apply_style(s, *lid, l.style.as_ref())?;
        }
        added.extend(fresh);
    }

    if added.is_empty() {
        return Err(format!("{}: none of its tables could be read", m.name));
    }
    // One framing for the layers together, not one per layer (the last would win); the manifest's
    // extent frames the whole map it means (the South China Sea included) when it gives one.
    match m.extent {
        Some([min_x, min_y, max_x, max_y]) if min_x < max_x && min_y < max_y => {
            s.zoom_to(&rustgis_geom::Extent::new(min_x, min_y, max_x, max_y));
        }
        _ => {
            s.zoom_to_layers(&added, rustgis_map::ExtentOf::Shown);
        }
    }
    if let Some(b) = &m.basemap {
        s.run("map.basemap", b)?;
    }
    s.notify(format!("{}: {} tables, {}", m.name, added.len(), m.credit_line()), false);
    Ok(json!({ "group": gid, "added": added.len() }))
}

/// The style a manifest gives one layer of a bundle: `fill`, `outline`, `width` and `labels`
/// (`field`, `size`, `color`, `bold`, `halo`, `haloWidth`, `font`), each left alone when absent.
///
/// `fill` `"none"` goes through `layer.fillLayers` with a clear colour rather than
/// `layer.noFill`, which is a switch: given twice, it puts the fill back.
fn apply_style(s: &mut Session, id: u32, st: Option<&Value>) -> Result<(), String> {
    let Some(st) = st else { return Ok(()) };
    s.run("layer.symbology", &json!({ "layer": id, "type": "single" }))?;
    if let Some(fill) = st.get("fill").and_then(Value::as_str) {
        let color = if fill.eq_ignore_ascii_case("none") { "#FFFFFF00" } else { fill };
        s.run("layer.fillLayers", &json!({ "layer": id, "fills": [{ "color": color }] }))?;
    }
    let outline = st.get("outline").and_then(Value::as_str);
    let width = st.get("width").and_then(Value::as_f64);
    if outline.is_some() || width.is_some() {
        let mut q = json!({ "layer": id });
        if let Some(c) = outline {
            q["color"] = json!(c);
        }
        if let Some(w) = width {
            q["width"] = json!(w);
        }
        s.run("layer.outline", &q)?;
    }
    if let Some(lb) = st.get("labels") {
        s.run("labels.enable", &json!({ "layer": id, "on": true }))?;
        if let Some(field) = lb.get("field").and_then(Value::as_str) {
            s.run("labels.field", &json!({ "layer": id, "field": field }))?;
        }
        let mut q = json!({ "layer": id });
        for k in ["size", "color", "bold", "italic", "halo", "haloColor", "haloWidth", "font"] {
            if let Some(v) = lb.get(k) {
                q[k] = v.clone();
            }
        }
        s.run("labels.style", &q)?;
    }
    Ok(())
}

pub fn commands() -> Vec<C> {
    // No `.view()`: the command adds the bundle's layers to the map in view (it mutates), which
    // the declaration check would refuse a view-only command for.
    vec![C::new("layer.addBundle", "Add Bundled Standard Map", "Home › Add", add_bundle)
        .roles(&[])
        .effects(crate::policy::Effects::NONE.with(crate::policy::Effect::Files))
        .params(r#"{"id": "a bundled standard map's id (a manifest.json in the china folder beside the executable), e.g. china-admin-2026"}"#)]
}
