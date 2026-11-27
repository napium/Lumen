use anyhow::{bail, Result};
use clap::{Parser, Subcommand};
use rgb_core::{open_devices, parse_color, scale, Device, Rgb};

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
    }
    Ok(())
}
