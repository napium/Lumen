//! Bildschirmaufnahme per DXGI Desktop Duplication. Das Downscaling (Mip-Kette) läuft auf der GPU,
//! dadurch wird der Desktop-Compositor (DWM) im Gegensatz zu GDI-StretchBlt nicht ausgebremst.

use crate::Rgb;
use crate::sync::Mutex;
use std::time::Duration;
use windows::core::Interface;
use windows::Win32::Foundation::HMODULE;
use windows::Win32::Graphics::Direct3D::D3D_DRIVER_TYPE_HARDWARE;
use windows::Win32::Graphics::Direct3D11::*;
use windows::Win32::Graphics::Dxgi::Common::*;
use windows::Win32::Graphics::Dxgi::*;

type Grid = [[Rgb; 8]; 4];

struct Session {
    ctx: ID3D11DeviceContext,
    dup: IDXGIOutputDuplication,
    mip: ID3D11Texture2D,
    srv: ID3D11ShaderResourceView,
    staging: ID3D11Texture2D,
    level: u32,
    mw: usize,
    mh: usize,
}

fn init() -> windows::core::Result<Session> {
    unsafe {
        let mut device: Option<ID3D11Device> = None;
        let mut ctx: Option<ID3D11DeviceContext> = None;
        D3D11CreateDevice(
            None::<&IDXGIAdapter>,
            D3D_DRIVER_TYPE_HARDWARE,
            HMODULE::default(),
            D3D11_CREATE_DEVICE_BGRA_SUPPORT,
            None,
            D3D11_SDK_VERSION,
            Some(&mut device),
            None,
            Some(&mut ctx),
        )?;
        let device = device.ok_or_else(windows::core::Error::empty)?;
        let ctx = ctx.ok_or_else(windows::core::Error::empty)?;
        let dxgi_dev: IDXGIDevice = device.cast()?;
        let adapter = dxgi_dev.GetAdapter()?;
        let output = adapter.EnumOutputs(0)?;
        // DuplicateOutput1 mit nur 8-Bit-Format: Windows wandelt HDR-Desktops selbst nach SDR um
        let dup = match output.cast::<IDXGIOutput5>() {
            Ok(o5) => o5
                .DuplicateOutput1(&device, 0, &[DXGI_FORMAT_B8G8R8A8_UNORM])
                .or_else(|_| output.cast::<IDXGIOutput1>()?.DuplicateOutput(&device))?,
            Err(_) => output.cast::<IDXGIOutput1>()?.DuplicateOutput(&device)?,
        };

        let mut dd = DXGI_OUTDUPL_DESC::default();
        dup.GetDesc(&mut dd);
        let (w, h) = (dd.ModeDesc.Width.max(8), dd.ModeDesc.Height.max(4));
        let lvl_w = 31 - (w / 8).max(1).leading_zeros();
        let lvl_h = 31 - (h / 4).max(1).leading_zeros();
        let level = lvl_w.min(lvl_h);

        let mip_desc = D3D11_TEXTURE2D_DESC {
            Width: w,
            Height: h,
            MipLevels: 0,
            ArraySize: 1,
            Format: DXGI_FORMAT_B8G8R8A8_UNORM,
            SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
            Usage: D3D11_USAGE_DEFAULT,
            BindFlags: (D3D11_BIND_SHADER_RESOURCE.0 | D3D11_BIND_RENDER_TARGET.0) as u32,
            CPUAccessFlags: 0,
            MiscFlags: D3D11_RESOURCE_MISC_GENERATE_MIPS.0 as u32,
        };
        let mut mip: Option<ID3D11Texture2D> = None;
        device.CreateTexture2D(&mip_desc, None, Some(&mut mip))?;
        let mip = mip.ok_or_else(windows::core::Error::empty)?;
        let mut srv: Option<ID3D11ShaderResourceView> = None;
        device.CreateShaderResourceView(&mip, None, Some(&mut srv))?;
        let srv = srv.ok_or_else(windows::core::Error::empty)?;

        let (mw, mh) = ((w >> level).max(1), (h >> level).max(1));
        let st_desc = D3D11_TEXTURE2D_DESC {
            Width: mw,
            Height: mh,
            MipLevels: 1,
            ArraySize: 1,
            Format: DXGI_FORMAT_B8G8R8A8_UNORM,
            SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
            Usage: D3D11_USAGE_STAGING,
            BindFlags: 0,
            CPUAccessFlags: D3D11_CPU_ACCESS_READ.0 as u32,
            MiscFlags: 0,
        };
        let mut staging: Option<ID3D11Texture2D> = None;
        device.CreateTexture2D(&st_desc, None, Some(&mut staging))?;
        let staging = staging.ok_or_else(windows::core::Error::empty)?;
        Ok(Session { ctx, dup, mip, srv, staging, level, mw: mw as usize, mh: mh as usize })
    }
}

/// Liest das nächste Bild. Ok(None) = keine Änderung, Err = Duplication muss neu aufgebaut werden.
fn grab(s: &Session) -> windows::core::Result<Option<Grid>> {
    unsafe {
        let mut info = DXGI_OUTDUPL_FRAME_INFO::default();
        let mut res: Option<IDXGIResource> = None;
        if let Err(e) = s.dup.AcquireNextFrame(100, &mut info, &mut res) {
            if e.code() == DXGI_ERROR_WAIT_TIMEOUT {
                return Ok(None);
            }
            return Err(e);
        }
        let Some(res) = res else {
            let _ = s.dup.ReleaseFrame();
            return Ok(None);
        };
        if info.LastPresentTime == 0 {
            let _ = s.dup.ReleaseFrame();
            return Ok(None);
        }
        let tex: ID3D11Texture2D = res.cast()?;
        let mut td = D3D11_TEXTURE2D_DESC::default();
        tex.GetDesc(&mut td);
        if td.Format != DXGI_FORMAT_B8G8R8A8_UNORM {
            let _ = s.dup.ReleaseFrame();
            return Err(windows::core::Error::empty());
        }
        s.ctx.CopySubresourceRegion(&s.mip, 0, 0, 0, 0, &tex, 0, None);
        let _ = s.dup.ReleaseFrame();
        s.ctx.GenerateMips(&s.srv);
        s.ctx.CopySubresourceRegion(&s.staging, 0, 0, 0, 0, &s.mip, s.level, None);
        let mut m = D3D11_MAPPED_SUBRESOURCE::default();
        s.ctx.Map(&s.staging, 0, D3D11_MAP_READ, 0, Some(&mut m))?;
        let px = std::slice::from_raw_parts(m.pData as *const u8, m.RowPitch as usize * s.mh);
        let mut grid: Grid = [[(0, 0, 0); 8]; 4];
        for (row, r_arr) in grid.iter_mut().enumerate() {
            let (y0, y1) = (row * s.mh / 4, ((row + 1) * s.mh / 4).max(row * s.mh / 4 + 1));
            for (col, cell) in r_arr.iter_mut().enumerate() {
                let (x0, x1) = (col * s.mw / 8, ((col + 1) * s.mw / 8).max(col * s.mw / 8 + 1));
                let (mut r, mut g, mut b, mut n) = (0u32, 0u32, 0u32, 0u32);
                for y in y0..y1.min(s.mh) {
                    for x in x0..x1.min(s.mw) {
                        let i = y * m.RowPitch as usize + x * 4;
                        b += px[i] as u32;
                        g += px[i + 1] as u32;
                        r += px[i + 2] as u32;
                        n += 1;
                    }
                }
                if n > 0 {
                    *cell = ((r / n) as u8, (g / n) as u8, (b / n) as u8);
                }
            }
        }
        s.ctx.Unmap(&s.staging, 0);
        Ok(Some(grid))
    }
}

/// Err(()) nur, wenn nie ein Bild aufgenommen werden konnte (dann GDI-Fallback).
pub fn run(out: &Mutex<Grid>, active: impl Fn() -> bool) -> Result<(), ()> {
    let mut ever_ok = false;
    let mut fails = 0;
    while active() {
        let mut failed = true;
        if let Ok(session) = init() {
            while active() {
                match grab(&session) {
                    Ok(Some(grid)) => {
                        ever_ok = true;
                        failed = false;
                        if let Ok(mut sg) = out.lock() {
                            *sg = grid;
                        }
                    }
                    Ok(None) => failed = false,
                    Err(_) => break,
                }
                std::thread::sleep(Duration::from_millis(30));
            }
        }
        if failed {
            fails += 1;
            if !ever_ok && fails >= 3 {
                return Err(());
            }
        } else {
            fails = 0;
        }
        if active() {
            std::thread::sleep(Duration::from_millis(500));
        }
    }
    Ok(())
}
