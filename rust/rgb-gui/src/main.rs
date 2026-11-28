#![windows_subsystem = "windows"]

use eframe::egui::{self, Color32, Margin, RichText, Rounding, Stroke, Vec2};
use rgb_core::config::{self, Config};
use rgb_core::parse_color;
use std::os::windows::process::CommandExt;
use std::process::Command;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};
use tray_icon::menu::{Menu, MenuEvent, MenuItem, PredefinedMenuItem};
use tray_icon::{MouseButton, MouseButtonState, TrayIcon, TrayIconBuilder, TrayIconEvent};

struct EffectMeta {
    id: &'static str,
    title: &'static str,
    subtitle: &'static str,
    accent: [u8; 3],
}

const EFFECTS: &[EffectMeta] = &[
    EffectMeta { id: "system", title: "System", subtitle: "CPU · GPU · RAM · Wasser", accent: [0, 212, 255] },
    EffectMeta { id: "audio", title: "Audio", subtitle: "Musik-Spektrum", accent: [185, 90, 255] },
    EffectMeta { id: "rainbow", title: "Regenbogen", subtitle: "Welle links -> rechts", accent: [255, 110, 180] },
    EffectMeta { id: "comet", title: "Komet", subtitle: "Lauflicht mit Schweif", accent: [80, 190, 255] },
    EffectMeta { id: "fire", title: "Feuer", subtitle: "Warme Flammen", accent: [255, 115, 35] },
    EffectMeta { id: "aurora", title: "Aurora", subtitle: "Nordlicht-Schimmer", accent: [60, 235, 175] },
    EffectMeta { id: "breathe", title: "Pulsieren", subtitle: "Sanftes Atmen", accent: [120, 170, 255] },
    EffectMeta { id: "static", title: "Statisch", subtitle: "Feste Einzelfarbe", accent: [230, 235, 245] },
    EffectMeta { id: "cpu", title: "CPU-Last", subtitle: "Blau -> Rot", accent: [90, 165, 255] },
    EffectMeta { id: "gpu", title: "GPU-Last", subtitle: "Blau -> Rot", accent: [255, 155, 70] },
    EffectMeta { id: "ram", title: "RAM-Pegel", subtitle: "Balken auf Modulen", accent: [110, 230, 140] },
    EffectMeta { id: "temp", title: "Wassertemp", subtitle: "28-45 °C Skala", accent: [70, 215, 235] },
    EffectMeta { id: "off", title: "Aus", subtitle: "Alle LEDs dunkel", accent: [95, 102, 115] },
];

const SWATCHES: &[([u8; 3], &str)] = &[
    ([0, 229, 255], "Cyan"),
    ([255, 0, 128], "Magenta"),
    ([255, 45, 45], "Rot"),
    ([255, 130, 0], "Orange"),
    ([255, 210, 0], "Gelb"),
    ([0, 230, 110], "Grün"),
    ([40, 100, 255], "Blau"),
    ([255, 240, 220], "Warmweiß"),
];

fn uses_color(effect: &str) -> bool {
    matches!(effect, "static" | "breathe" | "comet")
}

fn uses_speed(effect: &str) -> bool {
    matches!(effect, "rainbow" | "breathe" | "comet" | "fire" | "aurora")
}

fn is_daemon_running() -> bool {
    let out = Command::new("tasklist")
        .args(["/NH", "/FO", "CSV"])
        .creation_flags(0x0800_0000)
        .output();
    match out {
        Ok(o) => {
            let s = String::from_utf8_lossy(&o.stdout).to_ascii_lowercase();
            s.contains("\"rgb-daemon.exe\"") || s.contains("\"rgb.exe\"")
        }
        Err(_) => false,
    }
}

fn run_schtasks(arg: &str) {
    let _ = Command::new("schtasks")
        .args([arg, "/TN", "RGB Daemon"])
        .creation_flags(0x0800_0000)
        .output();
}

/// Erzeugt ein 32x32 RGB-Ring-Icon im RGBA-Format (für Fenster & System-Tray).
fn make_rgb_ring_rgba() -> Vec<u8> {
    let size = 32usize;
    let mut rgba = vec![0u8; size * size * 4];
    let c = (size as f32 - 1.0) / 2.0;
    for y in 0..size {
        for x in 0..size {
            let dx = x as f32 - c;
            let dy = y as f32 - c;
            let dist = (dx * dx + dy * dy).sqrt();
            let alpha = if (7.0..=14.0).contains(&dist) {
                1.0
            } else if (6.0..7.0).contains(&dist) {
                dist - 6.0
            } else if (14.0..=15.0).contains(&dist) {
                15.0 - dist
            } else {
                0.0
            };
            if alpha > 0.0 {
                let hue = (dy.atan2(dx) / (2.0 * std::f32::consts::PI)).rem_euclid(1.0);
                let (r, g, b) = rgb_core::effects::hsv(hue, 1.0, 0.92);
                let idx = (y * size + x) * 4;
                rgba[idx] = r;
                rgba[idx + 1] = g;
                rgba[idx + 2] = b;
                rgba[idx + 3] = (alpha * 255.0) as u8;
            }
        }
    }
    rgba
}

fn show_window(ctx: &egui::Context) {
    ctx.send_viewport_cmd(egui::ViewportCommand::Visible(true));
    ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(false));
    ctx.send_viewport_cmd(egui::ViewportCommand::Focus);
    ctx.request_repaint();
}

fn apply_theme(ctx: &egui::Context) {
    let mut style = (*ctx.style()).clone();
    let mut v = egui::Visuals::dark();
    v.panel_fill = Color32::from_rgb(15, 18, 25);
    v.window_fill = Color32::from_rgb(15, 18, 25);
    v.extreme_bg_color = Color32::from_rgb(10, 12, 17);
    v.faint_bg_color = Color32::from_rgb(24, 29, 40);
    v.widgets.noninteractive.bg_fill = Color32::from_rgb(23, 27, 36);
    v.widgets.noninteractive.bg_stroke = Stroke::new(1.0_f32, Color32::from_rgb(38, 45, 60));
    v.widgets.noninteractive.fg_stroke = Stroke::new(1.0_f32, Color32::from_rgb(210, 216, 228));
    v.widgets.inactive.bg_fill = Color32::from_rgb(30, 36, 48);
    v.widgets.inactive.bg_stroke = Stroke::new(1.0_f32, Color32::from_rgb(46, 54, 72));
    v.widgets.hovered.bg_fill = Color32::from_rgb(40, 48, 65);
    v.widgets.hovered.bg_stroke = Stroke::new(1.0_f32, Color32::from_rgb(0, 195, 235));
    v.widgets.active.bg_fill = Color32::from_rgb(0, 145, 185);
    v.selection.bg_fill = Color32::from_rgb(0, 165, 205);
    v.selection.stroke = Stroke::new(1.0_f32, Color32::from_rgb(0, 225, 255));
    let r = Rounding::same(8.0);
    v.widgets.noninteractive.rounding = r;
    v.widgets.inactive.rounding = r;
    v.widgets.hovered.rounding = r;
    v.widgets.active.rounding = r;
    style.visuals = v;
    style.spacing.item_spacing = Vec2::new(8.0, 8.0);
    style.spacing.slider_width = 210.0;
    ctx.set_style(style);
}

struct RgbApp {
    cfg: Config,
    last_saved: Config,
    color_rgb: [u8; 3],
    use_custom_color: bool,
    status: String,
    dirty_since: Option<Instant>,
    daemon_running: Arc<AtomicBool>,
    quit_requested: Arc<AtomicBool>,
    toggle_audio_requested: Arc<AtomicBool>,
    _tray: Option<TrayIcon>,
}

impl RgbApp {
    fn new(ctx: &egui::Context, start_minimized: bool) -> Self {
        apply_theme(ctx);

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

        let quit_requested = Arc::new(AtomicBool::new(false));
        let toggle_audio_requested = Arc::new(AtomicBool::new(false));

        let item_open = MenuItem::new("Öffnen", true, None);
        let item_audio = MenuItem::new("Auto-Audio umschalten", true, None);
        let item_quit = MenuItem::new("Beenden", true, None);
        let id_open = item_open.id().clone();
        let id_audio = item_audio.id().clone();
        let id_quit = item_quit.id().clone();

        let menu = Menu::new();
        let _ = menu.append_items(&[
            &item_open,
            &item_audio,
            &PredefinedMenuItem::separator(),
            &item_quit,
        ]);

        let tray = tray_icon::Icon::from_rgba(make_rgb_ring_rgba(), 32, 32)
            .ok()
            .and_then(|icon| {
                TrayIconBuilder::new()
                    .with_menu(Box::new(menu))
                    .with_tooltip("RGB Steuerung")
                    .with_icon(icon)
                    .build()
                    .ok()
            });

        let ctx_tray = ctx.clone();
        TrayIconEvent::set_event_handler(Some(move |ev| {
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            }
            | TrayIconEvent::DoubleClick {
                button: MouseButton::Left,
                ..
            } = ev
            {
                show_window(&ctx_tray);
            }
        }));

        let ctx_menu = ctx.clone();
        let quit_flag = quit_requested.clone();
        let audio_flag = toggle_audio_requested.clone();
        MenuEvent::set_event_handler(Some(move |ev: MenuEvent| {
            if ev.id == id_open {
                show_window(&ctx_menu);
            } else if ev.id == id_audio {
                audio_flag.store(true, Ordering::Relaxed);
                ctx_menu.request_repaint();
            } else if ev.id == id_quit {
                quit_flag.store(true, Ordering::Relaxed);
                ctx_menu.send_viewport_cmd(egui::ViewportCommand::Close);
                ctx_menu.request_repaint();
            }
        }));

        if start_minimized {
            ctx.send_viewport_cmd(egui::ViewportCommand::Visible(false));
        }

        Self {
            last_saved: cfg.clone(),
            cfg,
            color_rgb,
            use_custom_color,
            status: "Bereit".into(),
            dirty_since: None,
            daemon_running,
            quit_requested,
            toggle_audio_requested,
            _tray: tray,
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
                self.status = format!("Speicherfehler: {e}");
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

fn card(ui: &mut egui::Ui, add_contents: impl FnOnce(&mut egui::Ui)) {
    egui::Frame::none()
        .fill(Color32::from_rgb(23, 28, 38))
        .stroke(Stroke::new(1.0_f32, Color32::from_rgb(38, 46, 62)))
        .rounding(Rounding::same(10.0))
        .inner_margin(Margin::same(12.0))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            add_contents(ui);
        });
}

impl eframe::App for RgbApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        if self.toggle_audio_requested.swap(false, Ordering::Relaxed) {
            self.cfg.auto_audio = !self.cfg.auto_audio;
            self.save_now();
        }

        let close_req = ctx.input(|i| i.viewport().close_requested());
        if close_req && !self.quit_requested.load(Ordering::Relaxed) {
            ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
            ctx.send_viewport_cmd(egui::ViewportCommand::Visible(false));
        }
        if ctx.input(|i| i.viewport().minimized) == Some(true) {
            ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(false));
            ctx.send_viewport_cmd(egui::ViewportCommand::Visible(false));
        }

        if let Some(since) = self.dirty_since {
            if since.elapsed() >= Duration::from_millis(120) {
                self.save_now();
            } else {
                ctx.request_repaint_after(Duration::from_millis(60));
            }
        }
        ctx.request_repaint_after(Duration::from_secs(2));

        egui::CentralPanel::default()
            .frame(egui::Frame::none().fill(Color32::from_rgb(15, 18, 25)).inner_margin(Margin::same(14.0)))
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    ui.vertical(|ui| {
                        ui.label(RichText::new("RGB Steuerung").size(20.0).strong().color(Color32::WHITE));
                        ui.label(RichText::new("Direkte Hardware-Kontrolle ohne iCUE / RGB Fusion").size(11.5).color(Color32::from_rgb(140, 150, 170)));
                    });
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        let running = self.daemon_running.load(Ordering::Relaxed);
                        let (bg, fg, label) = if running {
                            (Color32::from_rgb(20, 58, 42), Color32::from_rgb(80, 230, 145), "● Daemon aktiv")
                        } else {
                            (Color32::from_rgb(64, 26, 30), Color32::from_rgb(245, 105, 105), "● Daemon aus")
                        };
                        let btn = egui::Button::new(RichText::new(label).size(12.0).color(fg))
                            .fill(bg)
                            .stroke(Stroke::new(1.0_f32, fg.gamma_multiply(0.45)))
                            .rounding(Rounding::same(14.0));
                        let resp = ui.add(btn).on_hover_text(if running { "Klicken zum Stoppen" } else { "Klicken zum Starten" });
                        if resp.clicked() {
                            if running {
                                run_schtasks("/End");
                                self.daemon_running.store(false, Ordering::Relaxed);
                            } else {
                                run_schtasks("/Run");
                                self.daemon_running.store(true, Ordering::Relaxed);
                            }
                        }
                    });
                });

                ui.add_space(10.0);

                card(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.label(RichText::new("RUHE-EFFEKT").size(11.5).strong().color(Color32::from_rgb(0, 212, 255)));
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            ui.label(RichText::new("läuft, wenn keine Musik spielt").size(11.0).color(Color32::from_rgb(130, 140, 160)));
                        });
                    });
                    ui.add_space(6.0);

                    let cols = 3;
                    let spacing = 6.0;
                    let tile_w = ((ui.available_width() - spacing * (cols as f32 - 1.0)) / cols as f32).floor();
                    let tile_h = 42.0;

                    for chunk in EFFECTS.chunks(cols) {
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = spacing;
                            for meta in chunk {
                                let selected = self.cfg.idle_effect == meta.id;
                                let acc = Color32::from_rgb(meta.accent[0], meta.accent[1], meta.accent[2]);
                                let fill = if selected {
                                    Color32::from_rgb(24, 46, 62)
                                } else {
                                    Color32::from_rgb(30, 36, 49)
                                };
                                let stroke = if selected {
                                    Stroke::new(1.5_f32, acc)
                                } else {
                                    Stroke::new(1.0_f32, Color32::from_rgb(45, 53, 70))
                                };

                                let (rect, resp) = ui.allocate_exact_size(Vec2::new(tile_w, tile_h), egui::Sense::click());
                                let fill = if resp.hovered() && !selected {
                                    Color32::from_rgb(38, 45, 60)
                                } else {
                                    fill
                                };
                                ui.painter().rect(rect, Rounding::same(8.0), fill, stroke);

                                let dot_pos = egui::pos2(rect.left() + 12.0, rect.center().y);
                                ui.painter().circle_filled(dot_pos, 4.5, acc);

                                let text_x = rect.left() + 24.0;
                                ui.painter().text(
                                    egui::pos2(text_x, rect.top() + 8.0),
                                    egui::Align2::LEFT_TOP,
                                    meta.title,
                                    egui::FontId::proportional(13.0),
                                    if selected { Color32::WHITE } else { Color32::from_rgb(215, 222, 235) },
                                );
                                ui.painter().text(
                                    egui::pos2(text_x, rect.top() + 24.0),
                                    egui::Align2::LEFT_TOP,
                                    meta.subtitle,
                                    egui::FontId::proportional(10.0),
                                    Color32::from_rgb(135, 145, 165),
                                );

                                if resp.clicked() {
                                    self.cfg.idle_effect = meta.id.to_string();
                                    if meta.id == "static" || meta.id == "breathe" {
                                        self.use_custom_color = true;
                                    }
                                    self.save_now();
                                }
                            }
                        });
                    }

                    if uses_color(&self.cfg.idle_effect) {
                        ui.add_space(6.0);
                        ui.separator();
                        ui.add_space(4.0);
                        ui.horizontal(|ui| {
                            if self.cfg.idle_effect == "comet" {
                                if ui.checkbox(&mut self.use_custom_color, "Feste Farbe").changed() {
                                    self.save_now();
                                }
                            } else {
                                ui.label(RichText::new("Farbe:").color(Color32::from_rgb(190, 200, 215)));
                            }
                            if self.use_custom_color || self.cfg.idle_effect != "comet" {
                                if ui.color_edit_button_srgb(&mut self.color_rgb).changed() {
                                    self.mark_dirty();
                                }
                                for &(sw, name) in SWATCHES {
                                    let c = Color32::from_rgb(sw[0], sw[1], sw[2]);
                                    let active = self.color_rgb == sw;
                                    let (r, resp) = ui.allocate_exact_size(Vec2::splat(18.0), egui::Sense::click());
                                    ui.painter().rect(
                                        r,
                                        Rounding::same(5.0),
                                        c,
                                        if active { Stroke::new(2.0_f32, Color32::WHITE) } else { Stroke::new(1.0_f32, Color32::from_rgb(60, 70, 90)) },
                                    );
                                    if resp.on_hover_text(name).clicked() {
                                        self.color_rgb = sw;
                                        self.save_now();
                                    }
                                }
                            }
                        });
                    }

                    if uses_speed(&self.cfg.idle_effect) {
                        ui.add_space(4.0);
                        let mut speed = self.cfg.idle_speed;
                        if ui.add(egui::Slider::new(&mut speed, 0.05..=1.50).text("Tempo").fixed_decimals(2)).changed() {
                            self.cfg.idle_speed = (speed * 100.0).round() / 100.0;
                            self.mark_dirty();
                        }
                    }
                });

                ui.add_space(8.0);

                card(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.label(RichText::new("HELLIGKEIT").size(11.5).strong().color(Color32::from_rgb(0, 212, 255)));
                        ui.add_space(8.0);
                        let mut br = self.cfg.brightness as u32;
                        let pct = (br as f32 / 255.0 * 100.0).round() as u32;
                        if ui.add(egui::Slider::new(&mut br, 0..=255).text(format!("{pct} %"))).changed() {
                            self.cfg.brightness = br as u8;
                            self.mark_dirty();
                        }
                    });
                });

                ui.add_space(8.0);

                card(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.label(RichText::new("AUTO-AUDIO").size(11.5).strong().color(Color32::from_rgb(185, 90, 255)));
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            let (bg, fg, txt) = if self.cfg.auto_audio {
                                (Color32::from_rgb(48, 30, 82), Color32::from_rgb(205, 145, 255), "Aktiv")
                            } else {
                                (Color32::from_rgb(35, 40, 52), Color32::from_rgb(140, 150, 170), "Deaktiviert")
                            };
                            let btn = egui::Button::new(RichText::new(txt).size(12.0).color(fg))
                                .fill(bg)
                                .stroke(Stroke::new(1.0_f32, fg.gamma_multiply(0.5)))
                                .rounding(Rounding::same(12.0));
                            if ui.add(btn).clicked() {
                                self.cfg.auto_audio = !self.cfg.auto_audio;
                                self.save_now();
                            }
                        });
                    });
                    ui.label(RichText::new("Wechselt automatisch auf Audio-Visualizer, sobald Musik spielt").size(11.5).color(Color32::from_rgb(160, 170, 190)));

                    ui.add_enabled_ui(self.cfg.auto_audio, |ui| {
                        ui.add_space(4.0);
                        ui.horizontal(|ui| {
                            ui.label("Player:");
                            if ui.add(egui::TextEdit::singleline(&mut self.cfg.player).desired_width(140.0)).changed() {
                                self.mark_dirty();
                            }
                            let mut delay = self.cfg.stop_delay;
                            ui.label("Nachlauf:");
                            if ui.add(egui::Slider::new(&mut delay, 1.0..=30.0).suffix(" s").fixed_decimals(0)).changed() {
                                self.cfg.stop_delay = delay.round();
                                self.mark_dirty();
                            }
                        });
                    });
                });

                ui.add_space(6.0);
                ui.horizontal(|ui| {
                    ui.label(RichText::new(&self.status).size(11.0).color(Color32::from_rgb(120, 132, 152)));
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.label(RichText::new("Schließen (X) minimiert in den Tray").size(11.0).color(Color32::from_rgb(110, 120, 140)));
                    });
                });
            });
    }
}

fn main() -> eframe::Result<()> {
    let start_minimized = std::env::args().any(|a| a == "--minimized");
    let icon = egui::IconData {
        rgba: make_rgb_ring_rgba(),
        width: 32,
        height: 32,
    };
    let opts = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([520.0, 620.0])
            .with_min_inner_size([460.0, 560.0])
            .with_icon(Arc::new(icon)),
        ..Default::default()
    };
    eframe::run_native(
        "RGB Steuerung",
        opts,
        Box::new(move |cc| Ok(Box::new(RgbApp::new(&cc.egui_ctx, start_minimized)))),
    )
}
