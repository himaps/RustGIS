//! The offline activation gate, run before the main window is created (the spec's §9 and §10).
//!
//! An open trial or an activation lets the app start; everything else — an un-started trial, a
//! finished one, a rolled-back clock, a machine identifier this system can't read — only opens
//! through 先试用 or an activation code. There is deliberately no read-only or export way in
//! (spec §6, §10): closing the gate window quits the app.
//!
//! The card's numbers are the spec's contract: 684×344, two columns of 18 padding, 24 label
//! rows, 40 controls, 18 helper rows, the 224×40 激活 button centered under the columns; brand
//! gold #E3A93C on #0B1B1D, #4FBF8B success, #E2585E error.

use rustgis_engine::activation;
use rustgis_ui_egui::tl;

/// Brand gold, on the gate's dark base.
const GOLD: egui::Color32 = egui::Color32::from_rgb(0xE3, 0xA9, 0x3C);
/// The gate's base (spec §10).
const BASE: egui::Color32 = egui::Color32::from_rgb(0x0B, 0x1B, 0x1D);
/// The card, a step off the base.
const CARD: egui::Color32 = egui::Color32::from_rgb(0x10, 0x24, 0x28);
/// A success line (spec §10).
const GOOD: egui::Color32 = egui::Color32::from_rgb(0x4F, 0xBF, 0x8B);
/// An error line (spec §10).
const BAD: egui::Color32 = egui::Color32::from_rgb(0xE2, 0x58, 0x5E);
/// The dim helper text.
const DIM: egui::Color32 = egui::Color32::from_rgb(0x8A, 0xA0, 0xA3);

/// Show the gate when the license does not allow the app to open, waiting for 先试用 or a
/// successful activation. Returns once the app may open; a closed gate window (no 先试用, no
/// activation) has already quit the process.
pub fn enforce() {
    if activation::status().allowed() {
        return;
    }
    let gate = GateApp::new();
    let _ = eframe::run_native(
        "RustGIS",
        eframe::NativeOptions {
            viewport: egui::ViewportBuilder::default().with_inner_size([780.0, 560.0]).with_min_inner_size([780.0, 480.0]),
            wgpu_options: eframe::WgpuConfiguration::default(),
            ..Default::default()
        },
        Box::new(move |cc| {
            cc.egui_ctx.set_theme(egui::ThemePreference::Dark);
            Ok(Box::new(gate.clone()))
        }),
    );
}

#[derive(Clone)]
struct GateApp {
    status: activation::Status,
    machine_code: Result<String, activation::ActivationError>,
    input: String,
    message: Option<(bool, String)>,
    /// The 我有激活码 toggle on the expired page.
    code_entry: bool,
    /// The 联系开发者 toggle on the expired page.
    contact_shown: bool,
    /// A 先试用 or activation just succeeded: the gate is closing and the app will open.
    done: bool,
}

impl GateApp {
    fn new() -> Self {
        Self {
            status: activation::status(),
            machine_code: activation::machine_code(),
            input: String::new(),
            message: None,
            code_entry: false,
            contact_shown: false,
            done: false,
        }
    }

    /// The 激活 button: check the typed code against this machine and, on success, let the app
    /// open.
    fn activate(&mut self, ctx: &egui::Context) {
        match activation::verify(&self.input) {
            Ok(_) => {
                self.status = activation::status();
                self.message = Some((true, tl!("Activated. RustGIS is opening.").to_string()));
                self.done = true;
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            }
            Err(e) => self.message = Some((false, error_text(&e))),
        }
    }

    /// The 先试用 button: start the 14-day trial and let the app open.
    fn trial(&mut self, ctx: &egui::Context) {
        match activation::begin_trial() {
            Ok(()) => {
                self.status = activation::status();
                self.message = Some((true, tl!("The 14-day trial has started.").to_string()));
                self.done = true;
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            }
            Err(e) => self.message = Some((false, error_text(&e))),
        }
    }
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
        egui::CentralPanel::default().frame(egui::Frame::central_panel(ui.style()).fill(BASE)).show(ui, |ui| {
            egui::ScrollArea::both().auto_shrink([true, true]).show(ui, |ui| {
                let expired = matches!(self.status, activation::Status::Expired { .. });
                ui.vertical_centered(|ui| {
                    ui.add_space(18.0);
                    egui::Frame::new()
                        .fill(CARD)
                        .corner_radius(10.0)
                        .stroke(egui::Stroke::new(1.0, egui::Color32::from_rgba_unmultiplied(0xE3, 0xA9, 0x3C, 80)))
                        .inner_margin(18.0)
                        .show(ui, |ui| {
                            ui.set_min_size(egui::vec2(684.0, 344.0));
                            if expired {
                                self.expired_page(ui);
                            } else {
                                self.activation_card(ui);
                            }
                        });
                    // Under the card: the version on the left, the app's exit on the right.
                    ui.add_space(10.0);
                    ui.horizontal(|ui| {
                        ui.set_width(720.0);
                        ui.label(egui::RichText::new(format!("v{} · {}", env!("CARGO_PKG_VERSION"), std::env::consts::ARCH)).color(DIM));
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if ui.small_button(tl!("Exit the application")).clicked() {
                                if self.done {
                                    ui.ctx().send_viewport_cmd(egui::ViewportCommand::Close);
                                } else {
                                    std::process::exit(0);
                                }
                            }
                        });
                    });
                    ui.add_space(12.0);
                });
            });
        });
    }
}

impl GateApp {
    /// The un-activated card (spec §10): two columns, the machine code over the activation
    /// entry, the 激活 button centered under the columns, 先试用 when the trial has not
    /// started.
    fn activation_card(&mut self, ui: &mut egui::Ui) {
        title_block(
            ui,
            tl!("Activate RustGIS"),
            Some(tl!("Offline activation · one authorization, valid for the long term · the code is bound to this machine")),
        );
        if matches!(&self.status, activation::Status::Trial { not_started: true, .. }) {
            helper(ui, tl!("A 14-day free trial is available"));
        }
        // The two columns: 本机机器码 over 输入激活码, 24 label rows, 40 controls, 18 helper
        // rows, their baselines on one line (spec §10).
        ui.horizontal(|ui| {
            ui.vertical(|ui| {
                ui.set_width(310.0);
                ui.horizontal(|ui| {
                    ui.set_min_height(24.0);
                    ui.label(egui::RichText::new(tl!("This machine's code")).strong());
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui.small_button(tl!("Copy")).clicked()
                            && let Ok(code) = &self.machine_code
                        {
                            ui.ctx().copy_text(code.clone());
                        }
                    });
                });
                control_row(ui, |ui| match &self.machine_code {
                    Ok(code) => {
                        ui.label(egui::RichText::new(code.as_str()).color(GOLD).strong());
                    }
                    Err(_) => {
                        ui.label(egui::RichText::new(tl!("No machine identifier could be read here.")).color(DIM));
                    }
                });
                helper(ui, tl!("Send the machine code to the maintainer to receive an activation code"));
            });
            ui.vertical(|ui| {
                ui.set_width(310.0);
                ui.horizontal(|ui| {
                    ui.label(egui::RichText::new(tl!("Enter the activation code")).strong());
                    ui.set_min_height(24.0);
                });
                control_row(ui, |ui| {
                    ui.set_height(40.0);
                    ui.add(
                        egui::TextEdit::singleline(&mut self.input)
                            .hint_text(tl!("Four words, separated by dashes"))
                            .desired_width(f32::INFINITY),
                    );
                });
                helper(ui, tl!("Receive an activation code: send the machine code to license@fangyu.dev and the four words come back"));
            });
        });
        // The 激活 button: 224×40, centered under the two columns (spec §10); disabled when
        // no machine identifier can be read.
        let unusable = matches!(self.status, activation::Status::MachineIdUnavailable) || self.machine_code.is_err();
        ui.horizontal_centered(|ui| {
            ui.add_enabled_ui(!unusable, |ui| {
                if ui.add_sized([224.0, 40.0], egui::Button::new(tl!("Activate")).fill(GOLD)).clicked() {
                    self.activate(ui.ctx());
                }
            });
        });
        if matches!(&self.status, activation::Status::Trial { not_started: true, .. }) {
            // The secondary way in: no code, all features, until the trial runs out.
            ui.horizontal_centered(|ui| {
                if ui.add_sized([224.0, 30.0], egui::Button::new(tl!("Try it for 14 days")).fill(egui::Color32::TRANSPARENT)).clicked() {
                    self.trial(ui.ctx());
                }
            });
            helper(ui, tl!("No activation code: all features for 14 days; activation is needed when it ends"));
        }
        message(ui, &mut self.message);
    }

    /// The expired page (spec §10): a 434 px track, left aligned — the price cards, the
    /// buttons, the contact line; the code entry appears behind 我有激活码.
    fn expired_page(&mut self, ui: &mut egui::Ui) {
        let clock_anomaly = matches!(&self.status, activation::Status::Expired { clock_anomaly: true });
        title_block(
            ui,
            tl!("The trial has ended"),
            Some(if clock_anomaly {
                tl!("The system clock was rolled back: the trial ended. Set the correct time, then activate.")
            } else {
                tl!(
                    "The 14-day trial is over; without an activation the software cannot open. The license costs 0 yuan — contact the developer for an activation code; existing projects are unaffected."
                )
            }),
        );
        ui.scope(|ui| {
            ui.set_min_width(434.0);
            ui.horizontal(|ui| {
                price_card(
                    ui,
                    tl!("0-yuan license"),
                    tl!("Single machine, permanent"),
                    tl!("One machine, one code; send the machine code to the developer to receive a permanent activation code"),
                );
                price_card(
                    ui,
                    tl!("Team license"),
                    tl!("Unlimited machines"),
                    tl!("One machine-code ledger, bulk activation and central machine changes, also at 0 yuan"),
                );
            });
            ui.add_space(12.0);
            ui.horizontal(|ui| {
                if ui.add_sized([224.0, 40.0], egui::Button::new(tl!("I have an activation code")).fill(GOLD)).clicked() {
                    self.code_entry = true;
                }
                if ui.button(tl!("Contact the developer")).clicked() {
                    self.contact_shown = !self.contact_shown;
                }
                if self.contact_shown {
                    ui.label(tl!(
                        "Send the machine code to license@fangyu.dev; the four words back activate it, and the trial is not extended"
                    ));
                }
            });
            if self.code_entry {
                ui.add_space(8.0);
                ui.horizontal(|ui| {
                    ui.add(
                        egui::TextEdit::singleline(&mut self.input).hint_text(tl!("Four words, separated by dashes")).desired_width(250.0),
                    );
                    let button = ui.add_sized([120.0, 32.0], egui::Button::new(tl!("Activate")).fill(GOLD));
                    if button.clicked() {
                        self.activate(ui.ctx());
                    }
                });
            }
            message(ui, &mut self.message);
        });
    }
}

fn price_card(ui: &mut egui::Ui, kind: &str, sub: &str, detail: &str) {
    egui::Frame::new()
        .fill(egui::Color32::from_rgb(0x0D, 0x1E, 0x21))
        .corner_radius(8.0)
        .stroke(egui::Stroke::new(1.0, egui::Color32::from_rgba_unmultiplied(0xE3, 0xA9, 0x3C, 50)))
        .inner_margin(12.0)
        .show(ui, |ui| {
            ui.set_width(200.0);
            ui.label(egui::RichText::new(kind).strong());
            ui.label(egui::RichText::new(format!("{sub} · ¥0")).color(GOLD));
            ui.label(detail);
        });
}

/// The card's title block: the title in brand gold, the subtitle in dim text (spec §10).
fn title_block(ui: &mut egui::Ui, title: &str, sub: Option<&str>) {
    ui.label(egui::RichText::new(title).strong().color(GOLD));
    if let Some(sub) = sub {
        ui.label(egui::RichText::new(sub).color(DIM));
    }
    ui.add_space(6.0);
}

/// A 40 px control row, so the two columns keep their baselines (spec §10).
fn control_row(ui: &mut egui::Ui, content: impl FnOnce(&mut egui::Ui)) {
    ui.horizontal(|ui| {
        ui.set_min_height(40.0);
        content(ui);
    });
}

/// An 18 px helper row (spec §10).
fn helper(ui: &mut egui::Ui, text: impl AsRef<str>) {
    ui.add_space(2.0);
    ui.label(egui::RichText::new(text.as_ref()).color(DIM));
}

/// The success/error line under the card: green #4FBF8B, red #E2585E.
fn message(ui: &mut egui::Ui, message: &mut Option<(bool, String)>) {
    let Some((ok, text)) = message else {
        return;
    };
    ui.label(egui::RichText::new(text.as_str()).color(if *ok { GOOD } else { BAD }));
}

/// An activation failure, in the gate's language (the spec's §7 wording).
fn error_text(e: &activation::ActivationError) -> String {
    use activation::ActivationError as E;
    match e {
        E::InvalidInput => tl!("Enter four words, separated by dashes").to_string(),
        E::BadWord(word) => format!("「{word}」 is not in the word list — check for typos"),
        E::WrongLength(n) => format!("Four words are needed; this one has {n}"),
        E::Mismatch => tl!("The activation code does not match this machine's code").to_string(),
        E::MachineIdUnavailable => tl!("No machine identifier could be read: retry on a physical machine or a complete system").to_string(),
        E::WriteFailed(_) => tl!("The license file could not be written: check the settings folder's permissions").to_string(),
        E::Internal(detail) => detail.clone(),
    }
}
