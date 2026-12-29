//! Farbberechnung der Gerätekacheln, gemeinsam für alle Hardware-Worker.
//!
//! Alles, was nur von den Einstellungen abhängt, steckt in [`Segment`] und wird erst neu aufgebaut,
//! wenn sich Einstellungen oder Gerätelayout ändern, nicht für jedes Bild.

use super::{blend_rgb, calibrate_rgb, effect_xy, lerp_rgb};
use crate::state::{device_anchor, device_effect_pos, DeviceConfig, EffectConfig, HardwareCardSpec, ProfileStore};
use rgb_core::effects::{self, Boxed};
use rgb_core::metrics::METRICS;
use rgb_core::{parse_color, scale, Rgb};
use std::collections::HashMap;
use std::rc::Rc;

type Effect = Rc<Option<Boxed>>;

pub struct Segment {
    pub spec: HardwareCardSpec,
    /// Ändert sich dieser Schlüssel, wird weich übergeblendet
    pub transition_key: String,
    local: Vec<[f32; 2]>,
    dev: DeviceConfig,
    effect: String,
    direction: String,
    fx: Effect,
    overlay: Option<Overlay>,
    overrides: HashMap<usize, Rgb>,
    brightness: u8,
    canvas_pos: [f32; 2],
    screen_box: Option<[f32; 4]>,
}

struct Overlay {
    effect: String,
    direction: String,
    blend_mode: String,
    opacity: f32,
    fx: Effect,
}

/// Was sich von Bild zu Bild ändert.
pub struct Frame {
    pub t: f32,
    pub stealth: bool,
    pub flash: Option<(String, usize)>,
    pub external: Option<Rgb>,
    pub notify: Option<(Rgb, f32)>,
    /// Stärke des roten Pulsierens bei zu hoher Temperatur
    pub warning: Option<f32>,
}

/// Baut Segmente auf und behält Effekte, deren Einstellungen gleich geblieben sind (mit ihrem Zustand).
#[derive(Default)]
pub struct Planner {
    fx: HashMap<String, (String, Effect)>,
    overlay_fx: HashMap<String, (String, Effect)>,
}

fn cached(cache: &mut HashMap<String, (String, Effect)>, id: &str, key: String, make: impl FnOnce() -> Option<Boxed>) -> Effect {
    match cache.get(id) {
        Some((known, fx)) if *known == key => fx.clone(),
        _ => {
            let fx = Rc::new(make());
            cache.insert(id.to_string(), (key, fx.clone()));
            fx
        }
    }
}

fn color_of(hex: &str) -> Option<Rgb> {
    if hex.is_empty() {
        None
    } else {
        parse_color(hex).ok()
    }
}

impl Planner {
    pub fn segment(&mut self, st: &ProfileStore, spec: HardwareCardSpec, local: Vec<[f32; 2]>, audio_on: bool, stealth: bool) -> Segment {
        let prof = st.active();
        let dev = prof.devices.get(&spec.id).cloned().unwrap_or_default();
        let mut eff: EffectConfig = if let Some(ov) = &dev.override_effect {
            ov.clone()
        } else if !dev.group.is_empty() {
            prof.groups.get(&dev.group).cloned().unwrap_or_else(|| prof.global.clone())
        } else {
            prof.global.clone()
        };
        let group_audio_ok = dev.group.is_empty() || !prof.audio_excluded_groups.contains(&dev.group);
        if audio_on && dev.enabled && group_audio_ok {
            eff.effect = prof.audio_mode.clone();
            eff.brightness = prof.global.brightness;
            eff.overlay = None;
        }

        let key = format!("{}|{}|{}|{}", eff.effect, eff.color, eff.speed, eff.gradient_stops.join(","));
        let fx = cached(&mut self.fx, &spec.id, key, || {
            let stops: Vec<Rgb> = eff.gradient_stops.iter().filter_map(|s| parse_color(s).ok()).collect();
            effects::make_with_stops(&eff.effect, color_of(&eff.color), &stops, eff.speed, &METRICS)
        });
        let overlay = eff.overlay.as_ref().filter(|o| o.enabled).map(|o| {
            let key = format!("{}|{}|{}", o.effect, o.color, o.speed);
            Overlay {
                effect: o.effect.clone(),
                direction: o.direction.clone(),
                blend_mode: o.blend_mode.clone(),
                opacity: o.opacity,
                fx: cached(&mut self.overlay_fx, &spec.id, key, || effects::make(&o.effect, color_of(&o.color), o.speed, &METRICS)),
            }
        });

        let canvas_pos = device_effect_pos(
            device_anchor(&dev, &spec.id, &spec.hw_id),
            dev.canvas_pos.unwrap_or(spec.default_pos),
            st.screen_box,
        );
        Segment {
            transition_key: format!("{}|{audio_on}|{stealth}|{}|{}", prof.name, eff.effect, dev.enabled),
            brightness: ((eff.brightness as u16 * dev.brightness as u16) / 255) as u8,
            overrides: dev.led_overrides.iter().map(|(i, hex)| (*i, parse_color(hex).unwrap_or((0, 0, 0)))).collect(),
            effect: eff.effect,
            direction: eff.direction,
            screen_box: st.screen_box,
            canvas_pos,
            fx,
            overlay,
            local,
            dev,
            spec,
        }
    }
}

fn directed(x: f32, y: f32, direction: &str) -> (f32, f32) {
    match direction {
        "backward" => (1.0 - x, y),
        "vertical" => (y, x),
        _ => (x, y),
    }
}

impl Segment {
    /// Farbe einer LED dieser Kachel. `hw_pos` ist ihre Position im Gerät (für die Tetris-Effekte).
    pub fn color(&self, led: usize, hw_id: &str, hw_pos: Option<(f32, f32)>, f: &Frame) -> Rgb {
        let rgb = if f.flash.as_ref().is_some_and(|(id, i)| *id == self.spec.id && *i == led) {
            (255, 255, 255)
        } else if f.stealth || !self.dev.enabled {
            (0, 0, 0)
        } else if let Some(c) = f.external {
            scale(c, self.brightness)
        } else if let Some(&c) = self.overrides.get(&led) {
            scale(c, self.brightness)
        } else if let Some(fx) = self.fx.as_ref() {
            let tetris = (self.effect == "tetris" && hw_id == "ram") || (self.effect == "tetris_fans" && hw_id == "fans");
            let exact = hw_pos.filter(|_| tetris);
            // Position im Raum (Canvas), daraus die Effekt-Koordinaten
            let loc = self.local.get(led).copied().unwrap_or([0.5, 0.5]);
            let canvas = [
                (self.canvas_pos[0] + (loc[0] - 0.5) * self.spec.canvas_span[0]).clamp(0.0, 1.0),
                (self.canvas_pos[1] + (loc[1] - 0.5) * self.spec.canvas_span[1]).clamp(0.0, 1.0),
            ];
            let (x, y) = exact.unwrap_or_else(|| effect_xy(&self.effect, canvas, self.screen_box));
            let (rx, ry) = if exact.is_some() { (x, y) } else { directed(x, y, &self.direction) };
            let mut c = fx(f.t, rx, ry, hw_id);
            if let Some((ov, over)) = self.overlay.as_ref().and_then(|o| Some((o, o.fx.as_ref().as_ref()?))) {
                let (x, y) = if exact.is_some() { (x, y) } else { effect_xy(&ov.effect, canvas, self.screen_box) };
                let (ox, oy) = directed(x, y, &ov.direction);
                c = blend_rgb(c, over(f.t, ox, oy, hw_id), &ov.blend_mode, ov.opacity);
            }
            scale(c, self.brightness)
        } else {
            (0, 0, 0)
        };
        let mut out = calibrate_rgb(rgb, self.dev.gamma, self.dev.white_balance);
        if let Some(strength) = f.warning {
            out = lerp_rgb(out, (255, 24, 16), strength);
        }
        if let Some((color, strength)) = f.notify {
            out = lerp_rgb(out, color, strength);
        }
        out
    }
}
