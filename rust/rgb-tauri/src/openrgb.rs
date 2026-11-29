use crate::engine::Engine;
use crate::logger;
use rgb_core::effects::{self, Boxed};
use rgb_core::metrics::METRICS;
use rgb_core::{parse_color, scale, Rgb};
use serde::Serialize;
use std::io::{Read, Write};
use std::net::TcpStream;
use std::sync::atomic::Ordering;
use std::sync::Arc;
use std::time::{Duration, Instant};

const MAGIC: &[u8; 4] = b"ORGB";
const PKT_CTRL_COUNT: u32 = 0;
const PKT_CTRL_DATA: u32 = 1;
const PKT_PROTO_VER: u32 = 40;
const PKT_CLIENT_NAME: u32 = 50;
const PKT_UPDATE_LEDS: u32 = 1050;
const PKT_CUSTOM_MODE: u32 = 1100;

#[derive(Serialize, Clone)]
pub struct OpenRgbDeviceInfo {
    pub index: u32,
    pub name: String,
    pub vendor: String,
    pub led_count: usize,
}

fn write_pkt(s: &mut TcpStream, dev: u32, pkt_id: u32, payload: &[u8]) -> std::io::Result<()> {
    let mut hdr = [0u8; 16];
    hdr[..4].copy_from_slice(MAGIC);
    hdr[4..8].copy_from_slice(&dev.to_le_bytes());
    hdr[8..12].copy_from_slice(&pkt_id.to_le_bytes());
    hdr[12..16].copy_from_slice(&(payload.len() as u32).to_le_bytes());
    s.write_all(&hdr)?;
    if !payload.is_empty() {
        s.write_all(payload)?;
    }
    Ok(())
}

fn read_pkt(s: &mut TcpStream) -> std::io::Result<(u32, u32, Vec<u8>)> {
    let mut hdr = [0u8; 16];
    s.read_exact(&mut hdr)?;
    if &hdr[..4] != MAGIC {
        return Err(std::io::Error::new(std::io::ErrorKind::InvalidData, "Ungültiger ORGB-Header"));
    }
    let dev = u32::from_le_bytes(hdr[4..8].try_into().unwrap());
    let pkt_id = u32::from_le_bytes(hdr[8..12].try_into().unwrap());
    let len = u32::from_le_bytes(hdr[12..16].try_into().unwrap()) as usize;
    if len > 4 * 1024 * 1024 {
        return Err(std::io::Error::new(std::io::ErrorKind::InvalidData, "OpenRGB-Paket zu groß"));
    }
    let mut buf = vec![0u8; len];
    if len > 0 {
        s.read_exact(&mut buf)?;
    }
    Ok((dev, pkt_id, buf))
}

struct Cursor<'a> {
    b: &'a [u8],
    i: usize,
}

impl<'a> Cursor<'a> {
    fn new(b: &'a [u8]) -> Self {
        Self { b, i: 0 }
    }
    fn u16(&mut self) -> Option<u16> {
        let s = self.b.get(self.i..self.i + 2)?;
        self.i += 2;
        Some(u16::from_le_bytes([s[0], s[1]]))
    }
    fn u32(&mut self) -> Option<u32> {
        let s = self.b.get(self.i..self.i + 4)?;
        self.i += 4;
        Some(u32::from_le_bytes([s[0], s[1], s[2], s[3]]))
    }
    fn skip(&mut self, n: usize) -> Option<()> {
        if self.i + n > self.b.len() {
            return None;
        }
        self.i += n;
        Some(())
    }
    fn string(&mut self) -> Option<String> {
        let len = self.u16()? as usize;
        let s = self.b.get(self.i..self.i + len)?;
        self.i += len;
        let end = s.iter().position(|&c| c == 0).unwrap_or(s.len());
        Some(String::from_utf8_lossy(&s[..end]).to_string())
    }
}

fn parse_controller(index: u32, data: &[u8], proto: u32) -> Option<OpenRgbDeviceInfo> {
    let mut c = Cursor::new(data);
    let _data_size = c.u32()?;
    let _dev_type = c.u32()?;
    let name = c.string()?;
    let vendor = c.string()?;
    let _desc = c.string()?;
    let _ver = c.string()?;
    let _serial = c.string()?;
    let _loc = c.string()?;

    let num_modes = c.u16()? as usize;
    let _active_mode = c.u32()?;
    for _ in 0..num_modes {
        let _mname = c.string()?;
        c.skip(16)?; // value, flags, speed_min, speed_max
        if proto >= 3 {
            c.skip(8)?; // brightness_min, brightness_max
        }
        c.skip(12)?; // colors_min, colors_max, speed
        if proto >= 3 {
            c.skip(4)?; // brightness
        }
        c.skip(8)?; // direction, color_mode
        let clen = c.u16()? as usize;
        c.skip(clen * 4)?;
    }

    let num_zones = c.u16()? as usize;
    let mut zone_sum = 0usize;
    for _ in 0..num_zones {
        let _zname = c.string()?;
        c.skip(12)?; // type, leds_min, leds_max
        let zcount = c.u32()? as usize;
        zone_sum += zcount;
        let mlen = c.u16()? as usize;
        c.skip(mlen)?;
    }

    let num_leds = c.u16().map(|v| v as usize).unwrap_or(zone_sum);
    Some(OpenRgbDeviceInfo {
        index,
        name,
        vendor,
        led_count: num_leds.max(zone_sum),
    })
}

fn connect_client(host: &str, port: u16) -> Result<(TcpStream, u32, Vec<OpenRgbDeviceInfo>), String> {
    let addr = format!("{}:{}", host.trim(), port);
    let sock_addr: std::net::SocketAddr = addr
        .parse()
        .or_else(|_| {
            use std::net::ToSocketAddrs;
            addr.to_socket_addrs()
                .map_err(|e| e.to_string())?
                .next()
                .ok_or_else(|| "Adresse nicht auflösbar".to_string())
        })?;
    let mut s = TcpStream::connect_timeout(&sock_addr, Duration::from_millis(700))
        .map_err(|e| format!("OpenRGB SDK ({addr}): {e}"))?;
    let _ = s.set_read_timeout(Some(Duration::from_millis(800)));
    let _ = s.set_write_timeout(Some(Duration::from_millis(500)));

    write_pkt(&mut s, 0, PKT_PROTO_VER, &3u32.to_le_bytes()).map_err(|e| e.to_string())?;
    let proto = match read_pkt(&mut s) {
        Ok((_, PKT_PROTO_VER, b)) if b.len() >= 4 => u32::from_le_bytes([b[0], b[1], b[2], b[3]]).min(3),
        _ => 2,
    };
    let _ = write_pkt(&mut s, 0, PKT_CLIENT_NAME, b"SpectraSync\0");

    write_pkt(&mut s, 0, PKT_CTRL_COUNT, &[]).map_err(|e| e.to_string())?;
    let (_, _, cnt_buf) = read_pkt(&mut s).map_err(|e| e.to_string())?;
    if cnt_buf.len() < 4 {
        return Err("Ungültige OpenRGB Controller-Anzahl".into());
    }
    let count = u32::from_le_bytes([cnt_buf[0], cnt_buf[1], cnt_buf[2], cnt_buf[3]]);
    let mut devs = Vec::new();
    for idx in 0..count {
        write_pkt(&mut s, idx, PKT_CTRL_DATA, &proto.to_le_bytes()).map_err(|e| e.to_string())?;
        let (_, _, cdata) = read_pkt(&mut s).map_err(|e| e.to_string())?;
        if let Some(info) = parse_controller(idx, &cdata, proto) {
            let _ = write_pkt(&mut s, idx, PKT_CUSTOM_MODE, &[]);
            devs.push(info);
        }
    }
    Ok((s, proto, devs))
}

pub fn probe_devices(host: &str, port: u16) -> Result<Vec<OpenRgbDeviceInfo>, String> {
    let (_, _, devs) = connect_client(host, port)?;
    Ok(devs)
}

fn send_update_leds(s: &mut TcpStream, dev: u32, colors: &[Rgb]) -> std::io::Result<()> {
    let payload_size = (4 + 2 + colors.len() * 4) as u32;
    let mut buf = Vec::with_capacity(payload_size as usize);
    buf.extend_from_slice(&payload_size.to_le_bytes());
    buf.extend_from_slice(&(colors.len() as u16).to_le_bytes());
    for &(r, g, b) in colors {
        buf.extend_from_slice(&[r, g, b, 0]);
    }
    write_pkt(s, dev, PKT_UPDATE_LEDS, &buf)
}

pub fn start_worker(eng: Arc<Engine>) {
    std::thread::Builder::new()
        .name("rgb-openrgb".into())
        .spawn(move || {
            let mut conn: Option<(TcpStream, Vec<OpenRgbDeviceInfo>)> = None;
            let mut last_try = Instant::now() - Duration::from_secs(10);
            let mut cached_key = String::new();
            let mut cached_fx: Option<Boxed> = None;
            let t0 = Instant::now();

            while !eng.stop.load(Ordering::Relaxed) {
                let (enabled, stealth, cfg, eff_cfg) = {
                    let st = eng.store.read().unwrap();
                    let p = st.active();
                    let mut eff = p.global.clone();
                    if eng.audio_active.load(Ordering::Relaxed) {
                        eff.effect = p.audio_mode.clone();
                    }
                    (
                        st.modules.openrgb_bridge,
                        eng.stealth_active.load(Ordering::Relaxed),
                        st.plugins.clone(),
                        eff,
                    )
                };

                if !enabled {
                    conn = None;
                    std::thread::sleep(Duration::from_millis(400));
                    continue;
                }

                if conn.is_none() {
                    if last_try.elapsed() >= Duration::from_secs(4) {
                        last_try = Instant::now();
                        if let Ok((s, _proto, devs)) = connect_client(&cfg.openrgb_host, cfg.openrgb_port) {
                            logger::info(&format!("OpenRGB Bridge verbunden ({} Gerät(e))", devs.len()));
                            conn = Some((s, devs));
                        }
                    }
                    if conn.is_none() {
                        std::thread::sleep(Duration::from_millis(300));
                        continue;
                    }
                }

                let key = format!("{}|{}|{}|{}", eff_cfg.effect, eff_cfg.color, eff_cfg.speed, eff_cfg.gradient_stops.join(","));
                if key != cached_key || cached_fx.is_none() {
                    let color = if eff_cfg.color.is_empty() { None } else { parse_color(&eff_cfg.color).ok() };
                    let stops: Vec<Rgb> = eff_cfg.gradient_stops.iter().filter_map(|s| parse_color(s).ok()).collect();
                    cached_fx = effects::make_with_stops(&eff_cfg.effect, color, &stops, eff_cfg.speed, &METRICS);
                    cached_key = key;
                }

                let t = t0.elapsed().as_secs_f32();
                if let Some((ref mut stream, ref devs)) = conn {
                    let total = devs.len().max(1);
                    let mut failed = false;
                    for (di, d) in devs.iter().enumerate() {
                        if d.led_count == 0 {
                            continue;
                        }
                        let mut cols = Vec::with_capacity(d.led_count);
                        for i in 0..d.led_count {
                            let rgb = if stealth {
                                (0, 0, 0)
                            } else if let Some(fx) = &cached_fx {
                                let x = if d.led_count <= 1 {
                                    (di as f32 + 0.5) / total as f32
                                } else {
                                    i as f32 / (d.led_count - 1) as f32
                                };
                                scale(fx(t, x, 0.5, "openrgb"), eff_cfg.brightness)
                            } else {
                                (0, 0, 0)
                            };
                            cols.push(rgb);
                        }
                        if send_update_leds(stream, d.index, &cols).is_err() {
                            failed = true;
                            break;
                        }
                    }
                    if failed {
                        logger::warn("OpenRGB Bridge getrennt");
                        conn = None;
                    }
                }

                std::thread::sleep(Duration::from_millis(50));
            }
        })
        .ok();
}
