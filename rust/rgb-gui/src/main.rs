#![windows_subsystem = "windows"]

use eframe::egui;
use rgb_core::config::{self, Config};
use rgb_core::parse_color;
use std::os::windows::process::CommandExt;
use std::process::Command;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

const EFFECTS: &[(&str, &str)] = &[
    ("system", "System (CPU / GPU / RAM / Wasser)"),
    ("off", "Aus"),
    ("static", "Feste Farbe"),
    ("rainbow", "Regenbogenwelle"),
    ("breathe", "Pulsieren"),
    ("comet", "Komet"),
    ("fire", "Feuer"),
    ("aurora", "Aurora (Nordlicht)"),
    ("cpu", "CPU-Auslastung"),
    ("gpu", "GPU-Auslastung"),
    ("ram", "RAM-Auslastung"),
    ("temp", "Wassertemperatur"),
    ("audio", "Audio-Visualizer (dauerhaft)"),
];

fn uses_color(effect: &str) -> bool {
    matches!(effect, "static" | "breathe" | "comet")
}

fn uses_speed(effect: &str) -> bool {
    matches!(effect, "rainbow" | "breathe" | "comet" | "fire" | "aurora")
}

fn is_daemon_running() -> bool {
    Command::new("tasklist")
        .args(["/FI", "IMAGENAME eq rgb.exe", "/NH"])
        .creation_flags(0x0800_0000)
        .output()
        .map(|o| String::from_utf8_lossy(&o.stdout).to_ascii_lowercase().contains("rgb.exe"))
        .unwrap_or(false)
}

fn run_schtasks(arg: &str) {
    let _ = Command::new("schtasks")
        .args([arg, "/TN", "RGB Daemon"])
        .creation_flags(0x0800_0000)
        .output();
}

struct RgbApp {
    cfg: Config,
    last_saved: Config,
    color_rgb: [u8; 3],
    use_custom_color: bool,
    status: String,
    dirty_since: Option<Instant>,
    daemon_running: Arc<AtomicBool>,
}

impl RgbApp {
    fn new() -> Self {
        let cfg = config::load();
        let (use_custom_color, color_rgb) = if cfg.idle_color.is_empty() {
            (false, [0, 229, 255])
        } else if let Ok((r, g, b)) = parse_color(&cfg.idle_color) {
            (true, [r, g, b])
        } else {
            (false, [0, 229, 255])
        };

        let daemon_running = Arc::new(AtomicBool::new(is_daemon_running()));
        let flag = daemon_running.clone();
        std::thread::spawn(move || loop {
            std::thread::sleep(Duration::from_secs(3));
            flag.store(is_daemon_running(), Ordering::Relaxed);
        });

        Self {
            last_saved: cfg.clone(),
            cfg,
            color_rgb,
            use_custom_color,
            status: "Bereit".into(),
            dirty_since: None,
            daemon_running,
        }
    }

    fn sync_color_string(&mut self) {
        if self.cfg.idle_effect == "comet" && !self.use_custom_color {
            self.cfg.idle_color.clear();
        } else if uses_color(&self.cfg.idle_effect) && (self.use_custom_color || self.cfg.idle_effect != "comet") {
            self.cfg.idle_color = format!("{:02X}{:02X}{:02X}", self.color_rgb[0], self.color_rgb[1], self.color_rgb[2]);
        }
    }

    fn save_now(&mut self) {
        self.sync_color_string();
        if self.cfg == self.last_saved {
            self.dirty_since = None;
            return;
        }
        match config::save(&self.cfg) {
            Ok(()) => {
                self.last_saved = self.cfg.clone();
                self.dirty_since = None;
                self.status = "Gespeichert".into();
            }
            Err(e) => {
                self.status = format!("Fehler beim Speichern: {e}");
            }
        }
    }

    fn mark_dirty(&mut self) {
        self.sync_color_string();
        if self.cfg != self.last_saved && self.dirty_since.is_none() {
            self.dirty_since = Some(Instant::now());
        }
    }
}

impl eframe::App for RgbApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        // Änderungen beim Schieben leicht bündeln, damit nicht bei jedem Pixel geschrieben wird.
        if let Some(since) = self.dirty_since {
            if since.elapsed() >= Duration::from_millis(120) {
                self.save_now();
            } else {
                ctx.request_repaint_after(Duration::from_millis(60));
            }
        }
        ctx.request_repaint_after(Duration::from_secs(2));

        egui::CentralPanel::default().show(ctx, |ui| {
            ui.heading("RGB Steuerung");
            ui.add_space(6.0);

            ui.group(|ui| {
                ui.set_width(ui.available_width());
                ui.label(egui::RichText::new("Ruhe-Effekt (ohne Musik)").strong());
                ui.add_space(4.0);

                let current_label = EFFECTS
                    .iter()
                    .find(|(id, _)| *id == self.cfg.idle_effect)
                    .map(|(_, label)| *label)
                    .unwrap_or(&self.cfg.idle_effect);

                let prev_effect = self.cfg.idle_effect.clone();
                egui::ComboBox::from_id_salt("idle_effect")
                    .selected_text(current_label)
                    .width(ui.available_width() - 8.0)
                    .show_ui(ui, |ui| {
                        for &(id, label) in EFFECTS {
                            ui.selectable_value(&mut self.cfg.idle_effect, id.to_string(), label);
                        }
                    });
                if self.cfg.idle_effect != prev_effect {
                    if self.cfg.idle_effect == "static" || self.cfg.idle_effect == "breathe" {
                        self.use_custom_color = true;
                    }
                    self.save_now();
                }

                if uses_color(&self.cfg.idle_effect) {
                    ui.add_space(6.0);
                    ui.horizontal(|ui| {
                        if self.cfg.idle_effect == "comet" {
                            if ui.checkbox(&mut self.use_custom_color, "Feste Farbe").changed() {
                                self.save_now();
                            }
                        } else {
                            ui.label("Farbe:");
                        }
                        if self.use_custom_color || self.cfg.idle_effect != "comet" {
                            if ui.color_edit_button_srgb(&mut self.color_rgb).changed() {
                                self.mark_dirty();
                            }
                            ui.monospace(format!("#{:02X}{:02X}{:02X}", self.color_rgb[0], self.color_rgb[1], self.color_rgb[2]));
                        }
                    });
                }

                if uses_speed(&self.cfg.idle_effect) {
                    ui.add_space(4.0);
                    let mut speed = self.cfg.idle_speed;
                    if ui.add(egui::Slider::new(&mut speed, 0.05..=1.50).text("Geschwindigkeit").fixed_decimals(2)).changed() {
                        self.cfg.idle_speed = (speed * 100.0).round() / 100.0;
                        self.mark_dirty();
                    }
                }
            });

            ui.add_space(8.0);

            ui.group(|ui| {
                ui.set_width(ui.available_width());
                ui.label(egui::RichText::new("Helligkeit").strong());
                ui.add_space(4.0);
                let mut br = self.cfg.brightness as u32;
                let pct = (br as f32 / 255.0 * 100.0).round() as u32;
                if ui.add(egui::Slider::new(&mut br, 0..=255).text(format!("{pct} %"))).changed() {
                    self.cfg.brightness = br as u8;
                    self.mark_dirty();
                }
            });

            ui.add_space(8.0);

            ui.group(|ui| {
                ui.set_width(ui.available_width());
                ui.label(egui::RichText::new("Auto-Audio (Musik-Modus)").strong());
                ui.add_space(4.0);
                if ui.checkbox(&mut self.cfg.auto_audio, "Audio-Effekt automatisch starten, wenn Musik läuft").changed() {
                    self.save_now();
                }

                ui.add_enabled_ui(self.cfg.auto_audio, |ui| {
                    ui.add_space(4.0);
                    ui.horizontal(|ui| {
                        ui.label("Player:");
                        if ui.text_edit_singleline(&mut self.cfg.player).changed() {
                            self.mark_dirty();
                        }
                    });
                    let mut delay = self.cfg.stop_delay;
                    if ui.add(egui::Slider::new(&mut delay, 1.0..=30.0).text("Nachlauf (s)").fixed_decimals(0)).changed() {
                        self.cfg.stop_delay = delay.round();
                        self.mark_dirty();
                    }
                });
            });

            ui.add_space(8.0);

            ui.group(|ui| {
                ui.set_width(ui.available_width());
                let running = self.daemon_running.load(Ordering::Relaxed);
                ui.horizontal(|ui| {
                    let (dot, txt, col) = if running {
                        ("●", "Daemon läuft", egui::Color32::from_rgb(80, 220, 120))
                    } else {
                        ("●", "Daemon gestoppt", egui::Color32::from_rgb(240, 90, 90))
                    };
                    ui.colored_label(col, format!("{dot} {txt}"));
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if running {
                            if ui.button("Stoppen").clicked() {
                                run_schtasks("/End");
                                self.daemon_running.store(false, Ordering::Relaxed);
                            }
                        } else if ui.button("Starten").clicked() {
                            run_schtasks("/Run");
                            self.daemon_running.store(true, Ordering::Relaxed);
                        }
                    });
                });
            });

            ui.add_space(6.0);
            ui.horizontal(|ui| {
                ui.small(&self.status);
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.small(config::config_path().display().to_string());
                });
            });
        });
    }
}

fn main() -> eframe::Result<()> {
    let opts = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([430.0, 410.0])
            .with_min_inner_size([360.0, 360.0])
            .with_resizable(true),
        ..Default::default()
    };
    eframe::run_native(
        "RGB Steuerung",
        opts,
        Box::new(|cc| {
            let mut visuals = egui::Visuals::dark();
            visuals.selection.bg_fill = egui::Color32::from_rgb(0, 140, 180);
            cc.egui_ctx.set_visuals(visuals);
            Ok(Box::new(RgbApp::new()))
        }),
    )
}
