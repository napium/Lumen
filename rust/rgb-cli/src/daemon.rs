//! Daemon: Audio-Effekt, solange der Player Ton ausgibt, sonst der Ruhe-Effekt aus rgb_config.json.

use anyhow::Result;
use rgb_core::config::{self, Config};
use rgb_core::effects::{self, Boxed};
use rgb_core::metrics::METRICS;
use rgb_core::{open_devices, parse_color, player, run_loop, scale};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, RwLock};
use std::time::{Duration, Instant};

fn build(cfg: &Config, music: bool) -> Result<Boxed> {
    let (name, color, speed) = if music {
        ("audio", None, 0.3)
    } else if cfg.idle_effect == "off" {
        ("static", Some((0, 0, 0)), 0.3)
    } else {
        let c = if cfg.idle_color.is_empty() { None } else { Some(parse_color(&cfg.idle_color)?) };
        (cfg.idle_effect.as_str(), c, cfg.idle_speed)
    };
    let base = effects::make(name, color, speed, &METRICS).ok_or_else(|| anyhow::anyhow!("Unbekannter Effekt '{name}'"))?;
    METRICS.stop();
    METRICS.start(effects::needs(name));
    let br = cfg.brightness;
    Ok(Box::new(move |t, x, y, d| scale(base(t, x, y, d), br)))
}

pub fn run(only: Option<Vec<String>>) -> Result<()> {
    let mut devices = open_devices(only.as_deref());
    anyhow::ensure!(!devices.is_empty(), "Keine Geräte verfügbar.");

    let stop = Arc::new(AtomicBool::new(false));
    let s2 = stop.clone();
    ctrlc::set_handler(move || s2.store(true, Ordering::Relaxed))?;

    let current: RwLock<Boxed> = RwLock::new(Box::new(|_, _, _, _| (0, 0, 0)));
    let fx = |t: f32, x: f32, y: f32, d: &str| (current.read().unwrap())(t, x, y, d);

    std::thread::scope(|s| {
        s.spawn(|| run_loop(&mut devices, &fx, &stop));
        let mut last_key = String::new();
        let mut last_sound: Option<Instant> = None;
        while !stop.load(Ordering::Relaxed) {
            let cfg = config::load();
            if cfg.auto_audio {
                match player::player_active(&cfg.player) {
                    Ok(true) => last_sound = Some(Instant::now()),
                    Ok(false) => {}
                    Err(e) => eprintln!("[-] Audio-Erkennung: {e}"),
                }
            }
            let music = cfg.auto_audio && last_sound.is_some_and(|t| t.elapsed() < Duration::from_secs_f32(cfg.stop_delay));
            let key = format!("{music}|{}|{}|{}|{}", cfg.idle_effect, cfg.idle_color, cfg.idle_speed, cfg.brightness);
            if key != last_key {
                match build(&cfg, music) {
                    Ok(f) => {
                        *current.write().unwrap() = f;
                        println!("-> {}", if music { "Audio" } else { &cfg.idle_effect });
                    }
                    Err(e) => eprintln!("[-] {e}"),
                }
                last_key = key;
            }
            std::thread::sleep(Duration::from_millis(500));
        }
        // Erst die Gerätethreads beenden lassen (sie lesen `stop` selbst), dann ausschalten.
    });
    METRICS.stop();
    for d in devices.iter_mut() {
        let _ = d.close();
    }
    Ok(())
}
