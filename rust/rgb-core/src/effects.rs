//! Effekte (siehe effects.py): `fx(t, x, y, dev)`; x = 0 (Front, links) .. 1 (hinten, rechts), y = 0 (unten) .. 1 (oben).

use crate::metrics::{Metrics, BANDS};
use crate::tetris::{front_fan_ring_sample, FanTetrisGame, TetrisGame};
use crate::Rgb;
use std::f32::consts::PI;
use crate::sync::Mutex;

pub const NAMES: &[&str] = &[
    "static", "gradient", "rainbow", "breathe", "comet", "fire", "aurora",
    "tetris", "tetris_fans", "ambilight", "reactive",
    "cpu", "gpu", "ram", "temp", "system", "audio", "audio_pulse", "audio_vu", "off",
];

pub type Boxed = Box<dyn Fn(f32, f32, f32, &str) -> Rgb + Sync + Send>;

pub fn hsv(h: f32, v: f32, s: f32) -> Rgb {
    let h = h.rem_euclid(1.0);
    let v = v.clamp(0.0, 1.0);
    let i = (h * 6.0).floor();
    let f = h * 6.0 - i;
    let (p, q, t) = (v * (1.0 - s), v * (1.0 - s * f), v * (1.0 - s * (1.0 - f)));
    let (r, g, b) = match i as i32 % 6 {
        0 => (v, t, p),
        1 => (q, v, p),
        2 => (p, v, t),
        3 => (p, q, v),
        4 => (t, p, v),
        _ => (v, p, q),
    };
    ((r * 255.0) as u8, (g * 255.0) as u8, (b * 255.0) as u8)
}

fn mul(c: Rgb, k: f32) -> Rgb {
    let k = k.clamp(0.0, 1.0);
    ((c.0 as f32 * k) as u8, (c.1 as f32 * k) as u8, (c.2 as f32 * k) as u8)
}

/// 0 = blau, 0.5 = gelbgrün, 1 = rot.
fn heat_color(v: f32) -> Rgb {
    hsv(0.6 * (1.0 - v.clamp(0.0, 1.0)), 1.0, 1.0)
}

fn fire_color(h: f32) -> Rgb {
    let h = h.clamp(0.0, 1.0);
    let c = |v: f32| (255.0 * v.clamp(0.0, 1.0)) as u8;
    (c(h * 2.2), c(h * 2.2 - 0.7), c(h * 3.0 - 2.2))
}

/// RAM-Riegel zeigen einen Pegel von unten, alle anderen Geräte die Gesamtfarbe.
fn level(v: f32, dev: &str, y: f32, color: Rgb) -> Rgb {
    if dev == "ram" && y > v {
        mul(color, 0.04)
    } else {
        color
    }
}

pub fn make(name: &str, color: Option<Rgb>, speed: f32, m: &'static Metrics) -> Option<Boxed> {
    make_with_stops(name, color, &[], speed, m)
}

pub fn make_with_stops(name: &str, color: Option<Rgb>, stops: &[Rgb], speed: f32, m: &'static Metrics) -> Option<Boxed> {
    Some(match name {
        "static" => {
            let c = color.unwrap_or((255, 255, 255));
            Box::new(move |_, _, _, _| c)
        }
        "off" => Box::new(|_, _, _, _| (0, 0, 0)),
        "gradient" => {
            let palette: Vec<Rgb> = if stops.len() >= 2 {
                stops.to_vec()
            } else {
                let c1 = color.unwrap_or((0, 229, 255));
                let c2 = ((255 - c1.0).max(40), (c1.2 / 2).max(20), (255 - c1.2).max(80));
                vec![c1, c2]
            };
            Box::new(move |t, x, _, _| {
                let pos = (x - t * speed).rem_euclid(1.0);
                let n = palette.len();
                let scaled = pos * n as f32;
                let i0 = (scaled.floor() as usize) % n;
                let i1 = (i0 + 1) % n;
                let frac = scaled - scaled.floor();
                let a = palette[i0];
                let b = palette[i1];
                let mix = |u: u8, v: u8| ((u as f32) * (1.0 - frac) + (v as f32) * frac).round() as u8;
                (mix(a.0, b.0), mix(a.1, b.1), mix(a.2, b.2))
            })
        }
        "rainbow" => Box::new(move |t, x, _, _| hsv(x - t * speed, 1.0, 1.0)),
        "breathe" => {
            let c = color.unwrap_or((255, 255, 255));
            Box::new(move |t, _, _, _| mul(c, 0.05 + 0.95 * ((t * speed * 2.0 * PI - PI / 2.0).sin() + 1.0) / 2.0))
        }
        "comet" => Box::new(move |t, x, _, _| {
            let (tail, span) = (0.18f32, 1.5f32);
            let p = t * speed * 2.0;
            let head = p % span - 0.15;
            let base = color.unwrap_or_else(|| hsv(0.13 * (p / span).floor(), 1.0, 1.0));
            let d = head - x;
            let k = if d >= 0.0 { (-d / tail).exp() } else { (d / 0.03).exp() };
            mul(base, 0.03 + k)
        }),
        "fire" => Box::new(move |t, x, y, _| {
            let s = t * speed * 4.0;
            let n = 0.5 + 0.25 * (x * 7.0 + s * 3.1).sin() + 0.15 * (x * 13.0 - s * 5.3 + y * 4.0).sin() + 0.1 * (y * 9.0 + s * 7.7 + x * 3.0).sin();
            fire_color(n * (1.15 - 0.6 * y))
        }),
        "aurora" => Box::new(move |t, x, y, _| {
            let s = t * speed;
            let hue = 0.55 + 0.2 * (x * 3.0 + s * 1.5 + y).sin();
            let v = 0.25 + 0.75 * (0.5 + 0.5 * (x * 5.0 - s * 3.0 + y * 2.0).sin());
            hsv(hue, v.powf(1.5), 1.0)
        }),
        "tetris" => {
            let ram_game = Mutex::new(TetrisGame::new());
            Box::new(move |_, x, y, dev| {
                let mut g = ram_game.lock().unwrap();
                g.tick_if_due(speed);
                if dev == "ram" {
                    let col = (((x - 0.62) / (0.78 - 0.62)) * 3.0).round().clamp(0.0, 3.0) as usize;
                    let row = ((1.0 - y) * 9.0).round().clamp(0.0, 9.0) as usize;
                    g.sample(col, row)
                } else {
                    mul(g.active_color(), 0.25)
                }
            })
        }
        "tetris_fans" => {
            let fan_game = Mutex::new(FanTetrisGame::new());
            Box::new(move |_, x, y, dev| {
                let mut g = fan_game.lock().unwrap();
                g.tick_if_due(speed);
                if (dev == "fans" || dev == "fans_front") && x < 0.20 {
                    let fan_from_top = if y > 0.70 { 0 } else if y > 0.30 { 1 } else { 2 };
                    let cy = [0.90f32, 0.50, 0.10][fan_from_top];
                    let dx = (x - 0.04) / 0.03;
                    let dy = (y - cy) / 0.08;
                    let a = dy.atan2(dx).rem_euclid(2.0 * PI);
                    let led_idx = ((a / (2.0 * PI)) * 8.0).round() as usize % 8;
                    front_fan_ring_sample(&g, fan_from_top, led_idx)
                } else {
                    mul(g.active_color(), 0.25)
                }
            })
        }
        "ambilight" => Box::new(move |_, x, y, _| m.screen_sample(x, y)),
        "reactive" => {
            let base = color.unwrap_or((0, 229, 255));
            Box::new(move |t, x, _, _| {
                let p = m.input_pulse();
                let wave = 0.5 + 0.5 * ((x - t * speed) * 2.0 * PI).sin();
                mul(base, (0.06 + 0.94 * p * (0.45 + 0.55 * wave)).clamp(0.0, 1.0))
            })
        }
        "cpu" => Box::new(move |_, _, y, dev| {
            let v = m.cpu().clamp(0.0, 1.0);
            level(v, dev, y, heat_color(v))
        }),
        "gpu" => Box::new(move |_, _, y, dev| {
            let v = m.gpu().clamp(0.0, 1.0);
            level(v, dev, y, heat_color(v))
        }),
        "ram" => Box::new(move |_, _, y, dev| {
            let v = m.ram().clamp(0.0, 1.0);
            level(v, dev, y, heat_color(v))
        }),
        "temp" => Box::new(move |_, _, y, dev| {
            let v = ((m.liquid() - 28.0) / 17.0).clamp(0.0, 1.0); // 28 °C blau .. 45 °C rot
            level(v, dev, y, heat_color(v))
        }),
        // Pumpenkopf/Board = CPU, GPU = GPU-Last, RAM = Auslastung als Pegel, Lüfter = Wassertemperatur
        "system" => Box::new(move |_, _, y, dev| match dev {
            "ram" => level(m.ram(), dev, y, heat_color(m.ram())),
            "gpu" => heat_color(m.gpu()),
            "aio" | "board" => heat_color(m.cpu()),
            _ => heat_color((m.liquid() - 28.0) / 17.0),
        }),
        // Frequenzband je nach x-Position (Bass vorne, Höhen hinten); RAM zeigt den Pegel als Balken
        "audio" => Box::new(move |_, x, y, dev| {
            let b = m.bands();
            if dev == "pad" || dev == "mouse" {
                let top = (0..BANDS).fold(0, |a, i| if b[i] > b[a] { i } else { a });
                let peak = b[..8].iter().cloned().fold(0.0, f32::max);
                return mul(hsv(0.66 - 0.66 * top as f32 / (BANDS - 1) as f32, 1.0, 1.0), 0.03 + 0.97 * peak);
            }
            let v = b[((x * BANDS as f32) as usize).min(BANDS - 1)];
            let color = hsv(0.66 - 0.66 * x, 1.0, 1.0);
            if dev == "ram" {
                return if y <= v { color } else { mul(color, 0.03) };
            }
            mul(color, 0.04 + 0.96 * v)
        }),
        "audio_pulse" => {
            let base = color;
            Box::new(move |_, x, _, _| {
                let b = m.bands();
                let bass = b[..4].iter().sum::<f32>() / 4.0;
                let col = base.unwrap_or_else(|| hsv(0.62 - 0.55 * bass + x * 0.12, 1.0, 1.0));
                mul(col, 0.04 + 0.96 * bass.clamp(0.0, 1.0))
            })
        }
        "audio_vu" => Box::new(move |_, _, y, _| {
            let b = m.bands();
            let avg = (b.iter().sum::<f32>() / BANDS as f32).clamp(0.0, 1.0);
            let col = heat_color(y);
            if y <= avg { col } else { mul(col, 0.03) }
        }),
        _ => return None,
    })
}

/// Welche Metrik-Quellen ein Effekt braucht.
pub fn needs(name: &str) -> &'static [&'static str] {
    match name {
        "cpu" | "ram" => &["sys"],
        "gpu" => &["gpu"],
        "system" => &["sys", "gpu"],
        "audio" | "audio_pulse" | "audio_vu" => &["audio"],
        "ambilight" => &["screen"],
        "reactive" => &["input"],
        _ => &[],
    }
}
