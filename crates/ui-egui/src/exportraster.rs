//! Export Raster options: COG, output file prefix/suffix and same-name policy.
//!
//! The dialog sits in front of the system Save As picker. It never adds command parameters for
//! compression, file name affixes or conflict handling: `share.exportRaster` still receives only
//! `path`, `layer` (or `tiles`) and, when COG is ticked, `"cog": true`.

use std::path::{Path, PathBuf};

use egui::vec2;
use rustgis_engine::Session;
use rustgis_engine::map::TileKind;
use serde_json::{Value, json};

use crate::theme::{Tokens, semibold};
use crate::{RustGisApp, dialogs::MapOwner};

/// Where the affix goes in the file stem.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum AffixPosition {
    Suffix,
    Prefix,
}

impl AffixPosition {
    fn label(self) -> &'static str {
        match self {
            Self::Prefix => tl!("Prefix"),
            Self::Suffix => tl!("Suffix"),
        }
    }
}

/// What the UI does once the system Save As picker returns a path that already exists.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum ConflictPolicy {
    Overwrite,
    Rename,
    Skip,
    Ask,
}

/// Settings needed when the picker answers later.
#[derive(Clone)]
struct Options {
    cog: bool,
    conflict_policy: ConflictPolicy,
}

/// The export target captured when the dialog opens, so changing Layers does not retarget it.
#[derive(Clone)]
struct Target {
    owner: MapOwner,
    tile_target: Option<(usize, String, TileKind)>,
    layer_target: Option<(u32, u64)>,
}

impl Target {
    fn alive(&self, s: &Session) -> bool {
        if !self.owner.holds(s) {
            return false;
        }
        if let Some((i, id, kind)) = &self.tile_target {
            s.map().tiles.get(*i).is_some_and(|t| t.id == *id && t.kind == *kind)
        } else if let Some((id, instance)) = self.layer_target {
            s.map().layer(id).is_some_and(|l| l.instance_id() == instance)
        } else {
            false
        }
    }

    fn params(&self, path: &Path, cog: bool) -> Value {
        let path = path.to_string_lossy();
        let mut p = if let Some((i, _, _)) = &self.tile_target {
            json!({"path": path, "tiles": i})
        } else if let Some((id, _)) = self.layer_target {
            json!({"path": path, "layer": id})
        } else {
            json!({"path": path})
        };
        if cog {
            p["cog"] = json!(true);
        }
        p
    }
}

struct PendingConflict {
    path: String,
}

#[derive(Clone, Copy)]
enum ConflictAction {
    Overwrite,
    Skip,
    Cancel,
}

pub(crate) struct Form {
    target: Target,
    /// The layer or tile layer name, without an extension, used for the suggested file name.
    name: String,
    cog: bool,
    add_affix: bool,
    affix_pos: AffixPosition,
    affix_text: String,
    conflict_policy: ConflictPolicy,
    pending_conflict: Option<PendingConflict>,
}

/// Characters Windows does not allow in a file name, plus path separators and control characters.
fn clean_affix(raw: &str) -> String {
    let replaced: String = raw
        .trim()
        .chars()
        .map(|c| if c.is_control() || matches!(c, '<' | '>' | ':' | '"' | '/' | '\\' | '|' | '?' | '*') { '_' } else { c })
        .collect();
    replaced.trim_end_matches([' ', '.']).chars().take(40).collect()
}

fn affixed_stem(base: &str, add_affix: bool, pos: AffixPosition, text: &str) -> String {
    if !add_affix {
        return base.to_string();
    }
    let affix = clean_affix(text);
    if affix.is_empty() {
        return base.to_string();
    }
    match pos {
        AffixPosition::Prefix => format!("{affix}{base}"),
        AffixPosition::Suffix => format!("{base}{affix}"),
    }
}

/// `stem_1.ext`, `stem_2.ext`… the first one that does not exist.
fn next_available_path(path: &Path) -> PathBuf {
    if !path.exists() {
        return path.to_path_buf();
    }
    let parent = path.parent();
    let stem = path.file_stem().and_then(|s| s.to_str()).unwrap_or("export");
    let ext = path.extension().and_then(|e| e.to_str());
    for n in 1..100_000u32 {
        let file = match ext {
            Some(ext) => format!("{stem}_{n}.{ext}"),
            None => format!("{stem}_{n}"),
        };
        let candidate = parent.map_or_else(|| PathBuf::from(&file), |p| p.join(&file));
        if !candidate.exists() {
            return candidate;
        }
    }
    path.to_path_buf()
}

fn file_label(path: &Path) -> String {
    path.file_name().and_then(|n| n.to_str()).map(str::to_string).unwrap_or_else(|| path.to_string_lossy().to_string())
}

impl Form {
    /// Captures the tile layer named by `p["tiles"]` or the selected tile layer, otherwise the
    /// active raster layer, as the old `ui.exportRaster` branch did.
    pub(crate) fn new(s: &Session, p: &Value) -> Result<Self, String> {
        let tile = match p.get("tiles").filter(|t| !t.is_null()) {
            Some(v) => {
                let all = &s.map().tiles;
                let named = v.as_str().and_then(|n| all.iter().position(|t| t.name.eq_ignore_ascii_case(n.trim())));
                match v.as_u64().and_then(|i| usize::try_from(i).ok()).or(named).filter(|i| *i < all.len()) {
                    Some(i) => Some(i),
                    None => return Err(tl!("No such tile layer").to_string()),
                }
            }
            None => s.selected_tile(),
        };
        let tile_target = tile.and_then(|i| s.map().tiles.get(i).map(|t| (i, t.id.clone(), t.kind)));
        let layer_target = if tile_target.is_none() {
            s.active_layer.and_then(|id| s.map().layer(id)).filter(|l| l.is_raster()).map(|l| (l.id, l.instance_id()))
        } else {
            None
        };
        let name = if let Some((i, _, _)) = &tile_target {
            s.map().tiles.get(*i).map(|t| t.name.clone())
        } else {
            layer_target.and_then(|(id, _)| s.map().layer(id).map(|l| l.name.clone()))
        }
        .ok_or_else(|| tl!("Select a raster or tile layer in the Layers pane first").to_string())?;
        Ok(Self {
            target: Target { owner: MapOwner::of(s), tile_target, layer_target },
            name,
            cog: false,
            add_affix: false,
            affix_pos: AffixPosition::Suffix,
            affix_text: "_fast".into(),
            conflict_policy: ConflictPolicy::Overwrite,
            pending_conflict: None,
        })
    }

    fn options(&self) -> Options {
        Options { cog: self.cog, conflict_policy: self.conflict_policy }
    }

    fn suggested_name(&self) -> String {
        format!("{}.tif", affixed_stem(&self.name, self.add_affix, self.affix_pos, &self.affix_text))
    }
}

fn start_export(app: &mut RustGisApp, params: Value) -> Result<Value, String> {
    #[cfg(not(target_arch = "wasm32"))]
    {
        crate::exportjob::start(app, "share.exportRaster", params)
    }
    #[cfg(target_arch = "wasm32")]
    {
        app.run("share.exportRaster", params)
    }
}

fn run_export(app: &mut RustGisApp, target: &Target, options: &Options, path: &Path) -> Result<(), String> {
    start_export(app, target.params(path, options.cog)).map(|_| ())
}

fn notify_skipped(app: &mut RustGisApp, path: &Path) {
    let name = file_label(path);
    app.session.notify(crate::i18n::fmt("Skipped existing file: {name}", &[("name", &name)]), false);
}

fn handle_picked(app: &mut RustGisApp, opened: u64, picked: Option<String>, target: &Target, options: &Options) {
    if app.dialogs.opened != opened || app.dialogs.open != Some("exportRaster") {
        return;
    }
    let Some(path) = picked else { return };
    if !target.owner.holds(&app.session) {
        crate::stale_pick(app, tl!("the project or map"));
        return;
    }
    if !target.alive(&app.session) {
        crate::stale_pick(app, tl!("the layer or tile layer"));
        return;
    }
    let path = Path::new(&path);
    let exists = path.exists();
    if exists {
        match options.conflict_policy {
            ConflictPolicy::Ask => {
                if let Some(form) = app.dialogs.export_raster.as_mut() {
                    form.pending_conflict = Some(PendingConflict { path: path.to_string_lossy().to_string() });
                }
                return;
            }
            ConflictPolicy::Skip => {
                notify_skipped(app, path);
                crate::dialogs::close(app, "exportRaster");
                return;
            }
            ConflictPolicy::Rename => {
                let renamed = next_available_path(path);
                match run_export(app, target, options, &renamed) {
                    Ok(()) => {
                        let name = file_label(&renamed);
                        app.session.notify(crate::i18n::fmt("Renamed to avoid overwriting: {name}", &[("name", &name)]), false);
                        crate::dialogs::close(app, "exportRaster");
                    }
                    Err(e) => app.dialogs.error = Some(e),
                }
                return;
            }
            ConflictPolicy::Overwrite => {}
        }
    }
    match run_export(app, target, options, path) {
        Ok(()) => crate::dialogs::close(app, "exportRaster"),
        Err(e) => app.dialogs.error = Some(e),
    }
}

/// A section's title, with its switch at the right edge, as the other dialogs head their groups.
fn section(ui: &mut egui::Ui, title: &str, right: impl FnOnce(&mut egui::Ui)) {
    ui.horizontal(|ui| {
        ui.strong(title);
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), right);
    });
}

/// Opens the system Save As picker for the suggested name; the answer lands in `handle_picked`.
fn open_picker(app: &mut RustGisApp, opened: u64, target: &Target, options: &Options, suggested: &str) -> Result<(), String> {
    let target = target.clone();
    let options = options.clone();
    app.ask_save(suggested, &["tif", "tiff"], tl!("GeoTIFF"), move |app, picked| {
        handle_picked(app, opened, picked, &target, &options);
        Ok(Value::Null)
    })
    .map(|_| ())
}

/// The dialog body, drawn by the shared dialog window. Returns true when it should close.
pub(crate) fn dialog(app: &mut RustGisApp, ui: &mut egui::Ui) -> bool {
    let t = Tokens::get(ui.ctx());
    let opened = app.dialogs.opened;
    let mut ask_again = false;
    let mut conflict_action: Option<ConflictAction> = None;
    let suggested: String;
    let pending_path: Option<String>;
    let target_options: Option<(Target, Options)>;

    {
        let Some(form) = app.dialogs.export_raster.as_mut() else { return true };
        if !form.target.alive(&app.session) {
            app.session.notify(tl!("The map or layer changed. Open Export Raster again."), true);
            return true;
        }

        // The source: the layer's name, then the format, as other dialogs head their forms.
        ui.strong(&form.name);
        ui.label(egui::RichText::new(format!("{} · .tif / .tiff", tl!("GeoTIFF"))).color(t.text_dim));

        ui.add_space(10.0);

        // 1. COG: the engine writes a tiled, Deflate-compressed GeoTIFF with overviews.
        section(ui, tl!("Cloud Optimized GeoTIFF (COG)"), |ui| {
            ui.checkbox(&mut form.cog, tl!("Enable"));
        });
        let fixed = format!(
            "{} Deflate · {} 512 × 512 · {} {}",
            tl!("Compression"),
            tl!("Tile size"),
            tl!("Overviews"),
            tl!("Auto"),
        );
        ui.label(egui::RichText::new(fixed).small().color(if form.cog { t.text_dim } else { t.text_disabled }));

        ui.add_space(10.0);

        // 2. Output file name: the controls stay visible, only disabled while affixes are off.
        section(ui, tl!("Output file name"), |ui| {
            ui.checkbox(&mut form.add_affix, tl!("Add prefix / suffix"));
        });
        ui.horizontal_wrapped(|ui| {
            let pos_label = ui.label(egui::RichText::new(tl!("Position")).color(t.text_dim));
            let pos = ui
                .add_enabled_ui(form.add_affix, |ui| {
                    egui::ComboBox::from_id_salt("export_raster_affix_pos")
                        .selected_text(form.affix_pos.label())
                        .width(110.0)
                        .show_ui(ui, |ui| {
                            ui.selectable_value(&mut form.affix_pos, AffixPosition::Suffix, tl!("Suffix"));
                            ui.selectable_value(&mut form.affix_pos, AffixPosition::Prefix, tl!("Prefix"));
                        })
                })
                .inner;
            pos.response.labelled_by(pos_label.id);
            let text_label = ui.label(egui::RichText::new(tl!("Text")).color(t.text_dim));
            ui.add_enabled(
                form.add_affix,
                egui::TextEdit::singleline(&mut form.affix_text)
                    .char_limit(40)
                    .hint_text("_fast")
                    .desired_width(140.0),
            )
            .labelled_by(text_label.id);
        });
        ui.horizontal(|ui| {
            ui.label(egui::RichText::new(tl!("File name preview")).small().color(t.text_dim));
            let preview = format!("{}.tif", affixed_stem(&form.name, form.add_affix, form.affix_pos, &form.affix_text));
            ui.label(egui::RichText::new(preview).monospace().color(t.accent_text));
        });

        ui.add_space(10.0);

        // 3. Same-name handling, as plain radio rows with a note each.
        ui.strong(tl!("Existing file handling"));
        for row in [
            [
                (ConflictPolicy::Overwrite, tl!("Overwrite existing file"), tl!("Replace the existing file")),
                (ConflictPolicy::Rename, tl!("Auto rename"), tl!("Append _1, _2 if it exists")),
            ],
            [
                (ConflictPolicy::Skip, tl!("Skip existing file"), tl!("Keep the original; write nothing")),
                (ConflictPolicy::Ask, tl!("Ask before saving"), tl!("Confirm overwrite or skip on conflict")),
            ],
        ] {
            ui.horizontal_wrapped(|ui| {
                for (policy, title, desc) in row {
                    ui.radio_value(&mut form.conflict_policy, policy, title);
                    ui.label(egui::RichText::new(desc).small().color(t.text_dim));
                }
            });
        }

        suggested = form.suggested_name();
        target_options = Some((form.target.clone(), form.options()));
        pending_path = form.pending_conflict.as_ref().map(|p| p.path.clone());

        if let Some(path) = pending_path.clone() {
            let file = file_label(Path::new(&path));
            let ctx = ui.ctx().clone();
            egui::Modal::new(egui::Id::unique("export_raster_conflict")).show(&ctx, |ui| {
                ui.set_width(360.0);
                ui.label(egui::RichText::new(tl!("File already exists")).font(semibold(15.0)));
                ui.add_space(4.0);
                ui.label(egui::RichText::new(crate::i18n::fmt("Overwrite {name}?", &[("name", &file)])).color(t.text_dim));
                ui.add_space(10.0);
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Min), |ui| {
                    if crate::widgets::dialog_button(ui, tl!("Overwrite"), Some(t.accent), vec2(84.0, 28.0)).clicked() {
                        conflict_action = Some(ConflictAction::Overwrite);
                    }
                    if crate::widgets::dialog_button(ui, tl!("Skip"), None, vec2(84.0, 28.0)).clicked() {
                        conflict_action = Some(ConflictAction::Skip);
                    }
                    if crate::widgets::dialog_button(ui, tl!("Cancel"), None, vec2(84.0, 28.0)).clicked()
                        || ui.input(|i| i.key_pressed(egui::Key::Escape))
                    {
                        conflict_action = Some(ConflictAction::Cancel);
                    }
                });
            });
        }
    }

    if let Some(action) = conflict_action {
        match action {
            ConflictAction::Cancel => {
                // Back to the system Save As picker, as in the prototype.
                if let Some(form) = app.dialogs.export_raster.as_mut() {
                    form.pending_conflict = None;
                }
                ask_again = true;
            }
            ConflictAction::Skip => {
                if let Some(path) = pending_path.as_deref() {
                    notify_skipped(app, Path::new(path));
                }
                if let Some(form) = app.dialogs.export_raster.as_mut() {
                    form.pending_conflict = None;
                }
                crate::dialogs::close(app, "exportRaster");
                return true;
            }
            ConflictAction::Overwrite => {
                if let (Some(path), Some((target, options))) = (pending_path.as_deref(), target_options.as_ref()) {
                    if !target.alive(&app.session) {
                        crate::stale_pick(app, tl!("the layer or tile layer"));
                        return true;
                    }
                    if let Some(form) = app.dialogs.export_raster.as_mut() {
                        form.pending_conflict = None;
                    }
                    match run_export(app, target, options, Path::new(path)) {
                        Ok(()) => {
                            crate::dialogs::close(app, "exportRaster");
                            return true;
                        }
                        Err(e) => app.dialogs.error = Some(e),
                    }
                }
            }
        }
    }

    if ask_again
        && let Some((target, options)) = target_options.as_ref()
        && let Err(e) = open_picker(app, opened, target, options, &suggested)
    {
        app.dialogs.error = Some(e);
    }

    // The shared footer. Export hands the work to the picker and stays open until it answers
    // (handle_picked closes the dialog); Cancel closes.
    match target_options.as_ref() {
        Some((target, options)) => {
            crate::dialogs::buttons_stay(app, ui, "Export…", |app| open_picker(app, opened, target, options, &suggested))
        }
        None => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn affix_rules_match_the_prototype() {
        assert_eq!(affixed_stem("白龙尾岛20150413", false, AffixPosition::Suffix, "_fast"), "白龙尾岛20150413");
        assert_eq!(affixed_stem("白龙尾岛20150413", true, AffixPosition::Suffix, "_fast"), "白龙尾岛20150413_fast");
        assert_eq!(affixed_stem("白龙尾岛20150413", true, AffixPosition::Prefix, "_fast"), "_fast白龙尾岛20150413");
        assert_eq!(affixed_stem("白龙尾岛20150413", true, AffixPosition::Suffix, "   "), "白龙尾岛20150413");
        assert_eq!(affixed_stem("A", true, AffixPosition::Suffix, "a/b:c*"), "Aa_b_c_");
        let long = "x".repeat(50);
        assert_eq!(affixed_stem("A", true, AffixPosition::Suffix, &long), format!("A{}", "x".repeat(40)));
    }

    #[test]
    fn auto_rename_picks_the_first_free_suffix() {
        let dir = tempfile::tempdir().unwrap();
        let base = dir.path().join("raster.tif");
        assert_eq!(next_available_path(&base), base);
        std::fs::write(&base, b"one").unwrap();
        let first = next_available_path(&base);
        assert_eq!(first.file_name().unwrap(), "raster_1.tif");
        std::fs::write(&first, b"two").unwrap();
        let second = next_available_path(&base);
        assert_eq!(second.file_name().unwrap(), "raster_2.tif");
        let tiff = dir.path().join("raster2.tiff");
        std::fs::write(&tiff, b"x").unwrap();
        assert_eq!(next_available_path(&tiff).file_name().unwrap(), "raster2_1.tiff");
    }

    fn raster_app(name: &str) -> (RustGisApp, u32) {
        use rustgis_engine::data::raster::{ColorHint, Crs, GeoTransform, Raster};
        let mut app = RustGisApp::with_sample();
        let gt = GeoTransform { origin_x: 0.0, origin_y: 1.0, pixel_width: 0.5, pixel_height: -0.5 };
        let raster = Raster::new(name, 2, 2, vec![vec![0.0; 4]], gt, Crs::LonLat, None, ColorHint::Gray, "Float32").unwrap();
        let id = app.session.map_mut().add_raster(name, rustgis_engine::map::RasterLayer::from_path(raster, "x.tif"));
        app.session.active_layer = Some(id);
        (app, id)
    }

    #[test]
    fn form_defaults_follow_the_prototype() {
        let (app, id) = raster_app("dem");
        let form = Form::new(&app.session, &json!({})).unwrap();
        assert_eq!(form.name, "dem");
        assert!(!form.cog);
        assert!(!form.add_affix);
        assert_eq!(form.affix_pos, AffixPosition::Suffix);
        assert_eq!(form.affix_text, "_fast");
        assert_eq!(form.conflict_policy, ConflictPolicy::Overwrite);
        assert_eq!(form.suggested_name(), "dem.tif");
        let plain = form.target.params(Path::new("D:/out/dem.tif"), false);
        assert_eq!(plain, json!({"path": "D:/out/dem.tif", "layer": id}));
        let cog = form.target.params(Path::new("D:/out/dem_fast.tif"), true);
        assert_eq!(cog, json!({"path": "D:/out/dem_fast.tif", "layer": id, "cog": true}));
        assert!(cog.get("cogCompression").is_none());
        assert!(cog.get("compression").is_none());
        assert!(cog.get("affix").is_none());
        assert!(cog.get("conflict").is_none());
    }

    #[test]
    fn no_raster_or_tile_is_refused_before_any_dialog() {
        let mut app = RustGisApp::with_sample();
        let vector = app.session.map().layers.iter().find(|l| !l.is_raster()).map(|l| l.id).unwrap();
        app.session.active_layer = Some(vector);
        assert_eq!(
            Form::new(&app.session, &json!({})).err().as_deref(),
            Some(tl!("Select a raster or tile layer in the Layers pane first"))
        );
        assert_eq!(Form::new(&app.session, &json!({"tiles": 99})).err().as_deref(), Some(tl!("No such tile layer")));
    }

    #[test]
    fn dialog_shows_three_sections_and_asks_for_the_affixed_name() {
        use egui_kittest::kittest::Queryable;
        let (mut app, _) = raster_app("dem");
        let asked = std::sync::Arc::new(std::sync::Mutex::new(Vec::new()));
        let log = asked.clone();
        app.services.path_picker = true;
        app.services.open_async = Some(Box::new(move |purpose| log.lock().unwrap().push(purpose.to_string())));
        app.services.path_inbox = Some(Default::default());
        app.run("ui.exportRaster", json!({})).unwrap();
        assert_eq!(app.dialogs.open, Some("exportRaster"));
        let mut fonts = false;
        let mut h = egui_kittest::Harness::builder().with_size(vec2(1200.0, 900.0)).build_ui_state(
            move |ui, app: &mut RustGisApp| {
                if !fonts {
                    crate::theme::install_fonts(ui.ctx(), &[], None);
                    fonts = true;
                    return;
                }
                let ctx = ui.ctx().clone();
                crate::dialogs::show(app, &ctx);
            },
            app,
        );
        h.run_steps(4);
        for label in [
            "Cloud Optimized GeoTIFF (COG)",
            "Output file name",
            "Existing file handling",
            "Overwrite existing file",
            "Auto rename",
            "Skip existing file",
            "Ask before saving",
        ] {
            assert!(h.query_by_label(label).is_some(), "missing {label}");
        }
        assert!(h.query_by_label("dem.tif").is_some(), "preview shows the unaffixed name");
        h.get_by_label("Add prefix / suffix").click();
        h.run_steps(3);
        assert!(h.query_by_label("dem_fast.tif").is_some(), "preview follows the suffix");
        h.get_by_label("Export…").click();
        h.run_steps(3);
        let last = asked.lock().unwrap().last().cloned().unwrap_or_default();
        let payload = last.strip_prefix("save:").and_then(|rest| rest.split_once(':')).map(|(_, p)| p).unwrap_or("");
        let prompt: Value =
            serde_json::from_slice(&base64::Engine::decode(&base64::engine::general_purpose::URL_SAFE_NO_PAD, payload).unwrap_or_default())
                .unwrap_or(Value::Null);
        assert_eq!(prompt["name"], json!("dem_fast.tif"), "picker suggests the affixed name: {last}");
        assert_eq!(prompt["exts"], json!(["tif", "tiff"]));
    }
}
