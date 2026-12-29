//! Gemeinsamer Hotplug-Worker für Geräte mit eigener Kachel: Controller, Maus und Makropad.

use super::render::{Frame, Planner, Segment};
use super::{lerp_rgb, macropad_layout_for, run_device_test, Engine, CROSSFADE_MS};
use crate::logger;
use crate::send_filter::SendFilter;
use crate::state::HardwareCardSpec;
use rgb_core::{Device, Rgb};
use std::sync::atomic::Ordering;
use std::sync::Arc;
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

pub struct SingleDevice {
    pub id: &'static str,
    pub slot: usize,
    pub spec: HardwareCardSpec,
    pub rate: f32,
    /// Abstand der Suche, solange das Gerät fehlt
    pub probe_every: Duration,
    /// Mindestabstand zwischen zwei Farbänderungen
    pub min_gap: Duration,
    pub missing: &'static str,
    pub open: fn() -> anyhow::Result<Box<dyn Device>>,
}

fn layout(id: &str, dev: Option<&dyn Device>) -> Vec<[f32; 2]> {
    match dev {
        Some(d) if id == "macropad" => macropad_layout_for(d),
        _ if id == "macropad" => super::local_layout("macropad", 12),
        _ => vec![[0.5, 0.5]],
    }
}

fn set_preview(eng: &Engine, slot: usize, colors: &[Rgb]) {
    if let Ok(mut slots) = eng.preview_slots.lock() {
        if let Some(s) = slots.get_mut(slot) {
            *s = colors.iter().flat_map(|c| [c.0, c.1, c.2]).collect();
        }
    }
}

pub fn spawn(eng: Arc<Engine>, cfg: SingleDevice, initial: Option<Box<dyn Device>>, t0: Instant) -> std::io::Result<JoinHandle<()>> {
    std::thread::Builder::new().name(format!("rgb-{}", cfg.id)).spawn(move || run(&eng, cfg, initial, t0))
}

fn run(eng: &Engine, cfg: SingleDevice, initial: Option<Box<dyn Device>>, t0: Instant) {
    let id = cfg.id;
    let mut dev = initial;
    let mut leds = dev.as_ref().map(|d| d.led_count()).unwrap_or(if id == "macropad" { 12 } else { 1 });
    let mut local = layout(id, dev.as_deref());
    let mut last_probe = Instant::now() - Duration::from_secs(5);
    let mut planner = Planner::default();
    let mut segment: Option<(Segment, (u64, bool, bool))> = None;
    let mut transition_key = String::new();
    let mut prev: Vec<Rgb> = vec![(0, 0, 0); leds];
    let mut fade_from: Option<(Instant, Vec<Rgb>)> = None;
    let mut sent = SendFilter::default();
    let period = Duration::from_secs_f32(1.0 / cfg.rate);
    let mut seen_hw_seq = eng.hw_apply_seq.load(Ordering::Relaxed);
    let mut seen_probe_seq = eng.probe_seq.load(Ordering::Relaxed);

    while !eng.stop.load(Ordering::Relaxed) {
        let frame_start = Instant::now();
        let req_probe = eng.probe_seq.load(Ordering::Relaxed);
        let force_probe = req_probe != seen_probe_seq;
        seen_probe_seq = req_probe;

        if dev.is_none() {
            let req_seq = eng.hw_apply_seq.load(Ordering::Relaxed);
            if req_seq != seen_hw_seq {
                seen_hw_seq = req_seq;
                eng.record_hw_apply(req_seq, id, Err(anyhow::anyhow!(cfg.missing)));
            }
            if force_probe || last_probe.elapsed() >= cfg.probe_every {
                last_probe = Instant::now();
                match (cfg.open)() {
                    Ok(mut d) => {
                        leds = d.led_count();
                        if d.show_colors(&vec![(0, 0, 0); leds]).is_ok() {
                            local = layout(id, Some(d.as_ref()));
                            segment = None;
                            prev = vec![(0, 0, 0); leds];
                            fade_from = None;
                            sent.reset();
                            eng.sync_device_meta(id, cfg.slot, d.as_ref());
                            dev = Some(d);
                            eng.set_hw_connected(id, true);
                        }
                    }
                    Err(e) => {
                        if force_probe {
                            eng.set_hw_error(id, e.to_string());
                        }
                    }
                }
            }
        }
        if force_probe {
            eng.record_probe_done(req_probe, id);
        }
        let Some(d) = dev.as_mut() else {
            std::thread::sleep(Duration::from_millis(120));
            continue;
        };

        if let Some(t_seq) = eng.take_test_request(id) {
            let res = run_device_test(d.as_mut(), eng, cfg.slot);
            eng.record_test_result(id, t_seq, res);
            sent.reset();
        }

        let req_seq = eng.hw_apply_seq.load(Ordering::Relaxed);
        if req_seq != seen_hw_seq {
            seen_hw_seq = req_seq;
            let hw_cfg = eng.store.read().unwrap().hardware.resolve(id).to_core();
            let res = d.apply_hardware(&hw_cfg, true);
            eng.record_hw_apply(req_seq, id, res);
            sent.reset();
        }

        let audio_on = eng.audio_active.load(Ordering::Relaxed);
        let stealth = eng.stealth_active.load(Ordering::Relaxed);
        let inputs = (eng.store.version(), audio_on, stealth);
        if segment.as_ref().is_none_or(|(_, used)| *used != inputs) {
            let st = eng.store.read().unwrap();
            let built = planner.segment(&st, cfg.spec.clone(), local.clone(), audio_on, stealth);
            if !transition_key.is_empty() && transition_key != built.transition_key {
                fade_from = Some((Instant::now(), prev.clone()));
            }
            transition_key.clone_from(&built.transition_key);
            segment = Some((built, inputs));
        }
        let Some((seg, _)) = segment.as_ref() else { continue };

        let frame = Frame {
            t: t0.elapsed().as_secs_f32(),
            stealth,
            flash: eng.active_flash(),
            external: eng.active_external(),
            notify: eng.active_notify(),
            warning: None,
        };
        let mut colors: Vec<Rgb> = (0..leds).map(|i| seg.color(i, id, None, &frame)).collect();
        if let Some((started, ref from)) = fade_from {
            let frac = started.elapsed().as_secs_f32() / (CROSSFADE_MS as f32 / 1000.0);
            if frac < 1.0 && from.len() == colors.len() {
                for (c, old) in colors.iter_mut().zip(from) {
                    *c = lerp_rgb(*old, *c, frac);
                }
            } else {
                fade_from = None;
            }
        }
        prev.clone_from(&colors);
        set_preview(eng, cfg.slot, &colors);

        if sent.due(&colors, cfg.min_gap) {
            if let Err(e) = d.show_colors(&colors) {
                logger::warn(&format!("{id}: {e}"));
                dev = None;
                eng.set_hw_connected(id, false);
                last_probe = Instant::now();
                set_preview(eng, cfg.slot, &vec![(0, 0, 0); leds]);
            }
        }

        std::thread::sleep(period.saturating_sub(frame_start.elapsed()));
    }

    if let Some(mut d) = dev {
        let (apply_on_exit, hw_cfg) = {
            let st = eng.store.read().unwrap();
            (st.hardware.apply_on_exit, st.hardware.resolve(id).to_core())
        };
        if apply_on_exit {
            let _ = d.apply_hardware(&hw_cfg, false);
        } else {
            let _ = d.close();
        }
    }
}
