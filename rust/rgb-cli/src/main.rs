use anyhow::{bail, Result};
mod daemon;
use clap::{Parser, Subcommand};
use rgb_core::{effects, metrics::METRICS, open_devices, parse_color, run_loop, scale, Device, Rgb};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

#[derive(Parser)]
#[command(about = "Gemeinsame RGB-Steuerung (Rust-Port, wird Gerät für Gerät erweitert)")]
struct Cli {
    /// Kommagetrennt, z. B. pad
    #[arg(long, global = true, value_delimiter = ',')]
    only: Option<Vec<String>>,
    /// 0-255
    #[arg(long, global = true, default_value_t = 255)]
    brightness: u8,
    #[command(subcommand)]
    cmd: Cmd,
}

#[derive(Subcommand)]
enum Cmd {
    /// Zeigt die verbundenen Geräte
    Devices,
    /// Setzt eine feste Farbe (RRGGBB)
    Set {
        #[arg(long)]
        color: String,
        /// Sekunden, die die Farbe gehalten wird (Lüfter brauchen einen laufenden Prozess)
        #[arg(long, default_value_t = 0)]
        hold: u64,
    },
    /// Schaltet alle Geräte aus
    Off,
    /// Hintergrunddienst: Audio-Effekt bei Musik, sonst Ruhe-Effekt (rgb_config.json)
    Daemon,
    /// Läuft einen Effekt bis Strg+C
    Effect {
        name: String,
        #[arg(long)]
        color: Option<String>,
        /// Zyklen pro Sekunde
        #[arg(long, default_value_t = 0.3)]
        speed: f32,
        /// Nach so vielen Sekunden beenden (0 = bis Strg+C)
        #[arg(long, default_value_t = 0)]
        duration: u64,
    },
}

fn show_once(devices: &mut [Box<dyn Device>], color: Rgb) {
    let fx = move |_t: f32, _x: f32, _y: f32, _dev: &str| color;
    for d in devices.iter_mut() {
        if let Err(e) = d.show(&fx, 0.0) {
            eprintln!("[-] {}: {e}", d.name());
        }
    }
}

fn main() -> Result<()> {
    let cli = Cli::parse();
    if let Cmd::Daemon = cli.cmd {
        return daemon::run(cli.only);
    }
    let mut devices = open_devices(cli.only.as_deref());
    if devices.is_empty() {
        bail!("Keine Geräte verfügbar.");
    }
    match cli.cmd {
        Cmd::Devices => {
            let names: Vec<_> = devices.iter().map(|d| d.name()).collect();
            println!("Verbunden: {}", names.join(", "));
        }
        Cmd::Set { color, hold } => {
            let c = scale(parse_color(&color)?, cli.brightness);
            let end = std::time::Instant::now() + std::time::Duration::from_secs(hold);
            show_once(&mut devices, c);
            while std::time::Instant::now() < end {
                std::thread::sleep(std::time::Duration::from_millis(100));
                show_once(&mut devices, c);
            }
            println!("ok");
        }
        Cmd::Off => {
            show_once(&mut devices, (0, 0, 0));
            println!("ok");
        }
        Cmd::Daemon => unreachable!(),
        Cmd::Effect { name, color, speed, duration } => {
            let color = color.as_deref().map(parse_color).transpose()?;
            let base = effects::make(&name, color, speed, &METRICS)
                .ok_or_else(|| anyhow::anyhow!("Unbekannter Effekt. Verfügbar: {}", effects::NAMES.join(", ")))?;
            METRICS.start(effects::needs(&name));
            let br = cli.brightness;
            let fx = move |t: f32, x: f32, y: f32, dev: &str| scale(base(t, x, y, dev), br);
            let stop = Arc::new(AtomicBool::new(false));
            let s2 = stop.clone();
            ctrlc::set_handler(move || s2.store(true, Ordering::Relaxed))?;
            if duration > 0 {
                let s3 = stop.clone();
                std::thread::spawn(move || {
                    std::thread::sleep(std::time::Duration::from_secs(duration));
                    s3.store(true, Ordering::Relaxed);
                });
            }
            println!("Effekt läuft, Strg+C zum Beenden.");
            run_loop(&mut devices, &fx, &stop);
            METRICS.stop();
            show_once(&mut devices, (0, 0, 0));
        }
    }
    for d in devices.iter_mut() {
        let _ = d.close();
    }
    Ok(())
}
