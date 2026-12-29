//! macOS: Bildschirm- und Systemton-Erfassung über ScreenCaptureKit (benötigt die Berechtigung „Bildschirmaufnahme“).

use crate::Rgb;
use anyhow::{anyhow, Result};
use screencapturekit::cm::CMSampleBufferExt;
use screencapturekit::cv::CVPixelBufferLockFlags;
use screencapturekit::prelude::*;
use crate::sync::Mutex;
use std::sync::Arc;
use std::time::Duration;

pub type Grid = [[Rgb; 8]; 4];

pub const AUDIO_RATE: u32 = 48_000;
const MAX_QUEUED: usize = 16384;

fn start_stream(config: &SCStreamConfiguration) -> Result<SCStream> {
    let content = SCShareableContent::get().map_err(|e| anyhow!("Bildschirmaufnahme nicht erlaubt oder nicht verfügbar: {e}"))?;
    let display = content.displays().into_iter().next().ok_or_else(|| anyhow!("Kein Display gefunden"))?;
    let filter = SCContentFilter::create()
        .with_display(&display)
        .with_excluding_windows(&[])
        .build()
        .map_err(|e| anyhow!("{e}"))?;
    SCStream::new(&filter, config).map_err(|e| anyhow!("{e}"))
}

struct ScreenHandler {
    grid: &'static Mutex<Grid>,
}

impl SCStreamOutputTrait for ScreenHandler {
    fn did_output_sample_buffer(&self, sample: CMSampleBuffer, output_type: SCStreamOutputType) {
        if !matches!(output_type, SCStreamOutputType::Screen) {
            return;
        }
        let Some(pb) = sample.pixel_buffer() else { return };
        let Ok(guard) = pb.lock(CVPixelBufferLockFlags::READ_ONLY) else { return };
        let (w, h, stride) = (guard.width(), guard.height(), guard.bytes_per_row());
        let Some(px) = (unsafe { guard.as_slice() }) else { return };
        if w < 8 || h < 4 || px.len() < stride * h {
            return;
        }
        let (cw, ch) = (w / 8, h / 4);
        let mut grid: Grid = [[(0, 0, 0); 8]; 4];
        for (row, r_arr) in grid.iter_mut().enumerate() {
            for (col, cell) in r_arr.iter_mut().enumerate() {
                let (mut r, mut g, mut b) = (0u32, 0u32, 0u32);
                for y in 0..ch {
                    let base = (row * ch + y) * stride + col * cw * 4;
                    for x in 0..cw {
                        let i = base + x * 4;
                        b += px[i] as u32;
                        g += px[i + 1] as u32;
                        r += px[i + 2] as u32;
                    }
                }
                let n = (cw * ch) as u32;
                *cell = ((r / n) as u8, (g / n) as u8, (b / n) as u8);
            }
        }
        if let Ok(mut sg) = self.grid.lock() {
            *sg = grid;
        }
    }
}

/// Erfasst den Hauptbildschirm (GPU-skaliert auf 64×32) und schreibt das 8×4-Farbraster.
/// Bei fehlender Berechtigung wird alle paar Sekunden neu versucht.
pub fn run_screen(grid: &'static Mutex<Grid>, alive: impl Fn() -> bool) {
    while alive() {
        let config = SCStreamConfiguration::new()
            .with_width(64)
            .with_height(32)
            .with_fps(30)
            .with_pixel_format(PixelFormat::BGRA);
        match start_stream(&config) {
            Ok(mut stream) => {
                if stream.add_output_handler(ScreenHandler { grid }, SCStreamOutputType::Screen).is_ok() && stream.start_capture().is_ok() {
                    while alive() {
                        std::thread::sleep(Duration::from_millis(100));
                    }
                    let _ = stream.stop_capture();
                    return;
                }
            }
            Err(e) => eprintln!("[-] Screen-Sync: {e}"),
        }
        for _ in 0..30 {
            if !alive() {
                return;
            }
            std::thread::sleep(Duration::from_millis(100));
        }
    }
}

struct AudioHandler {
    shared: Arc<Mutex<Vec<f32>>>,
}

impl SCStreamOutputTrait for AudioHandler {
    fn did_output_sample_buffer(&self, sample: CMSampleBuffer, output_type: SCStreamOutputType) {
        if !matches!(output_type, SCStreamOutputType::Audio) {
            return;
        }
        let Ok(list) = sample.audio_buffer_list() else { return };
        let mut mono: Vec<f32> = Vec::new();
        let n = list.num_buffers();
        for bi in 0..n {
            let Some(buf) = list.get(bi) else { continue };
            let ch = (buf.number_channels as usize).max(1);
            let samples: Vec<f32> = buf.data().chunks_exact(4).map(|b| f32::from_le_bytes([b[0], b[1], b[2], b[3]])).collect();
            let frames: Vec<f32> = samples.chunks(ch).map(|f| f.iter().sum::<f32>() / ch as f32).collect();
            if mono.is_empty() {
                mono = frames;
            } else {
                // Planar (ein Buffer je Kanal): Kanäle mitteln
                for (m, f) in mono.iter_mut().zip(frames) {
                    *m += f;
                }
            }
        }
        if n > 1 {
            mono.iter_mut().for_each(|m| *m /= n as f32);
        }
        if let Ok(mut q) = self.shared.try_lock() {
            if q.len() < MAX_QUEUED {
                q.extend(mono);
            }
        }
    }
}

/// Startet die Systemton-Erfassung (48 kHz, Mono-Mix) und füttert `shared`; kehrt zurück, wenn `alive` false liefert.
pub fn run_audio(shared: Arc<Mutex<Vec<f32>>>, alive: impl Fn() -> bool) -> Result<()> {
    let config = SCStreamConfiguration::new()
        .with_width(2)
        .with_height(2)
        .with_fps(1)
        .with_captures_audio(true)
        .with_excludes_current_process_audio(true)
        .with_sample_rate(AUDIO_RATE as i32)
        .with_channel_count(2);
    let mut stream = start_stream(&config)?;
    stream
        .add_output_handler(AudioHandler { shared }, SCStreamOutputType::Audio)
        .map_err(|e| anyhow!("{e}"))?;
    stream.start_capture().map_err(|e| anyhow!("Audio-Erfassung konnte nicht starten: {e}"))?;
    while alive() {
        std::thread::sleep(Duration::from_millis(100));
    }
    let _ = stream.stop_capture();
    Ok(())
}
