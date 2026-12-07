use crate::engine::Engine;
use crate::logger;
use crate::state::{map_pos_to_screen, node_effect_pos, EffectConfig};
use rgb_core::effects::{self, Boxed};
use rgb_core::metrics::METRICS;
use rgb_core::{parse_color, scale, Rgb};
use serde::Serialize;
use std::collections::{BTreeMap, HashMap};
use std::io::Write;
use std::net::{TcpStream, UdpSocket};
use std::sync::atomic::Ordering;
use std::sync::Arc;
use std::time::{Duration, Instant};

#[derive(Serialize, Clone)]
pub struct HaLightInfo {
    pub entity_id: String,
    pub name: String,
    pub state: String,
}

pub fn discover_ha_lights(base_url: &str, token: &str) -> Result<Vec<HaLightInfo>, String> {
    let base = base_url.trim().trim_end_matches('/');
    if !base.starts_with("http://") && !base.starts_with("https://") {
        return Err("Home Assistant URL muss mit http:// oder https:// beginnen".into());
    }
    let url = format!("{base}/api/states");
    if token.trim().is_empty() {
        return Err("Home Assistant Token fehlt".into());
    }
    let resp = ureq::get(&url)
        .timeout(Duration::from_secs(4))
        .set("Authorization", &format!("Bearer {}", token.trim()))
        .call()
        .map_err(|e| format!("HA-Verbindung fehlgeschlagen: {e}"))?;
    let val: serde_json::Value = resp.into_json().map_err(|e| e.to_string())?;
    let arr = val.as_array().ok_or_else(|| "Unerwartete HA-Antwort".to_string())?;
    let mut out = Vec::new();
    for item in arr {
        let Some(eid) = item.get("entity_id").and_then(|v| v.as_str()) else { continue };
        if !eid.starts_with("light.") {
            continue;
        }
        let attrs = item.get("attributes");
        let name = attrs
            .and_then(|a| a.get("friendly_name"))
            .and_then(|v| v.as_str())
            .unwrap_or(eid)
            .to_string();
        let state = item.get("state").and_then(|v| v.as_str()).unwrap_or("unknown").to_string();
        out.push(HaLightInfo {
            entity_id: eid.to_string(),
            name,
            state,
        });
    }
    out.sort_by(|a, b| a.name.cmp(&b.name));
    Ok(out)
}

fn send_ha_rgb(base_url: &str, token: &str, entity_id: &str, rgb: Rgb) -> Result<(), String> {
    let base = base_url.trim().trim_end_matches('/');
    if !base.starts_with("http://") && !base.starts_with("https://") {
        return Err("Ungültige HA-URL".into());
    }
    let max_c = rgb.0.max(rgb.1).max(rgb.2);
    if max_c < 4 {
        let url = format!("{base}/api/services/light/turn_off");
        ureq::post(&url)
            .timeout(Duration::from_secs(2))
            .set("Authorization", &format!("Bearer {}", token.trim()))
            .send_json(serde_json::json!({ "entity_id": entity_id }))
            .map_err(|e| e.to_string())?;
    } else {
        let url = format!("{base}/api/services/light/turn_on");
        ureq::post(&url)
            .timeout(Duration::from_secs(2))
            .set("Authorization", &format!("Bearer {}", token.trim()))
            .send_json(serde_json::json!({
                "entity_id": entity_id,
                "rgb_color": [rgb.0, rgb.1, rgb.2],
                "brightness": max_c,
                "transition": 0.25
            }))
            .map_err(|e| e.to_string())?;
    }
    Ok(())
}

fn send_yeelight_tcp(pool: &mut HashMap<String, TcpStream>, ip: &str, rgb: Rgb) -> Result<(), String> {
    let ip = ip.trim();
    if ip.is_empty() {
        return Ok(());
    }
    if !pool.contains_key(ip) {
        let addr = if ip.contains(':') { ip.to_string() } else { format!("{ip}:55443") };
        let sock_addr: std::net::SocketAddr = addr
            .parse()
            .or_else(|_| {
                use std::net::ToSocketAddrs;
                addr.to_socket_addrs()
                    .map_err(|e| format!("Ungültige Adresse '{ip}': {e}"))?
                    .next()
                    .ok_or_else(|| format!("Adresse '{ip}' nicht auflösbar"))
            })?;
        let s = TcpStream::connect_timeout(&sock_addr, Duration::from_millis(500))
            .map_err(|e| format!("Yeelight {ip}: {e}"))?;
        let _ = s.set_write_timeout(Some(Duration::from_millis(400)));
        let _ = s.set_read_timeout(Some(Duration::from_millis(400)));
        pool.insert(ip.to_string(), s);
    }

    let max_c = rgb.0.max(rgb.1).max(rgb.2);
    let cmd = if max_c < 4 {
        "{\"id\":1,\"method\":\"set_power\",\"params\":[\"off\",\"smooth\",200]}\r\n".to_string()
    } else {
        let val = ((rgb.0 as u32) << 16) | ((rgb.1 as u32) << 8) | (rgb.2 as u32);
        let br = ((max_c as u16 * 100) / 255).max(1);
        format!(
            "{{\"id\":1,\"method\":\"set_power\",\"params\":[\"on\",\"smooth\",120]}}\r\n\
             {{\"id\":2,\"method\":\"set_rgb\",\"params\":[{val},\"smooth\",150]}}\r\n\
             {{\"id\":3,\"method\":\"set_bright\",\"params\":[{br},\"smooth\",150]}}\r\n"
        )
    };

    if let Some(stream) = pool.get_mut(ip) {
        if stream.write_all(cmd.as_bytes()).is_err() {
            pool.remove(ip);
            return Err(format!("Yeelight {ip}: Verbindung verloren"));
        }
    }
    Ok(())
}

fn send_wled_ddp(sock: &UdpSocket, host: &str, colors: &[Rgb]) {
    let addr = if host.contains(':') { host.to_string() } else { format!("{host}:4048") };
    let mut pkt = Vec::with_capacity(10 + colors.len() * 3);
    let data_len = (colors.len() * 3) as u16;
    pkt.extend_from_slice(&[
        0x41, // version 1 + push
        0x00, 0x00, 0x01, // data type RGB, id 1
        0x00, 0x00, 0x00, 0x00, // offset 0
        (data_len >> 8) as u8,
        (data_len & 0xFF) as u8,
    ]);
    for &c in colors {
        pkt.extend_from_slice(&[c.0, c.1, c.2]);
    }
    let _ = sock.send_to(&pkt, addr);
}

fn rgb_diff(a: Rgb, b: Rgb) -> u16 {
    a.0.abs_diff(b.0) as u16 + a.1.abs_diff(b.1) as u16 + a.2.abs_diff(b.2) as u16
}

fn apply_direction(x: f32, y: f32, dir: &str) -> (f32, f32) {
    match dir {
        "backward" => (1.0 - x, y),
        "vertical" => (y, x),
        _ => (x, y),
    }
}

pub fn start_worker(eng: Arc<Engine>) {
    std::thread::Builder::new()
        .name("rgb-smarthome".into())
        .spawn(move || {
            let mut fx_cache: HashMap<String, Option<Boxed>> = HashMap::new();
            let mut last_ha_sent: HashMap<String, Rgb> = HashMap::new();
            let mut last_yee_sent: HashMap<String, Rgb> = HashMap::new();
            let mut yee_pool: HashMap<String, TcpStream> = HashMap::new();
            let mut fail_cooldown: HashMap<String, Instant> = HashMap::new();
            let mut last_slow_sync = Instant::now() - Duration::from_secs(5);
            let udp = UdpSocket::bind("0.0.0.0:0").ok();
            let t0 = Instant::now();

            while !eng.stop.load(Ordering::Relaxed) {
                let (_sh_on, stealth, audio_on, cfg, global_eff, groups_eff, audio_mode, audio_excl, screen_box) = {
                    let st = eng.store.read().unwrap();
                    let p = st.active();
                    let mut sh = st.smarthome.clone();
                    if !st.modules.smarthome {
                        sh.ha_entities.clear();
                        sh.yeelights.clear();
                        sh.wleds.clear();
                    }
                    if !st.modules.openrgb_bridge {
                        sh.openrgb_nodes.clear();
                    }
                    (
                        st.modules.smarthome,
                        eng.stealth_active.load(Ordering::Relaxed),
                        eng.audio_active.load(Ordering::Relaxed),
                        sh,
                        p.global.clone(),
                        p.groups.clone(),
                        p.audio_mode.clone(),
                        p.audio_excluded_groups.clone(),
                        st.screen_box,
                    )
                };

                if cfg.ha_entities.is_empty() && cfg.yeelights.is_empty() && cfg.wleds.is_empty() && cfg.openrgb_nodes.is_empty() {
                    yee_pool.clear();
                    if let Ok(mut f) = eng.openrgb_frames.lock() {
                        f.clear();
                    }
                    if let Ok(mut rp) = eng.room_preview.lock() {
                        rp.retain(|k, _| k.starts_with("nanoleaf:"));
                    }
                    std::thread::sleep(Duration::from_millis(350));
                    continue;
                }
                yee_pool.retain(|ip, _| cfg.yeelights.iter().any(|y| y.enabled && y.ip.trim() == ip));

                let resolve_eff = |grp: &str| -> EffectConfig {
                    let mut eff = if !grp.is_empty() {
                        groups_eff.get(grp).cloned().unwrap_or_else(|| global_eff.clone())
                    } else {
                        global_eff.clone()
                    };
                    let group_audio_ok = grp.is_empty() || !audio_excl.iter().any(|g| g == grp);
                    if audio_on && group_audio_ok {
                        eff.effect = audio_mode.clone();
                        eff.brightness = global_eff.brightness;
                    }
                    eff
                };

                let t = t0.elapsed().as_secs_f32();
                let mut sample = |pos: [f32; 2], grp: &str, dev_br: u8| -> Rgb {
                    if stealth {
                        return (0, 0, 0);
                    }
                    let eff_cfg = resolve_eff(grp);
                    let key = format!("{}|{}|{}|{}", eff_cfg.effect, eff_cfg.color, eff_cfg.speed, eff_cfg.gradient_stops.join(","));
                    if !fx_cache.contains_key(&key) {
                        if fx_cache.len() > 24 {
                            fx_cache.clear();
                        }
                        let color = if eff_cfg.color.is_empty() { None } else { parse_color(&eff_cfg.color).ok() };
                        let stops: Vec<Rgb> = eff_cfg.gradient_stops.iter().filter_map(|s| parse_color(s).ok()).collect();
                        fx_cache.insert(key.clone(), effects::make_with_stops(&eff_cfg.effect, color, &stops, eff_cfg.speed, &METRICS));
                    }
                    if let Some(Some(fx)) = fx_cache.get(&key) {
                        let (x0, y0) = if eff_cfg.effect == "ambilight" {
                            map_pos_to_screen(pos, screen_box)
                        } else {
                            (pos[0].clamp(0.0, 1.0), (1.0 - pos[1]).clamp(0.0, 1.0))
                        };
                        let (rx, ry) = apply_direction(x0, y0, &eff_cfg.direction);
                        let c = fx(t, rx, ry, "room");
                        let combined_br = ((eff_cfg.brightness as u16 * dev_br as u16) / 255) as u8;
                        scale(c, combined_br)
                    } else {
                        (0, 0, 0)
                    }
                };
                let _ = &BTreeMap::<String, EffectConfig>::new;

                let mut preview_updates: HashMap<String, Vec<[u8; 3]>> = HashMap::new();

                for ent in &cfg.ha_entities {
                    let eid = ent.entity_id.trim();
                    if eid.is_empty() {
                        continue;
                    }
                    let c = if ent.enabled {
                        sample(node_effect_pos(&ent.anchor, ent.sample_pos, screen_box), &ent.group, ent.brightness)
                    } else {
                        (0, 0, 0)
                    };
                    preview_updates.insert(format!("ha:{eid}"), vec![[c.0, c.1, c.2]]);
                }

                for y in &cfg.yeelights {
                    let ip = y.ip.trim();
                    if ip.is_empty() {
                        continue;
                    }
                    let c = if y.enabled {
                        sample(node_effect_pos(&y.anchor, y.sample_pos, screen_box), &y.group, y.brightness)
                    } else {
                        (0, 0, 0)
                    };
                    preview_updates.insert(format!("yeelight:{ip}"), vec![[c.0, c.1, c.2]]);
                }

                // WLED DDP UDP läuft mit ~25 Hz für flüssige Raum-Animationen
                for w in &cfg.wleds {
                    let host = w.host.trim();
                    if host.is_empty() {
                        continue;
                    }
                    let n = w.led_count.clamp(1, 300);
                    let mut cols = Vec::with_capacity(n);
                    if w.enabled {
                        let base = node_effect_pos(&w.anchor, w.sample_pos, screen_box);
                        for i in 0..n {
                            let x = (base[0] + ((i as f32 / n.max(1) as f32) - 0.5) * 0.4).clamp(0.0, 1.0);
                            cols.push(sample([x, base[1]], &w.group, w.brightness));
                        }
                        if let Some(ref sock) = udp {
                            send_wled_ddp(sock, host, &cols);
                        }
                    } else {
                        cols.push((0, 0, 0));
                    }
                    let preview_len = cols.len().min(16);
                    let mut pcols = Vec::with_capacity(preview_len);
                    for pi in 0..preview_len {
                        let idx = if preview_len <= 1 {
                            0
                        } else {
                            (pi * (cols.len() - 1)) / (preview_len - 1)
                        };
                        let c = cols[idx];
                        pcols.push([c.0, c.1, c.2]);
                    }
                    preview_updates.insert(format!("wled:{host}"), pcols);
                }

                // OpenRGB-Geräte: ein Farbverlauf entlang des Geräts um den Sample-Punkt, Versand übernimmt der OpenRGB-Worker
                let mut openrgb_out: HashMap<String, Vec<Rgb>> = HashMap::new();
                for o in &cfg.openrgb_nodes {
                    if o.key.is_empty() {
                        continue;
                    }
                    let n = o.led_count.clamp(1, 512);
                    let cols: Vec<Rgb> = if o.enabled {
                        let base = node_effect_pos(&o.anchor, o.sample_pos, screen_box);
                        (0..n)
                            .map(|i| {
                                let x = (base[0] + ((i as f32 / n as f32) - 0.5) * 0.3).clamp(0.0, 1.0);
                                sample([x, base[1]], &o.group, o.brightness)
                            })
                            .collect()
                    } else {
                        vec![(0, 0, 0); n]
                    };
                    let preview_len = cols.len().min(16);
                    let pcols: Vec<[u8; 3]> = (0..preview_len)
                        .map(|pi| {
                            let c = cols[if preview_len <= 1 { 0 } else { (pi * (cols.len() - 1)) / (preview_len - 1) }];
                            [c.0, c.1, c.2]
                        })
                        .collect();
                    preview_updates.insert(format!("openrgb:{}", o.key), pcols);
                    openrgb_out.insert(o.key.clone(), cols);
                }
                if let Ok(mut f) = eng.openrgb_frames.lock() {
                    *f = openrgb_out;
                }

                if let Ok(mut rp) = eng.room_preview.lock() {
                    rp.retain(|k, _| k.starts_with("nanoleaf:"));
                    rp.extend(preview_updates);
                }

                // HA + Yeelight TCP gedrosselt nach sync_interval_ms + Änderungs-Schwelle
                let interval = Duration::from_millis(cfg.sync_interval_ms.clamp(150, 5000));
                if last_slow_sync.elapsed() >= interval {
                    last_slow_sync = Instant::now();

                    if !cfg.ha_token.trim().is_empty() {
                        for ent in &cfg.ha_entities {
                            if !ent.enabled || ent.entity_id.trim().is_empty() {
                                continue;
                            }
                            let ck = format!("ha:{}", ent.entity_id);
                            if fail_cooldown.get(&ck).is_some_and(|t| t.elapsed() < Duration::from_secs(10)) {
                                continue;
                            }
                            let c = sample(node_effect_pos(&ent.anchor, ent.sample_pos, screen_box), &ent.group, ent.brightness);
                            let prev = last_ha_sent.get(&ent.entity_id).copied();
                            if prev.is_none_or(|p| rgb_diff(p, c) >= 12 || ((c == (0, 0, 0)) != (p == (0, 0, 0)))) {
                                match send_ha_rgb(&cfg.ha_url, &cfg.ha_token, &ent.entity_id, c) {
                                    Ok(()) => {
                                        fail_cooldown.remove(&ck);
                                        last_ha_sent.insert(ent.entity_id.clone(), c);
                                    }
                                    Err(e) => {
                                        fail_cooldown.insert(ck, Instant::now());
                                        logger::warn(&format!("Home Assistant ({}): {e}", ent.entity_id));
                                    }
                                }
                            }
                        }
                    }

                    for y in &cfg.yeelights {
                        if !y.enabled || y.ip.trim().is_empty() {
                            continue;
                        }
                        let ck = format!("yee:{}", y.ip);
                        if fail_cooldown.get(&ck).is_some_and(|t| t.elapsed() < Duration::from_secs(10)) {
                            continue;
                        }
                        let c = sample(node_effect_pos(&y.anchor, y.sample_pos, screen_box), &y.group, y.brightness);
                        let prev = last_yee_sent.get(&y.ip).copied();
                        if prev.is_none_or(|p| rgb_diff(p, c) >= 10 || ((c == (0, 0, 0)) != (p == (0, 0, 0)))) {
                            match send_yeelight_tcp(&mut yee_pool, &y.ip, c) {
                                Ok(()) => {
                                    fail_cooldown.remove(&ck);
                                    last_yee_sent.insert(y.ip.clone(), c);
                                }
                                Err(e) => {
                                    fail_cooldown.insert(ck, Instant::now());
                                    logger::warn(&e);
                                }
                            }
                        }
                    }
                }

                std::thread::sleep(Duration::from_millis(40));
            }
        })
        .ok();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn apply_direction_transforms_coordinates() {
        assert_eq!(apply_direction(0.2, 0.8, "forward"), (0.2, 0.8));
        assert!((apply_direction(0.2, 0.8, "backward").0 - 0.8).abs() < 1e-6);
        assert_eq!(apply_direction(0.2, 0.8, "vertical"), (0.8, 0.2));
    }
}
