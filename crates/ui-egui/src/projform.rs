//! The projection form, in the two places it shows: inline in the coordinate systems window while
//! it chooses the map's own system (the main way in), and as a window for defining a system from
//! nothing.
//!
//! The model lives in `crates/map/src/proj_form.rs` (`rustgis_map::proj_form`), so this file only
//! draws and writes back.
//!
//! * [`inline`] is called from `crsexplorer.rs::right`, after `preset_fields`, for the system
//!   chosen (an EPSG code or a definition, never a preset): a value changed gives the definition
//!   back, which becomes the choice.
//!
//! * [`dialog`] is opened by the window's `Define…` button, for a system that isn't based on
//!   anything in the catalog: its Use gives the definition back the same way.
//!
//! Pressing Apply there runs `map.projection` with the definition this file wrote into the choice.

use egui::{RichText, Ui};
use rustgis_engine::map::proj_form::{Datum, Method, Param, ProjForm};

use crate::theme::Tokens;

/// The system a definition came from, so an edit of an EPSG code knows which zone grid it counted
/// in: 105°E is zone 35 in 3-degree zones (4544) and zone 18 in 6-degree ones (4507 / 4496).
fn zone_width_of(chosen: &str) -> Option<u8> {
    let n: u32 = chosen.trim().to_ascii_lowercase().strip_prefix("epsg:")?.parse().ok()?;
    Some(match n {
        4491..=4512 => 6,
        4513..=4554 => 3,
        _ => return None,
    })
}

/// The definition behind a choice, or `None` for one the form has no fields for.
fn form_of(chosen: &str) -> Option<ProjForm> {
    use rustgis_engine::map::projection::{lookup, parse_preset};
    // A preset's own parameters are `preset_fields`' business; this form would only duplicate them.
    if parse_preset(chosen).ok().flatten().is_some() {
        return None;
    }
    let def = if chosen.starts_with("+proj=") { chosen.to_string() } else { lookup(chosen).ok().map(|(def, _)| def)? };
    let mut form = ProjForm::from_definition(&def)?;
    if let Some(width) = zone_width_of(chosen) {
        form.zone_width = width;
    }
    // The catalog's name, not a name read off the definition: `CGCS2000 / 3-degree … CM 105E`.
    let fallback = form.name.clone();
    form.name = rustgis_engine::data::raster::crs_search::name_of(chosen).unwrap_or(&fallback).to_string();
    Some(form)
}

/// The parameter rows of `form`, in the order its method takes them.
///
/// `compact` is the inline place, where the dialog's right pane is about 330 points wide; the
/// window has room for full-width rows. Returns whether a value changed.
pub fn param_grid(ui: &mut Ui, form: &mut ProjForm, t: &Tokens, compact: bool) -> bool {
    let mut changed = false;
    let (label_w, field_w) = if compact { (104.0, 116.0) } else { (190.0, 132.0) };
    egui::Grid::new(("projform_params", compact)).num_columns(2).spacing([10.0, 6.0]).min_col_width(label_w).show(ui, |ui| {
        for p in ProjForm::params(form.method) {
            let (label, unit) = ProjForm::label(*p);
            ui.label(RichText::new(tl!(label)).size(12.0).color(t.text_dim));
            match p {
                Param::Zone => {
                    ui.horizontal(|ui| {
                        if ui.add(egui::DragValue::new(&mut form.zone).range(1..=60).speed(0.1).max_decimals(0)).changed() {
                            changed = true;
                        }
                        if ui.checkbox(&mut form.south, tl!("south")).changed() {
                            changed = true;
                        }
                    });
                }
                Param::X0 if form.method == Method::GaussKruger => {
                    ui.horizontal(|ui| {
                        if ui.checkbox(&mut form.zone_prefixed, tl!("zone in front")).changed() {
                            changed = true;
                        }
                        // 105°E is zone 35 in 3-degree zones and 18 in 6-degree ones, and EPSG lists
                        // both: which grid the number counts in has to be said, not guessed.
                        let before = form.zone_width;
                        egui::ComboBox::from_id_salt(("projform_zone_width", compact))
                            .width(58.0)
                            .selected_text(format!("{}°", form.zone_width))
                            .show_ui(ui, |ui| {
                                ui.selectable_value(&mut form.zone_width, 3, "3°");
                                ui.selectable_value(&mut form.zone_width, 6, "6°");
                            });
                        changed |= before != form.zone_width;
                        // With the zone in front the easting is `500000 + zone × 1e6`, worked out
                        // from the zone rather than typed.
                        let mut x0 =
                            if form.zone_prefixed { 500_000.0 + f64::from(form.zone_of(form.lon0)) * 1_000_000.0 } else { form.x0 };
                        let r = ui.add_enabled(
                            !form.zone_prefixed,
                            egui::DragValue::new(&mut x0).speed(1.0).range(-1.0e9..=1.0e9).max_decimals(4).suffix(" m"),
                        );
                        if r.changed() && !form.zone_prefixed {
                            form.x0 = x0;
                            changed = true;
                        }
                    });
                }
                _ => {
                    let speed = match p {
                        Param::Lon0 | Param::Lat0 | Param::Lat1 | Param::Lat2 => 0.01,
                        Param::K0 => 0.000_001,
                        _ => 1.0,
                    };
                    let range = match p {
                        Param::Lon0 => -180.0..=180.0,
                        Param::Lat0 | Param::Lat1 | Param::Lat2 => -90.0..=90.0,
                        Param::K0 => 0.000_001..=10.0,
                        _ => -1.0e9..=1.0e9,
                    };
                    let suffix = if unit == "m" { " m" } else { "" };
                    let r = ui.add_sized(
                        [field_w, 22.0],
                        egui::DragValue::new(form.field(*p)).speed(speed).range(range).max_decimals(6).suffix(suffix),
                    );
                    if r.changed() {
                        changed = true;
                    }
                    if !unit.is_empty() && unit != "m" {
                        ui.label(RichText::new(unit).size(11.0).color(t.text_dim));
                    }
                }
            }
            ui.end_row();
        }
    });
    // What the values leave wrong, right under them, as the map's own refusal would put it.
    for p in form.problems() {
        ui.label(RichText::new(tl!(p.as_str())).size(11.0).color(t.red));
    }
    changed
}

/// The definition, its EPSG match, and the string that will be saved.
pub fn definition_line(ui: &mut Ui, form: &ProjForm, t: &Tokens) {
    ui.horizontal_wrapped(|ui| {
        match form.epsg() {
            Some(code) => {
                ui.label(RichText::new(format!("= EPSG:{code}")).size(11.0).strong().color(t.accent_text));
            }
            None => {
                ui.label(RichText::new(tl!("no EPSG code: kept as a custom system")).size(11.0).color(t.text_dim));
            }
        }
        let (three, six) = form.zones();
        if form.method == Method::GaussKruger {
            ui.label(
                RichText::new(crate::i18n::fmt(
                    "3° zone {three}, 6° zone {six}",
                    &[("three", &three.to_string()), ("six", &six.to_string())],
                ))
                .size(11.0)
                .color(t.text_dim),
            );
        }
    });
    let def = form.definition();
    let mut shown = def.clone();
    ui.add(
        egui::TextEdit::multiline(&mut shown)
            .desired_rows(2)
            .desired_width(f32::INFINITY)
            .font(egui::TextStyle::Monospace)
            .interactive(false)
            .text_color(t.text_dim),
    )
    .on_hover_text(def);
}

/// The form, inline in the coordinate systems window while it chooses the map's own system
/// ([`crate::crsexplorer`]): shown for whatever is chosen that isn't a preset. The definition to
/// choose in place of `chosen` once a value changed; `None` while nothing did, and when it drew
/// nothing.
///
/// A change is written back at once, so the details under it, the Apply button's own check
/// (`from_code(chosen)`) and the map all follow without a second button.
pub fn inline(ui: &mut Ui, chosen: &str, t: &Tokens) -> Option<String> {
    let mut form = form_of(chosen)?;
    let mut written = None;
    // Its own ids: drawn under a system's card or alone, a value keeps the widget it is dragged by.
    ui.push_id("projform_inline", |ui| {
        ui.separator();
        ui.label(RichText::new(tl!("Parameters")).size(12.0).strong());
        // Written back at once: the details below, the Apply button and the map all read one string.
        if param_grid(ui, &mut form, t, true) {
            written = Some(form.definition());
        }
        ui.add_space(2.0);
        definition_line(ui, &form, t);
    });
    written
}

/// The window, for defining a system from nothing: `Define…` under the list sets `open`.
#[derive(Default)]
pub struct Dialog {
    pub open: bool,
    pub form: ProjForm,
}

/// What the window asks for: nothing yet, this definition (write it to the selection), or close.
pub enum Action {
    Stay,
    Apply(String),
    Cancel,
}

/// Draws the window while `d.open`; the caller makes `Action::Apply`'s text the system chosen.
pub fn dialog(ctx: &egui::Context, d: &mut Dialog, t: &Tokens) -> Action {
    if !d.open {
        return Action::Stay;
    }
    let mut action = Action::Stay;
    let mut stays = true;
    egui::Window::new(tl!("Projection"))
        .id(egui::Id::unique("projform_window"))
        .open(&mut stays)
        .collapsible(false)
        .resizable(false)
        .pivot(egui::Align2::CENTER_CENTER)
        .default_pos(ctx.content_rect().center())
        .show(ctx, |ui| {
            ui.set_width(420.0);
            if ui.input(|i| i.key_pressed(egui::Key::Escape)) {
                action = Action::Cancel;
            }
            ui.horizontal(|ui| {
                ui.vertical(|ui| {
                    ui.set_width(196.0);
                    ui.label(RichText::new(tl!("Projection")).size(11.0).color(t.text_dim));
                    egui::ComboBox::from_id_salt("projform_method").width(196.0).selected_text(method_label(d.form.method)).show_ui(
                        ui,
                        |ui| {
                            for m in [
                                Method::GaussKruger,
                                Method::Utm,
                                Method::LambertConformal,
                                Method::Albers,
                                Method::Mercator,
                                Method::EquidistantCylindrical,
                            ] {
                                ui.selectable_value(&mut d.form.method, m, method_label(m));
                            }
                        },
                    );
                });
                ui.vertical(|ui| {
                    ui.set_width(ui.available_width());
                    ui.label(RichText::new(tl!("Datum")).size(11.0).color(t.text_dim));
                    egui::ComboBox::from_id_salt("projform_datum")
                        .width(ui.available_width())
                        .selected_text(tl!(d.form.datum.label()))
                        .show_ui(ui, |ui| {
                            for datum in [
                                Datum::Cgcs2000,
                                Datum::Wgs84,
                                Datum::Krassowsky1940,
                                Datum::Bessel1841,
                                Datum::Clarke1866,
                                Datum::International1924,
                                Datum::Custom,
                            ] {
                                ui.selectable_value(&mut d.form.datum, datum, tl!(datum.label()));
                            }
                        });
                });
            });
            if d.form.datum == Datum::Custom {
                ui.horizontal(|ui| {
                    ui.add(egui::DragValue::new(&mut d.form.a).speed(1.0).prefix("a "));
                    ui.add(egui::DragValue::new(&mut d.form.b).speed(1.0).prefix("b "));
                });
            }
            ui.add_space(4.0);
            param_grid(ui, &mut d.form, t, false);
            ui.add_space(2.0);
            ui.separator();
            definition_line(ui, &d.form, t);
            ui.add_space(4.0);
            ui.horizontal(|ui| {
                let ready = d.form.problems().is_empty();
                if ui.add_enabled(ready, egui::Button::new(tl!("Use")).min_size(egui::vec2(84.0, 28.0))).clicked() {
                    action = Action::Apply(d.form.definition());
                }
                if ui.button(tl!("Cancel")).clicked() {
                    action = Action::Cancel;
                }
            });
        });
    if !stays {
        d.open = false;
        if matches!(action, Action::Stay) {
            action = Action::Cancel;
        }
    }
    if matches!(action, Action::Apply(_) | Action::Cancel) {
        d.open = false;
    }
    action
}

fn method_label(m: Method) -> String {
    match m {
        Method::GaussKruger => tl!("Gauss-Krüger (Transverse Mercator)"),
        Method::Utm => tl!("UTM (6° zones)"),
        Method::LambertConformal => tl!("Lambert Conformal Conic"),
        Method::Albers => tl!("Albers Equal Area"),
        Method::Mercator => tl!("Mercator"),
        Method::EquidistantCylindrical => tl!("Equidistant Cylindrical"),
    }
    .to_string()
}
//（注：内容由AI生成）
