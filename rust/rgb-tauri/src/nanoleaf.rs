use crate::engine::Engine;
use crate::logger;
use crate::send_filter::SendFilter;
use crate::state::{map_pos_to_screen, node_effect_pos, NanoleafDeviceConfig, NanoleafPanel};
use rgb_core::effects::{self, Boxed};
use rgb_core::metrics::METRICS;
use rgb_core::{parse_color, scale, Rgb};
use std::collections::HashMap;
use std::net::UdpSocket;
use std::sync::atomic::Ordering;
use std::sync::Arc;
use std::time::{Duration, Instant};

fn clean_host(ip: &str) -> Result<String, String> {
    let ip = ip.trim();
    if ip.is_empty() || ip.contains(['/', '\\', '@', '?', '#', ' ']) {
        return Err("Ungültige Nanoleaf IP/Host-Angabe".into());
    }
    Ok(ip.to_string())
}

pub fn pair_device(ip: &str) -> Result<String, String> {
    let ip = clean_host(ip)?;
    let url = format!("http://{ip}:16021/api/v1/new");
    let resp = ureq::post(&url)
        .timeout(Duration::from_secs(4))
        .call()
        .map_err(|e| format!("Nanoleaf-Pairing fehlgeschlagen (Power-Button 5-7s gedrückt halten!): {e}"))?;
    let val: serde_json::Value = resp.into_json().map_err(|e| e.to_string())?;
    val.get("auth_token")
        .and_then(|v| v.as_str())
        .map(str::to_owned)
        .ok_or_else(|| "Kein auth_token in Nanoleaf-Antwort".into())
}

pub fn fetch_layout(ip: &str, token: &str) -> Result<(String, Vec<NanoleafPanel>), String> {
    let ip = clean_host(ip)?;
    let token = token.trim();
    if token.is_empty() || token.contains(['/', '\\', '?', '#', ' ']) {
        return Err("Ungültiges Nanoleaf-Token".into());
    }
    let url = format!("http://{ip}:16021/api/v1/{token}/");
    let resp = ureq::get(&url)
        .timeout(Duration::from_secs(4))
        .call()
        .map_err(|e| format!("Nanoleaf-Layout konnte nicht geladen werden: {e}"))?;
    let val: serde_json::Value = resp.into_json().map_err(|e| e.to_string())?;
    let name = val
        .get("name")
        .and_then(|v| v.as_str())
        .unwrap_or("Nanoleaf")
        .to_string();

    let pos_arr = val
        .pointer("/panelLayout/layout/positionData")
        .and_then(|v| v.as_array())
        .ok_or_else(|| "Keine positionData im Nanoleaf-Layout".to_string())?;

    let mut raw: Vec<(u16, f32, f32, u16)> = Vec::new();
    for item in pos_arr {
        let pid = item.get("panelId").and_then(|v| v.as_u64()).unwrap_or(0) as u16;
        let shape = item.get("shapeType").and_then(|v| v.as_u64()).unwrap_or(0) as u16;
        // shapeType 1 = Control Square/Rhythm Controller ohne eigene LED
        if pid == 0 || shape == 1 {
            continue;
        }
        let x = item.get("x").and_then(|v| v.as_f64()).unwrap_or(0.0) as f32;
        let y = item.get("y").and_then(|v| v.as_f64()).unwrap_or(0.0) as f32;
        raw.push((pid, x, y, shape));
    }
    if raw.is_empty() {
        return Err("Keine leuchtenden Nanoleaf-Panels gefunden".into());
    }

    let min_x = raw.iter().map(|p| p.1).fold(f32::MAX, f32::min);
    let max_x = raw.iter().map(|p| p.1).fold(f32::MIN, f32::max);
    let min_y = raw.iter().map(|p| p.2).fold(f32::MAX, f32::min);
    let max_y = raw.iter().map(|p| p.2).fold(f32::MIN, f32::max);
    let span_x = (max_x - min_x).max(1.0);
    let span_y = (max_y - min_y).max(1.0);

    let panels = raw
        .into_iter()
        .map(|(panel_id, x, y, shape_type)| NanoleafPanel {
            panel_id,
            x: (x - min_x) / span_x,
            y: 1.0 - (y - min_y) / span_y, // Nanoleaf Y zeigt nach oben; Canvas Y zeigt nach unten
            shape_type,
        })
        .collect();
    Ok((name, panels))
}

fn enable_ext_control(ip: &str, token: &str) -> Result<(), String> {
    let ip = clean_host(ip)?;
    let token = token.trim();
    if token.is_empty() || token.contains(['/', '\\', '?', '#', ' ']) {
        return Err("Ungültiges Nanoleaf-Token".into());
    }
    let url = format!("http://{ip}:16021/api/v1/{token}/effects");
    ureq::put(&url)
        .timeout(Duration::from_secs(3))
        .send_json(serde_json::json!({
            "write": {
                "command": "display",
                "animType": "extControl",
                "extControlVersion": "v2"
            }
        }))
        .map_err(|e| format!("Nanoleaf extControl v2: {e}"))?;
    Ok(())
}

fn send_udp_v2(sock: &UdpSocket, ip: &str, panels: &[(u16, Rgb)]) {
    if panels.is_empty() {
        return;
    }
    let panels = &panels[..panels.len().min(500)];
    let n = panels.len() as u16;
    let mut pkt = Vec::with_capacity(2 + panels.len() * 8);
    pkt.extend_from_slice(&n.to_be_bytes());
    for &(pid, (r, g, b)) in panels {
        pkt.extend_from_slice(&pid.to_be_bytes());
        pkt.push(r);
        pkt.push(g);
        pkt.push(b);
        pkt.push(0); // W
        pkt.extend_from_slice(&1u16.to_be_bytes()); // transition 100ms
    }
    let _ = sock.send_to(&pkt, format!("{}:60222", ip.trim()));
}

pub fn pair_and_load(ip: &str, token: Option<&str>) -> Result<NanoleafDeviceConfig, String> {
    let tok = match token {
        Some(t) if !t.trim().is_empty() => t.trim().to_string(),
        _ => pair_device(ip)?,
    };
    let (name, panels) = fetch_layout(ip, &tok)?;
    Ok(NanoleafDeviceConfig {
        id: format!("nano-{}", ip.trim().replace('.', "_")),
        name,
        ip: ip.trim().to_string(),
        token: tok,
        enabled: true,
        brightness: 200,
        group: String::new(),
        sample_pos: [0.5, 0.25],
        anchor: None,
        panels,
    })
}

pub fn start_worker(eng: Arc<Engine>) {
    std::thread::Builder::new()
        .name("rgb-nanoleaf".into())
        .spawn(move || {
            let mut fx_cache: HashMap<String, Option<Boxed>> = HashMap::new();
            let mut ext_enabled: HashMap<String, Instant> = HashMap::new();
            let mut lit: std::collections::HashSet<String> = Default::default();
            let mut sent: HashMap<String, SendFilter<Vec<(u16, Rgb)>>> = HashMap::new();
            let udp = UdpSocket::bind("0.0.0.0:0").ok();
            let t0 = Instant::now();

            while !eng.stop.load(Ordering::Relaxed) {
                let (enabled, stealth, audio_on, devs, global_eff, groups_eff, audio_mode, audio_excl, screen_box) = {
                    let st = eng.store.read().unwrap();
                    let p = st.active();
                    (
                        st.modules.nanoleaf,
                        eng.stealth_active.load(Ordering::Relaxed),
                        eng.audio_active.load(Ordering::Relaxed),
                        st.nanoleaf.devices.clone(),
                        p.global.clone(),
                        p.groups.clone(),
                        p.audio_mode.clone(),
                        p.audio_excluded_groups.clone(),
                        st.screen_box,
                    )
                };

                // Abgeschaltete Panels einmal schwarz schalten, sonst bleibt die letzte Farbe stehen
                if let Some(ref sock) = udp {
                    for nd in &devs {
                        if (!enabled || !nd.enabled) && lit.remove(&nd.id) {
                            let dark: Vec<(u16, Rgb)> = nd.panels.iter().map(|p| (p.panel_id, (0, 0, 0))).collect();
                            send_udp_v2(sock, &nd.ip, &dark);
                            sent.remove(&nd.id);
                        }
                    }
                }

                if !enabled || devs.is_empty() {
                    if let Ok(mut rp) = eng.room_preview.lock() {
                        rp.retain(|k, _| !k.starts_with("nanoleaf:"));
                    }
                    std::thread::sleep(Duration::from_millis(350));
                    continue;
                }

                let t = t0.elapsed().as_secs_f32();
                let mut nano_preview: HashMap<String, Vec<[u8; 3]>> = HashMap::new();
                for nd in &devs {
                    if !nd.enabled || nd.panels.is_empty() {
                        continue;
                    }
                    let mut eff_cfg = if !nd.group.is_empty() {
                        groups_eff.get(&nd.group).cloned().unwrap_or_else(|| global_eff.clone())
                    } else {
                        global_eff.clone()
                    };
                    let group_audio_ok = nd.group.is_empty() || !audio_excl.contains(&nd.group);
                    if audio_on && group_audio_ok {
                        eff_cfg.effect = audio_mode.clone();
                        eff_cfg.brightness = global_eff.brightness;
                    }
                    let key = format!("{}|{}|{}|{}", eff_cfg.effect, eff_cfg.color, eff_cfg.speed, eff_cfg.gradient_stops.join(","));
                    if !fx_cache.contains_key(&key) {
                        if fx_cache.len() > 24 {
                            fx_cache.clear();
                        }
                        let color = if eff_cfg.color.is_empty() { None } else { parse_color(&eff_cfg.color).ok() };
                        let stops: Vec<Rgb> = eff_cfg.gradient_stops.iter().filter_map(|s| parse_color(s).ok()).collect();
                        fx_cache.insert(key.clone(), effects::make_with_stops(&eff_cfg.effect, color, &stops, eff_cfg.speed, &METRICS));
                    }
                    let fx_opt = fx_cache.get(&key).and_then(|o| o.as_ref());

                    let br = ((eff_cfg.brightness as u16 * nd.brightness as u16) / 255) as u8;
                    let mut pcols = Vec::with_capacity(nd.panels.len());
                    let mut frame = Vec::with_capacity(nd.panels.len());
                    let base = node_effect_pos(&nd.anchor, nd.sample_pos, screen_box);
                    for p in &nd.panels {
                        let rgb = if stealth {
                            (0, 0, 0)
                        } else if let Some(fx) = fx_opt {
                            let raw_x = (base[0] + (p.x - 0.5) * 0.35).clamp(0.0, 1.0);
                            let raw_y_canvas = (base[1] + (p.y - 0.5) * 0.30).clamp(0.0, 1.0);
                            let (x0, y0) = if eff_cfg.effect == "ambilight" {
                                map_pos_to_screen([raw_x, raw_y_canvas], screen_box)
                            } else {
                                (raw_x, (1.0 - raw_y_canvas).clamp(0.0, 1.0))
                            };
                            let (rx, ry) = match eff_cfg.direction.as_str() {
                                "backward" => (1.0 - x0, y0),
                                "vertical" => (y0, x0),
                                _ => (x0, y0),
                            };
                            scale(fx(t, rx, ry, "nanoleaf"), br)
                        } else {
                            (0, 0, 0)
                        };
                        pcols.push([rgb.0, rgb.1, rgb.2]);
                        frame.push((p.panel_id, rgb));
                    }
                    nano_preview.insert(format!("nanoleaf:{}", nd.id), pcols);

                    if nd.ip.trim().is_empty() || nd.token.trim().is_empty() {
                        continue;
                    }
                    if let Some(ref sock) = udp {
                        // extControl v2 bei Bedarf aktivieren / alle 60s auffrischen
                        if ext_enabled.get(&nd.ip).is_none_or(|ts| ts.elapsed() > Duration::from_secs(60)) {
                            if let Err(e) = enable_ext_control(&nd.ip, &nd.token) {
                                logger::warn(&e);
                                ext_enabled.insert(nd.ip.clone(), Instant::now() - Duration::from_secs(50));
                                continue;
                            }
                            ext_enabled.insert(nd.ip.clone(), Instant::now());
                        }
                        if sent.entry(nd.id.clone()).or_default().due(&frame, Duration::ZERO) {
                            send_udp_v2(sock, &nd.ip, &frame);
                        }
                        lit.insert(nd.id.clone());
                    }
                }
                if let Ok(mut rp) = eng.room_preview.lock() {
                    rp.retain(|k, _| !k.starts_with("nanoleaf:"));
                    rp.extend(nano_preview);
                }

                std::thread::sleep(Duration::from_millis(45));
            }
        })
        .ok();
}
