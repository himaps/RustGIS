//! The offline activation gate, run before the main window is created (the spec's §9 and §10).
//!
//! An open trial or an activation lets the app start; everything else — an un-started trial, a
//! finished one, a rolled-back clock, a machine identifier this system can't read — only opens
//! through 先试用 or an activation code. There is deliberately no read-only or export way in
//! (spec §6, §10): closing the gate window quits the app.
//!
//! The window follows the design prototype (`design/注册与激活设计/RustGIS 离线激活 —— 界面设计
//! 原型.html`): a 600 px card centred on the dark base, never stretched by a maximized window;
//! a shield brand mark, the 激活 RustGIS title with a trial status pill, the machine code as
//! four word chips, the green-tinted activation entry with live validation, the 224×40 激活
//! button, a trial footer and a link bar (import a license file / how to get a code / exit).
//! An ended trial takes the full-window page: the red clock ring, the two 0-yuan plans and the
//! contact line. Brand gold #E3A93C on #0B1B1D, #4FBF8B success, #E2585E error.

use std::sync::Arc;

use rustgis_engine::activation;
use rustgis_ui_egui::{i18n, tl};

/// Brand gold (the prototype's `--gold`).
const GOLD: egui::Color32 = egui::Color32::from_rgb(0xE3, 0xA9, 0x3C);
/// The gold 激活 button's gradient, top and bottom, flattened to one fill.
const BUTTON: egui::Color32 = egui::Color32::from_rgb(0xE7, 0xB2, 0x40);
/// Text on gold.
const ON_GOLD: egui::Color32 = egui::Color32::from_rgb(0x13, 0x20, 0x22);
/// The gate's base (`--ink`).
const BASE: egui::Color32 = egui::Color32::from_rgb(0x0B, 0x1B, 0x1D);
/// The card's fill, the prototype's top-to-bottom gradient flattened.
const CARD: egui::Color32 = egui::Color32::from_rgb(0x16, 0x2E, 0x2B);
/// The card's border (`--line-strong`).
fn line_strong() -> egui::Color32 {
    egui::Color32::from_white_alpha(41)
}
/// Section separators (`--line` at its faintest).
fn line_soft() -> egui::Color32 {
    egui::Color32::from_white_alpha(18)
}
/// Interface text (`--text`).
const TEXT: egui::Color32 = egui::Color32::from_rgb(0xE9, 0xEF, 0xEA);
/// Section labels (`#C9D6D2`).
const LABEL: egui::Color32 = egui::Color32::from_rgb(0xC9, 0xD6, 0xD2);
/// Secondary text (`--muted`).
const MUTED: egui::Color32 = egui::Color32::from_rgb(0x8F, 0xA5, 0xA1);
/// Helper text (`--faint`).
const FAINT: egui::Color32 = egui::Color32::from_rgb(0x5E, 0x73, 0x70);
/// Success (`--green`).
const GOOD: egui::Color32 = egui::Color32::from_rgb(0x4F, 0xBF, 0x8B);
/// Error (`--red`).
const BAD: egui::Color32 = egui::Color32::from_rgb(0xE2, 0x58, 0x5E);
/// The gold trial date inside the footer meta (`#C39A55`).
const META_DATE: egui::Color32 = egui::Color32::from_rgb(0xC3, 0x9A, 0x55);
/// A chip's near-black fill (the prototype's `rgba(11,27,29,.72)`).
fn chip_fill() -> egui::Color32 {
    egui::Color32::from_rgba_unmultiplied(0x0B, 0x1B, 0x1D, 184)
}
/// A chip's gold border.
fn chip_line() -> egui::Color32 {
    egui::Color32::from_rgba_unmultiplied(0xE3, 0xA9, 0x3C, 66)
}
/// The activation field's dark fill (`rgba(9,22,24,.72)`).
fn field_fill() -> egui::Color32 {
    egui::Color32::from_rgba_unmultiplied(0x09, 0x16, 0x18, 184)
}
/// A disabled button's fill and text (`#2C403D`, `#6E837F`).
const DISABLED: egui::Color32 = egui::Color32::from_rgb(0x2C, 0x40, 0x3D);
const DISABLED_TEXT: egui::Color32 = egui::Color32::from_rgb(0x6E, 0x83, 0x7F);
/// The ghost buttons' fill and border (white at `.045` / `.15`).
fn ghost_fill() -> egui::Color32 {
    egui::Color32::from_white_alpha(11)
}
fn ghost_line() -> egui::Color32 {
    egui::Color32::from_white_alpha(38)
}
/// Ghost buttons' text (`#C6D3CF`).
const GHOST_TEXT: egui::Color32 = egui::Color32::from_rgb(0xC6, 0xD3, 0xCF);

/// The card's fixed width: a maximized window centres it, never stretches it.
const CARD_W: f32 = 600.0;
/// The trial's allowance, said in three places.
const TRIAL: &str = "14";

/// The graphics configuration every window of the process opens with, the gate's window and the
/// main one alike, so the backends are decided once (`backends`, in main) and no window can fall
/// back to wgpu's own default. That default keeps Vulkan, and Intel's Vulkan driver for UHD 630
/// graphics crashes inside `igvk64.dll` while the instance looks for an adapter, before anything
/// can be drawn (#470): on Windows 10 it closed the app at the gate, the first wgpu instance in
/// the process, while the main window — already on Direct3D 12 — was never reached.
pub fn wgpu_configuration(gpu: eframe::wgpu::Backends) -> eframe::WgpuConfiguration {
    let mut options = eframe::WgpuConfiguration::default();
    if let eframe::egui_wgpu::WgpuSetup::CreateNew(setup) = &mut options.wgpu_setup {
        setup.instance_descriptor.backends = gpu;
    }
    options
}

/// The graphics a window landed on, as one line: its backend, adapter, kind and driver.
pub fn graphics(rs: &eframe::egui_wgpu::RenderState) -> String {
    let info = rs.adapter.get_info();
    format!("{:?} adapter {} ({:?}), driver {} {}", info.backend, info.name, info.device_type, info.driver, info.driver_info)
}

/// Show the gate when the license does not allow the app to open, waiting for 先试用 or a
/// successful activation. Returns once the app may open; a closed gate window (no 先试用, no
/// activation) has already quit the process.
///
/// `gpu` is the graphics backends the process opens with, the main window's too: this window is
/// the process's first wgpu instance ([`wgpu_configuration`]).
pub fn enforce(gpu: eframe::wgpu::Backends) {
    if activation::status().allowed() {
        return;
    }
    set_language();
    let gate = GateApp::new();
    log::info!("gate: wgpu backends {gpu:?}");
    let _ = eframe::run_native(
        "PandaGIS",
        eframe::NativeOptions {
            viewport: egui::ViewportBuilder::default().with_inner_size([820.0, 640.0]).with_min_inner_size([656.0, 480.0]),
            wgpu_options: wgpu_configuration(gpu),
            ..Default::default()
        },
        Box::new(move |cc| {
            if let Some(rs) = cc.wgpu_render_state.as_ref() {
                log::info!("gate: {}", graphics(rs));
            }
            cc.egui_ctx.set_theme(egui::ThemePreference::Dark);
            install_gate_fonts(&cc.egui_ctx);
            Ok(Box::new(gate.clone()))
        }),
    );
}

/// The gate speaks the language the app was last run in, or the fork's default (Simplified
/// Chinese): the saved `language` preference in `prefs.json`, resolved the way the app's
/// Settings › Language resolves it.
fn set_language() {
    let saved = rustgis_engine::prefs::read()
        .ok()
        .and_then(|map| map.get("language").and_then(serde_json::Value::as_str).map(|code| code.trim().to_string()))
        .filter(|code| !code.is_empty());
    let lang = match saved.as_deref() {
        Some(code) => i18n::Lang::from_pref(code),
        // No saved preference (a first run): the fork ships Simplified Chinese.
        None => i18n::Lang::from_pref("zh"),
    };
    i18n::set_current(lang);
}

/// The gate window's own font stack: the same interface face the app installs, plus this
/// system's Simplified Chinese collection — the machine code's four words are Chinese, and
/// egui's bundled fonts draw them as boxes.
fn install_gate_fonts(ctx: &egui::Context) {
    use rustgis_engine::render::fonts::{CjkRegion, ScriptFont};
    let region = CjkRegion::SimplifiedChinese;
    let mut extra = Vec::new();
    if let Some((bytes, index)) = rustgis_engine::render::fonts::cjk_font(region) {
        let mut face = egui::FontData::from_owned(bytes.clone());
        face.index = *index;
        extra.push(("gate-cjk".to_owned(), Arc::new(face), Some(ScriptFont::Cjk(region))));
    }
    let current = extra.first().and_then(|(_, _, region)| *region);
    rustgis_ui_egui::theme::install_fonts(ctx, &extra, current);
}

/// What the live validation of the typed code says right now (the prototype's `refresh()`).
#[derive(Clone)]
enum Live {
    /// The box is empty: the neutral hint.
    Empty,
    /// The words are this machine's activation code.
    Ok,
    /// Why the typed words are not (shown in red beside the box).
    Fail(String),
}

/// Which page the gate shows: the activation card, or the ended trial's full-window page
/// (its 我有激活码 goes back to the card).
#[derive(Clone, Copy, PartialEq)]
enum Page {
    Gate,
    Expired,
}

#[derive(Clone)]
struct GateApp {
    status: activation::Status,
    machine_code: Result<String, activation::ActivationError>,
    input: String,
    live: Live,
    /// The input the live state was computed from, so typing re-checks.
    checked: String,
    /// Until when the copy button says 已复制 (a repaint puts 复制 back).
    copied_until: Option<web_time::Instant>,
    /// The 如何获取激活码 line on the card (and the expired page's contact, always shown).
    contact: bool,
    page: Page,
    /// A 先试用 or activation just succeeded: the gate is closing and the app will open.
    done: bool,
    /// The card's height as drawn last frame: the vertical centring uses it (a first-frame
    /// estimate, corrected by the repaint every resize causes).
    card_h: f32,
}

impl GateApp {
    fn new() -> Self {
        let expired = matches!(self_status(), activation::Status::Expired { .. });
        Self {
            status: self_status(),
            machine_code: activation::machine_code(),
            input: String::new(),
            live: Live::Empty,
            checked: String::new(),
            copied_until: None,
            contact: false,
            page: if expired { Page::Expired } else { Page::Gate },
            done: false,
            card_h: 330.0,
        }
    }

    /// The 激活 button: check the typed code against this machine and, on success, let the app
    /// open. A failure lands in the live line beside the box, where the eye already is.
    fn activate(&mut self, ctx: &egui::Context) {
        match activation::verify(&self.input) {
            Ok(_) => {
                self.done = true;
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            }
            Err(e) => self.live = Live::Fail(error_text(&e)),
        }
    }

    /// The 先试用 button: start the 14-day trial and let the app open.
    fn trial(&mut self, ctx: &egui::Context) {
        match activation::begin_trial() {
            Ok(()) => {
                self.done = true;
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            }
            Err(e) => self.live = Live::Fail(error_text(&e)),
        }
    }

    /// The import (从文件导入许可证…): pick a license file and install it. Success opens the
    /// app; anything else is said on the live line.
    fn import(&mut self, ctx: &egui::Context) {
        let Some(path) = rfd::FileDialog::new().add_filter("License", &["md", "txt", "license"]).pick_file() else {
            return;
        };
        match activation::import_license(&path) {
            Ok(_) => {
                self.done = true;
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            }
            Err(e) => self.live = Live::Fail(error_text(&e)),
        }
    }

    /// Re-validates the typed words when they changed (the prototype's input handler): an
    /// empty box shows the neutral hint, a good code says so, anything else says why in red.
    fn refresh_live(&mut self) {
        if self.checked == self.input {
            return;
        }
        self.checked.clone_from(&self.input);
        self.live = if self.input.trim().is_empty() {
            Live::Empty
        } else {
            match activation::check(&self.input) {
                Ok(()) => Live::Ok,
                Err(e) => Live::Fail(error_text(&e)),
            }
        };
    }
}

/// Reads the gate's own status once (a test may have set the license file first).
fn self_status() -> activation::Status {
    activation::status()
}

impl eframe::App for GateApp {
    fn logic(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        // Closing the gate quits the app: with no 先试用 or activation there is nothing to
        // open (spec §6). A 先试用 or activation already asked for the close.
        if ctx.input(|i| i.viewport().close_requested()) && !self.done {
            std::process::exit(0);
        }
    }

    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        self.draw(ui);
    }
}

impl GateApp {
    /// The gate's whole frame, shared by the real window and the screenshot harness.
    fn draw(&mut self, ui: &mut egui::Ui) {
        self.refresh_live();
        egui::CentralPanel::default().frame(egui::Frame::central_panel(ui.style()).fill(BASE)).show(ui, |ui| {
            background(ui);
            if self.page == Page::Expired {
                self.expired_page(ui);
            } else {
                self.gate_card(ui);
            }
        });
    }
}

/// The background: a soft gold glow above the centre, a faint square grid and three gold
/// contour lines across the lower third (the prototype's `.bgfx`).
fn background(ui: &mut egui::Ui) {
    let rect = ui.max_rect();
    let painter = ui.painter();
    let (w, h) = (rect.width(), rect.height());
    // The glow: layered circles fading out, where the prototype's radial gradient sits.
    let centre = egui::pos2(w * 0.5, -h * 0.22);
    for step in 0..24 {
        let step = step as f32;
        let radius = 40.0 + step * 10.0;
        let alpha = (11.0 * (1.0 - step / 24.0)) as u8;
        painter.circle_filled(centre, radius, egui::Color32::from_rgba_unmultiplied(0xE3, 0xA9, 0x3C, alpha));
    }
    // The grid.
    let grid = egui::Color32::from_white_alpha(5);
    let mut x = 64.0;
    while x < w {
        painter.line_segment([egui::pos2(rect.left() + x, rect.top()), egui::pos2(rect.left() + x, rect.bottom())], (1.0, grid));
        x += 64.0;
    }
    let mut y = 64.0;
    while y < h {
        painter.line_segment([egui::pos2(rect.left(), rect.top() + y), egui::pos2(rect.right(), rect.top() + y)], (1.0, grid));
        y += 64.0;
    }
    // The three contour lines, lower third.
    for (base, alpha) in [(0.68, 56), (0.76, 40), (0.84, 26)] {
        let y0 = h * base;
        let shape = egui::epaint::CubicBezierShape {
            points: [
                egui::pos2(rect.left() - 40.0, y0 + 30.0),
                egui::pos2(w * 0.25, y0 - 40.0),
                egui::pos2(w * 0.45, y0 + 50.0),
                egui::pos2(rect.right() + 40.0, y0 - 20.0),
            ],
            closed: false,
            fill: egui::Color32::TRANSPARENT,
            stroke: egui::Stroke::new(1.0, egui::Color32::from_rgba_unmultiplied(0xE3, 0xA9, 0x3C, alpha)).into(),
        };
        painter.add(shape);
    }
}

impl GateApp {
    /// The activation card (the prototype's `.gcard`): a fixed 600 px column, centred in the
    /// window — a maximized window adds space around it, never stretches it.
    fn gate_card(&mut self, ui: &mut egui::Ui) {
        ui.add_space(((ui.available_height() - self.card_h) / 2.0).max(24.0));
        ui.vertical_centered(|ui| {
            let card =
                egui::Frame::new().fill(CARD).corner_radius(18.0).stroke(egui::Stroke::new(1.0, line_strong())).inner_margin(0.0).show(
                    ui,
                    |ui| {
                        ui.set_min_width(CARD_W);
                        ui.set_max_width(CARD_W);
                        ui.add_space(20.0);
                        self.card_head(ui);
                        ui.add_space(20.0);
                        divider(ui, line_soft());
                        self.card_body(ui);
                        self.card_actions(ui);
                        divider(ui, line_soft());
                        self.card_footer(ui);
                    },
                );
            self.card_h = card.response.rect.height();
        });
    }

    /// The header: the shield brand mark, the title over its tagline, the trial pill.
    fn card_head(&mut self, ui: &mut egui::Ui) {
        // Measure the title before the row opens: `set_width` would inflate `min_rect` and
        // the gap after the title would compute to zero.
        let title = tl!("Activate RustGIS").to_string();
        let title_w = ui.painter().layout_no_wrap(title.clone(), egui::FontId::proportional(17.0), TEXT).size().x;
        let pill = self.pill_text();
        let pill_w = 11.0 + 5.0 + 7.0 + ui.painter().layout_no_wrap(pill.clone(), egui::FontId::proportional(11.5), TEXT).size().x + 11.0;
        let gap = (CARD_W - 24.0 - 38.0 - 13.0 - title_w - pill_w - 24.0).max(0.0);
        ui.horizontal(|ui| {
            ui.set_width(CARD_W);
            ui.add_space(24.0);
            brand_mark(ui);
            ui.add_space(13.0);
            ui.label(egui::RichText::new(title).size(17.0).strong().color(TEXT));
            ui.add_space(gap);
            self.trial_pill(ui);
            ui.add_space(24.0);
        });
    }

    /// The pill's text for the current trial phase (the head measures it before drawing).
    fn pill_text(&self) -> String {
        match &self.status {
            activation::Status::Trial { left_days, not_started: false, .. } => {
                i18n::fmt("In trial: {n} days left", &[("n", &left_days.to_string())])
            }
            _ => i18n::fmt("A {n}-day free trial is available", &[("n", TRIAL)]),
        }
    }

    /// The trial status pill beside the title: grey 可免费试用, gold 试用中 while it runs.
    fn trial_pill(&mut self, ui: &mut egui::Ui) {
        let (color, line, fill, text) = match &self.status {
            activation::Status::Trial { left_days, not_started: false, .. } => {
                let label = i18n::fmt("In trial: {n} days left", &[("n", &left_days.to_string())]);
                (GOLD, gold_line(), gold_dim(), label)
            }
            _ => {
                let label = i18n::fmt("A {n}-day free trial is available", &[("n", TRIAL)]);
                (egui::Color32::from_rgb(0x9D, 0xB0, 0xAC), line_soft(), egui::Color32::from_white_alpha(10), label)
            }
        };
        let galley = ui.painter().layout_no_wrap(text, egui::FontId::proportional(11.5), color);
        let width = 11.0 + 5.0 + 7.0 + galley.size().x + 11.0;
        let (rect, _) = ui.allocate_exact_size(egui::vec2(width, 26.0), egui::Sense::hover());
        let painter = ui.painter();
        painter.rect_filled(rect, 13.0, fill);
        painter.rect_stroke(rect, 13.0, egui::Stroke::new(1.0, line), egui::StrokeKind::Inside);
        let middle = rect.center().y;
        painter.circle_filled(egui::pos2(rect.left() + 11.0 + 2.5, middle), 2.5, color);
        painter.galley(egui::pos2(rect.left() + 11.0 + 12.0, middle - galley.size().y / 2.0), galley, color);
    }

    /// The body's two columns: the machine code as word chips, the activation entry beside it.
    fn card_body(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 0.0;
            // Left: 本机机器码. (The frames sit in a horizontal row, so each column's content
            // is laid out top-down explicitly.)
            egui::Frame::new().inner_margin(egui::Margin { left: 24, right: 16, top: 14, bottom: 6 }).show(ui, |ui| {
                ui.with_layout(egui::Layout::top_down(egui::Align::Min), |ui| {
                    ui.set_width(CARD_W / 2.0 - 40.0);
                    self.machine_column(ui);
                });
            });
            ui.separator();
            // Right: 输入激活码.
            egui::Frame::new().inner_margin(egui::Margin { left: 16, right: 24, top: 14, bottom: 6 }).show(ui, |ui| {
                ui.with_layout(egui::Layout::top_down(egui::Align::Min), |ui| {
                    ui.set_width(CARD_W / 2.0 - 40.0);
                    self.code_column(ui);
                });
            });
        });
    }

    /// 本机机器码: the four words as gold chips, a copy button, the maintainer hint.
    fn machine_column(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            ui.label(egui::RichText::new(tl!("This machine's code")).size(12.5).color(LABEL));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let copied = self.copied_until.is_some_and(|until| web_time::Instant::now() < until);
                let label = if copied { tl!("Copied").to_string() } else { tl!("Copy").to_string() };
                if ghost_text(ui, label, 11.5).clicked() {
                    self.copy_clicked(ui.ctx());
                }
            });
        });
        ui.add_space(6.0);
        match &self.machine_code {
            Ok(code) => {
                let words: Vec<&str> = code.split('-').collect();
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 8.0;
                    // The column's content width, from the card's fixed geometry: the left
                    // column's 300 px minus its 24/16 margins.
                    let content = CARD_W / 2.0 - 40.0 - 24.0 - 16.0;
                    let chip_w = (content - (words.len().max(1) as f32 - 1.0) * 8.0) / words.len().max(1) as f32;
                    for word in words {
                        egui::Frame::new()
                            .fill(chip_fill())
                            .stroke(egui::Stroke::new(1.0, chip_line()))
                            .corner_radius(10.0)
                            .inner_margin(egui::Margin::symmetric(7, 0))
                            .show(ui, |ui| {
                                let size = egui::vec2(chip_w - 14.0, 40.0);
                                let (rect, _) = ui.allocate_exact_size(size, egui::Sense::hover());
                                ui.put(
                                    rect,
                                    egui::Label::new(egui::RichText::new(word).size(13.5).color(GOLD).strong())
                                        .wrap_mode(egui::TextWrapMode::Extend),
                                );
                            });
                    }
                });
            }
            Err(_) => {
                ui.label(egui::RichText::new(tl!("No machine identifier could be read here.")).size(13.5).color(MUTED));
            }
        }
        ui.add_space(6.0);
        ui.set_min_height(18.0);
        ui.label(egui::RichText::new(tl!("Send the machine code to the maintainer to receive an activation code")).size(11.5).color(FAINT));
    }

    /// The copy button: the machine code onto the clipboard, 已复制 until the repaint brings
    /// 复制 back.
    fn copy_clicked(&mut self, ctx: &egui::Context) {
        if let Ok(code) = &self.machine_code {
            ctx.copy_text(code.clone());
            self.copied_until = Some(web_time::Instant::now() + web_time::Duration::from_millis(1200));
            ctx.request_repaint_after(web_time::Duration::from_millis(1200));
        }
    }

    /// 输入激活码: the green-tinted box and the line under it that says what the words are.
    fn code_column(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            ui.label(egui::RichText::new(tl!("Enter the activation code")).size(12.5).color(LABEL));
        });
        ui.add_space(6.0);
        let error = matches!(self.live, Live::Fail(_));
        let focus = std::cell::Cell::new(false);
        let box_rect = egui::Frame::new()
            .fill(field_fill())
            .corner_radius(10.0)
            .inner_margin(egui::Margin::symmetric(14, 0))
            .show(ui, |ui| {
                ui.set_min_height(40.0);
                ui.set_max_height(40.0);
                ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                    let response = ui.add(
                        egui::TextEdit::singleline(&mut self.input)
                            .hint_text(tl!("Four words, joined by dashes"))
                            .text_color(GOOD)
                            .frame(egui::Frame::new().fill(egui::Color32::TRANSPARENT).stroke(egui::Stroke::NONE).inner_margin(0.0))
                            .desired_width(f32::INFINITY),
                    );
                    focus.set(response.has_focus());
                });
            })
            .response
            .rect;
        // The prototype's field edge: red while the words are wrong, brighter green in
        // focus, quiet green otherwise.
        let stroke = if error {
            egui::Stroke::new(1.0, egui::Color32::from_rgba_unmultiplied(0xE2, 0x58, 0x5E, 179))
        } else if focus.get() {
            egui::Stroke::new(1.6, egui::Color32::from_rgba_unmultiplied(0x4F, 0xBF, 0x8B, 191))
        } else {
            egui::Stroke::new(1.0, egui::Color32::from_rgba_unmultiplied(0x4F, 0xBF, 0x8B, 87))
        };
        ui.painter().rect_stroke(box_rect, 10.0, stroke, egui::StrokeKind::Inside);
        ui.set_min_height(18.0);
        ui.add_space(6.0);
        match &self.live {
            Live::Empty => {
                ui.label(egui::RichText::new(tl!("Four words, hyphen-separated")).size(11.5).color(FAINT));
            }
            Live::Ok => {
                ui.label(egui::RichText::new(tl!("The words check out — Activate writes the license file.")).size(11.5).color(FAINT));
            }
            Live::Fail(text) => {
                ui.label(egui::RichText::new(text.as_str()).size(11.5).color(BAD));
            }
        }
    }

    /// The two buttons in one centred row: 试用 14 天 beside 激活, both 150×40. 激活 is
    /// disabled while the box is empty or the machine is unreadable; while the trial runs, its
    /// left neighbour shows the countdown and cannot be clicked again.
    fn card_actions(&mut self, ui: &mut egui::Ui) {
        let unusable = self.machine_code.is_err();
        let enabled = !unusable && !self.input.trim().is_empty();
        let trying = matches!(
            &self.status,
            activation::Status::Trial { left_days, not_started: false, .. } if *left_days > 0
        );
        ui.horizontal(|ui| {
            ui.add_space((CARD_W - (150.0 * 2.0 + 12.0)) / 2.0);
            if trying {
                let label = match &self.status {
                    activation::Status::Trial { left_days, .. } => i18n::fmt("In trial: {n} days left", &[("n", &left_days.to_string())]),
                    _ => String::new(),
                };
                ghost_button(ui, &label, false);
            } else {
                if ghost_button(ui, &i18n::fmt("Try it for {n} days", &[("n", TRIAL)]), true).clicked() {
                    self.trial(ui.ctx());
                }
            }
            ui.add_space(12.0);
            ui.add_enabled_ui(enabled, |ui| {
                let (fill, text) = if enabled { (BUTTON, ON_GOLD) } else { (DISABLED, DISABLED_TEXT) };
                if ui
                    .add_sized([150.0, 40.0], egui::Button::new(egui::RichText::new(tl!("Activate")).size(14.0).color(text)).fill(fill))
                    .on_hover_cursor(egui::CursorIcon::PointingHand)
                    .clicked()
                {
                    self.activate(ui.ctx());
                }
            });
        });
        ui.add_space(12.0);
    }

    /// The footer: the running trial's 试用截至 line and the centred link bar.
    fn card_footer(&mut self, ui: &mut egui::Ui) {
        ui.add_space(10.0);
        // The trial's last day, aligned with the buttons above it.
        if let activation::Status::Trial { ends_date: Some(date), not_started: false, .. } = &self.status {
            ui.horizontal(|ui| {
                ui.add_space(144.0 + 22.0);
                ui.label(egui::RichText::new(tl!("Trial ends")).size(11.0).color(MUTED));
                ui.label(egui::RichText::new(date.as_str()).size(11.0).color(META_DATE));
                ui.label(
                    egui::RichText::new(tl!(", enter an activation code any time to turn it into a full license")).size(11.0).color(FAINT),
                );
            });
        }
        ui.add_space(8.0);
        // The link bar, centred: measured, then pushed to the middle of the card.
        let labels = [
            tl!("Import a license from a file…").to_string(),
            tl!("How to get an activation code").to_string(),
            tl!("Exit the application").to_string(),
        ];
        let font = egui::FontId::proportional(11.0);
        let total: f32 = labels.iter().map(|l| ui.painter().layout_no_wrap(l.clone(), font.clone(), FAINT).size().x).sum::<f32>()
            + 16.0 * (labels.len() as f32 - 1.0);
        ui.horizontal(|ui| {
            ui.add_space(((CARD_W - total) / 2.0).max(0.0));
            ui.spacing_mut().item_spacing.x = 16.0;
            if ghost_text(ui, tl!("Import a license from a file…").to_string(), 11.0).clicked() {
                self.import(ui.ctx());
            }
            if ghost_text(ui, tl!("How to get an activation code").to_string(), 11.0).clicked() {
                self.contact = !self.contact;
            }
            if ghost_text(ui, tl!("Exit the application").to_string(), 11.0).clicked() {
                if self.done {
                    ui.ctx().send_viewport_cmd(egui::ViewportCommand::Close);
                } else {
                    std::process::exit(0);
                }
            }
        });
        if self.contact {
            ui.horizontal(|ui| {
                ui.add_space(30.0);
                ui.label(egui::RichText::new(tl!("Contact the developer to get an activation code")).size(11.0).color(MUTED));
            });
        }
        ui.add_space(13.0);
    }

    /// The ended trial's full-window page: the red clock ring, the plans, the two ways onward
    /// (the prototype's `.trial`). The content keeps the prototype's fixed 434 px track, and
    /// the page centres that track.
    fn expired_page(&mut self, ui: &mut egui::Ui) {
        let clock_anomaly = matches!(&self.status, activation::Status::Expired { clock_anomaly: true });
        const TRACK: f32 = 434.0;
        ui.add_space(((ui.available_height() - self.card_h.max(520.0)) / 2.0).max(16.0));
        let gap_x = ((ui.available_width() - TRACK) / 2.0).max(0.0);
        ui.horizontal(|ui| {
            ui.add_space(gap_x);
        ui.vertical(|ui| {
            ui.set_width(TRACK);
            ui.vertical_centered(|ui| {
                ui.add_space(16.0);
                clock_ring(ui);
                ui.add_space(18.0);
                ui.label(egui::RichText::new(tl!("The trial has ended")).size(19.0).strong().color(TEXT));
                ui.add_space(8.0);
                let detail = if clock_anomaly {
                    tl!("The system clock was rolled back: the trial ended. Set the correct time, then activate.").to_string()
                } else {
                    tl!("The 14-day trial is over; without an activation the software cannot open. The license costs 0 yuan — contact the developer for an activation code; existing projects are unaffected.").to_string()
                };
                ui.label(egui::RichText::new(detail).size(12.5).color(MUTED));
            });
            ui.add_space(22.0);
            ui.horizontal(|ui| {
                price_card(
                    ui,
                    true,
                    tl!("Single machine, permanent").to_string(),
                    tl!("Per machine").to_string(),
                    tl!("One machine, one code; send the machine code to the developer to receive a permanent activation code").to_string(),
                );
                ui.add_space(14.0);
                price_card(
                    ui,
                    false,
                    tl!("Team license").to_string(),
                    tl!("Unlimited machines").to_string(),
                    tl!("One machine-code ledger, bulk activation and central machine changes, also at 0 yuan").to_string(),
                );
            });
            ui.add_space(20.0);
            ui.horizontal(|ui| {
                if ui
                    .add_sized(
                        [210.0, 44.0],
                        egui::Button::new(egui::RichText::new(tl!("I have an activation code")).size(14.0).color(ON_GOLD)).fill(BUTTON),
                    )
                    .on_hover_cursor(egui::CursorIcon::PointingHand)
                    .clicked()
                {
                    self.page = Page::Gate;
                }
                ui.add_space(14.0);
                if ghost_sized(ui, tl!("Contact the developer"), [210.0, 44.0], 14.0).clicked() {
                    self.contact = true;
                }
            });
            if self.contact {
                ui.add_space(14.0);
                ui.label(egui::RichText::new(tl!("Contact the developer to get an activation code")).size(12.0).color(MUTED));
            }
            ui.add_space(24.0);
            });
        });
    }
}

/// The 38×38 rounded gold brand mark with a drawn check shield.
fn brand_mark(ui: &mut egui::Ui) {
    let (rect, _) = ui.allocate_exact_size(egui::vec2(38.0, 38.0), egui::Sense::hover());
    let painter = ui.painter();
    painter.rect_filled(rect, 10.0, gold_dim());
    painter.rect_stroke(rect, 10.0, egui::Stroke::new(1.0, gold_line()), egui::StrokeKind::Inside);
    // The shield: a point-down pentagon, then the check.
    let c = rect.center();
    let shield = [
        egui::pos2(c.x, c.y - 10.0),
        egui::pos2(c.x + 8.0, c.y - 6.0),
        egui::pos2(c.x + 8.0, c.y + 2.0),
        egui::pos2(c.x, c.y + 10.0),
        egui::pos2(c.x - 8.0, c.y + 2.0),
        egui::pos2(c.x - 8.0, c.y - 6.0),
    ];
    painter.add(egui::Shape::line(shield.to_vec(), egui::Stroke::new(1.4, GOLD)));
    painter.add(egui::Shape::line(
        vec![egui::pos2(c.x - 3.5, c.y - 0.5), egui::pos2(c.x - 1.0, c.y + 2.5), egui::pos2(c.x + 4.0, c.y - 3.5)],
        egui::Stroke::new(1.6, GOLD),
    ));
}

/// The ended trial's red clock ring with drawn hands.
fn clock_ring(ui: &mut egui::Ui) {
    let (rect, _) = ui.allocate_exact_size(egui::vec2(72.0, 72.0), egui::Sense::hover());
    let painter = ui.painter();
    painter.circle_filled(rect.center(), 36.0, egui::Color32::from_rgba_unmultiplied(0xE2, 0x58, 0x5E, 26));
    painter.circle_stroke(rect.center(), 36.0, egui::Stroke::new(1.0, egui::Color32::from_rgba_unmultiplied(0xE2, 0x58, 0x5E, 89)));
    let c = rect.center();
    painter.line_segment([c, egui::pos2(c.x, c.y - 12.0)], egui::Stroke::new(1.8, BAD));
    painter.line_segment([c, egui::pos2(c.x + 9.0, c.y + 3.0)], egui::Stroke::new(1.8, BAD));
}

/// A price card: the plan's name, its ¥ 0 price and its detail; the gold-highlighted one
/// carries the 0 元授权 badge.
fn price_card(ui: &mut egui::Ui, hot: bool, name: String, per: String, detail: String) {
    let stroke = if hot { egui::Stroke::new(1.0, gold_line()) } else { egui::Stroke::new(1.0, line_strong()) };
    let fill = if hot {
        egui::Color32::from_rgba_unmultiplied(0xE3, 0xA9, 0x3C, 18)
    } else {
        egui::Color32::from_rgba_unmultiplied(0x09, 0x16, 0x18, 128)
    };
    egui::Frame::new().fill(fill).stroke(stroke).corner_radius(12.0).inner_margin(16.0).show(ui, |ui| {
        ui.with_layout(egui::Layout::top_down(egui::Align::Min), |ui| {
            ui.set_width(178.0);
            ui.horizontal(|ui| {
                ui.label(egui::RichText::new(name).size(12.0).color(LABEL));
                if hot {
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Min), |ui| {
                        egui::Frame::new().fill(GOLD).corner_radius(9.0).inner_margin(egui::Margin::symmetric(8, 2)).show(ui, |ui| {
                            ui.label(egui::RichText::new(tl!("0-yuan license")).size(10.0).color(ON_GOLD).strong());
                        });
                    });
                }
            });
            ui.horizontal(|ui| {
                ui.label(egui::RichText::new("¥ 0").size(22.0).color(TEXT).strong());
                ui.label(egui::RichText::new(format!(" / {per}")).size(11.0).color(FAINT));
            });
            ui.add_space(8.0);
            ui.label(egui::RichText::new(detail).size(11.0).color(FAINT));
        });
    });
}

/// A ghost button (the 先试用 / 联系开发者 style): light fill, faint border, 34–44 tall.
fn ghost_button(ui: &mut egui::Ui, label: &str, enabled: bool) -> egui::Response {
    // Drawn by hand: the widget Button's own frame overrides the fill with the theme's, so
    // the paint here is the paint the prototype gets.
    let (fill, text) =
        if enabled { (ghost_fill(), GHOST_TEXT) } else { (egui::Color32::from_rgba_unmultiplied(9, 22, 24, 5), DISABLED_TEXT) };
    let (rect, response) = ui.allocate_exact_size(egui::vec2(150.0, 40.0), egui::Sense::click());
    let painter = ui.painter();
    painter.rect_filled(rect, 10.0, fill);
    painter.rect_stroke(rect, 10.0, egui::Stroke::new(1.0, ghost_line()), egui::StrokeKind::Inside);
    painter.text(rect.center(), egui::Align2::CENTER_CENTER, label, egui::FontId::proportional(14.0), text);
    response.on_hover_cursor(egui::CursorIcon::PointingHand)
}

fn ghost_sized(ui: &mut egui::Ui, label: &str, size: [f32; 2], text_size: f32) -> egui::Response {
    let (rect, response) = ui.allocate_exact_size(egui::vec2(size[0], size[1]), egui::Sense::click());
    let painter = ui.painter();
    painter.rect_filled(rect, 10.0, ghost_fill());
    painter.rect_stroke(rect, 10.0, egui::Stroke::new(1.0, ghost_line()), egui::StrokeKind::Inside);
    painter.text(rect.center(), egui::Align2::CENTER_CENTER, label, egui::FontId::proportional(text_size), GHOST_TEXT);
    response.on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// A full-width 1 px line in the card (the prototype's section separators).
fn divider(ui: &mut egui::Ui, color: egui::Color32) {
    let width = ui.available_width();
    let (rect, _) = ui.allocate_exact_size(egui::vec2(width, 1.0), egui::Sense::hover());
    ui.painter().line_segment([rect.left_top(), rect.right_top()], (1.0, color));
}

/// A bare ghost text link (the link bar and the copy button): faint, underlined, no frame.
fn ghost_text(ui: &mut egui::Ui, label: String, size: f32) -> egui::Response {
    ui.add(egui::Button::new(egui::RichText::new(label).size(size).color(MUTED)).frame(false))
        .on_hover_cursor(egui::CursorIcon::PointingHand)
}

fn gold_dim() -> egui::Color32 {
    egui::Color32::from_rgba_unmultiplied(0xE3, 0xA9, 0x3C, 36)
}

fn gold_line() -> egui::Color32 {
    egui::Color32::from_rgba_unmultiplied(0xE3, 0xA9, 0x3C, 82)
}

/// An activation failure or an import failure, in the gate's language (the prototype's §7
/// wording, at the box where the eye is).
fn error_text(e: &activation::ActivationError) -> String {
    use activation::ActivationError as E;
    match e {
        E::InvalidInput => tl!("Enter an activation code").to_string(),
        E::BadWord(word) => i18n::fmt("Not a valid activation word: {word}", &[("word", word)]),
        E::WrongLength(_) => tl!("The code needs four words; check it and type again").to_string(),
        E::Mismatch => tl!("The activation code does not match this machine's code").to_string(),
        E::MachineIdUnavailable => tl!("No machine identifier could be read: retry on a physical machine or a complete system").to_string(),
        E::WriteFailed(_) => tl!("The license file could not be written: check the settings folder's permissions").to_string(),
        E::NotALicense(_) => tl!("That file is not a RustGIS license file").to_string(),
        E::Internal(detail) => detail.clone(),
    }
}

/// The gate's states, drawn headlessly for the design comparison against the prototype
/// (`design/注册与激活设计/RustGIS 离线激活 —— 界面设计原型.html`). Machine-dependent and
/// renderer-dependent by nature, so not a CI pin: run with
/// `UPDATE_SNAPSHOTS=force cargo test -p rustgis --lib -- ignored` and look at the PNGs in
/// the shots folder.
#[cfg(test)]
mod tests {
    use super::*;

    /// One state, rendered at the gate window's opening size.
    fn shot(name: &str, app: GateApp) {
        i18n::set_current(i18n::Lang::from_pref("zh"));
        let mut installed = false;
        let mut themed = false;
        let mut harness = egui_kittest::Harness::builder().with_size(egui::vec2(820.0, 640.0)).with_max_steps(8).build_ui_state(
            move |ui, app: &mut GateApp| {
                // The font stack and the dark theme once, before the first frame paints.
                if !installed {
                    install_gate_fonts(ui.ctx());
                    installed = true;
                }
                if !themed {
                    ui.ctx().set_theme(egui::ThemePreference::Dark);
                    themed = true;
                }
                app.draw(ui);
            },
            app,
        );
        harness.run();
        let shots = std::env::temp_dir().join("rustgis-gate-shots");
        let mut options = egui_kittest::SnapshotOptions::default();
        options.output_path = shots.clone();
        harness.snapshot_options(name, &options);
        println!("{}: {}", name, shots.join(format!("{name}.png")).display());
    }

    fn trial_available() -> GateApp {
        GateApp { status: activation::Status::Trial { left_days: 14, not_started: true, ends_date: None }, ..GateApp::new() }
    }

    fn trial_running() -> GateApp {
        GateApp {
            status: activation::Status::Trial { left_days: 13, not_started: false, ends_date: Some("2026-12-17".to_string()) },
            ..GateApp::new()
        }
    }

    #[test]
    #[ignore = "design comparison, machine-dependent: run with UPDATE_SNAPSHOTS=force"]
    fn gate_shot_trial_available() {
        shot("gate-trial-available", trial_available());
    }

    #[test]
    #[ignore = "design comparison, machine-dependent: run with UPDATE_SNAPSHOTS=force"]
    fn gate_shot_trial_running() {
        shot("gate-trial-running", trial_running());
    }

    #[test]
    #[ignore = "design comparison, machine-dependent: run with UPDATE_SNAPSHOTS=force"]
    fn gate_shot_typed_wrong_code() {
        let mut typing = trial_running();
        typing.input = "山川-河流-湖泊-海洋".to_string();
        shot("gate-typed-wrong-code", typing);
    }

    #[test]
    #[ignore = "design comparison, machine-dependent: run with UPDATE_SNAPSHOTS=force"]
    fn gate_shot_expired() {
        shot(
            "gate-expired",
            GateApp { status: activation::Status::Expired { clock_anomaly: false }, page: Page::Expired, ..GateApp::new() },
        );
    }

    /// The gate is the first wgpu instance in the process: it opens with the backends the main
    /// window is given, not wgpu's default, which keeps Vulkan on Windows (#470: Intel's Vulkan
    /// driver crashed there before the gate could be shown). Fails on the default setup too, which
    /// this crate cannot set a backend on.
    #[test]
    #[expect(
        clippy::unreachable,
        reason = "the test-only else arms document the setup shapes the assertions need; panics are fine in a test"
    )]
    fn the_gate_opens_with_the_backends_it_is_given() {
        let gpu = eframe::wgpu::Backends::DX12 | eframe::wgpu::Backends::GL;
        let eframe::egui_wgpu::WgpuSetup::CreateNew(setup) = wgpu_configuration(gpu).wgpu_setup else {
            unreachable!("eframe's default setup creates its own instance: the backends are set on it");
        };
        assert_eq!(setup.instance_descriptor.backends, gpu);
        assert!(!setup.instance_descriptor.backends.contains(eframe::wgpu::Backends::VULKAN));
        // Left alone, wgpu's default is what crashed (unless it read WGPU_BACKEND itself).
        let eframe::egui_wgpu::WgpuSetup::CreateNew(default) = eframe::WgpuConfiguration::default().wgpu_setup else {
            unreachable!("eframe's default setup creates its own instance");
        };
        if std::env::var_os("WGPU_BACKEND").is_none() {
            assert!(default.instance_descriptor.backends.contains(eframe::wgpu::Backends::VULKAN));
        }
    }
}
