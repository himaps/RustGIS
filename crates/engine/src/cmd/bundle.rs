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
        }
        added.extend(fresh);
    }

    if added.is_empty() {
        return Err(format!("{}: none of its tables could be read", m.name));
    }
    // One framing for the three layers together, not one per layer (the last would win).
    s.zoom_to_layers(&added, rustgis_map::ExtentOf::Shown);
    s.notify(format!("{}: {} tables, {}", m.name, added.len(), m.credit_line()), false);
    Ok(json!({ "group": gid, "added": added.len() }))
}

pub fn commands() -> Vec<C> {
    // No `.view()`: the command adds the bundle's layers to the map in view (it mutates), which
    // the declaration check would refuse a view-only command for.
    vec![C::new("layer.addBundle", "Add Bundled Standard Map", "Home › Add", add_bundle)
        .roles(&[])
        .effects(crate::policy::Effects::NONE.with(crate::policy::Effect::Files))
        .params(r#"{"id": "a bundled standard map's id (a manifest.json in the china folder beside the executable), e.g. china-admin-2026"}"#)]
}
