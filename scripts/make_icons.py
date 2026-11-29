"""Erzeugt ein hochauflösendes Multi-Size-Icon für SpectraSync (minimalistisches Prisma/Hexagon mit RGB-Spektrum).

Schreibt rust/rgb-tauri/icons/icon.png (256x256) und rust/rgb-tauri/icons/icon.ico (16..256 px).
"""
import math
import os
import struct
import zlib

OUT_DIR = os.path.join(os.path.dirname(os.path.dirname(os.path.abspath(__file__))), "rust", "rgb-tauri", "icons")


def hsv_rgb(h, s=1.0, v=1.0):
    h = h % 1.0
    i = int(h * 6)
    f = h * 6 - i
    p, q, t = v * (1 - s), v * (1 - s * f), v * (1 - s * (1 - f))
    return [(v, t, p), (q, v, p), (p, v, t), (p, q, v), (t, p, v), (v, p, q)][i % 6]


def clamp01(x):
    return 0.0 if x < 0.0 else (1.0 if x > 1.0 else x)


def smoothstep(e0, e1, x):
    t = clamp01((x - e0) / (e1 - e0))
    return t * t * (3.0 - 2.0 * t)


def sd_rounded_box(px, py, bx, by, r):
    qx = abs(px) - bx + r
    qy = abs(py) - by + r
    return math.hypot(max(qx, 0.0), max(qy, 0.0)) + min(max(qx, qy), 0.0) - r


def sd_hex(px, py, r):
    kx, ky, kz = -0.866025404, 0.5, 0.577350269
    px, py = abs(px), abs(py)
    d = 2.0 * min(kx * px + ky * py, 0.0)
    px -= d * kx
    py -= d * ky
    lim = kz * r
    cx = -lim if px < -lim else (lim if px > lim else px)
    px -= cx
    py -= r
    return math.copysign(math.hypot(px, py), py)


def sd_segment(px, py, ax, ay, bx, by):
    pax, pay = px - ax, py - ay
    bax, bay = bx - ax, by - ay
    h = clamp01((pax * bax + pay * bay) / (bax * bax + bay * bay))
    return math.hypot(pax - bax * h, pay - bay * h)


def render_rgba(size):
    aa = 1.8 / size
    buf = bytearray(size * size * 4)
    for py_i in range(size):
        y = ((py_i + 0.5) / size) * 2.0 - 1.0
        for px_i in range(size):
            x = ((px_i + 0.5) / size) * 2.0 - 1.0
            d_box = sd_rounded_box(x, y, 0.88, 0.88, 0.24)
            alpha_box = 1.0 - smoothstep(-aa, aa, d_box)
            if alpha_box <= 0.001:
                continue

            bg_t = clamp01(0.5 - 0.5 * y)
            r = 0.078 + 0.032 * bg_t
            g = 0.086 + 0.036 * bg_t
            b = 0.106 + 0.044 * bg_t

            border_mask = smoothstep(-0.045, -0.015, d_box) * (1.0 - smoothstep(-0.015, 0.01, d_box))
            r = r * (1 - border_mask * 0.6) + 0.25 * border_mask * 0.6
            g = g * (1 - border_mask * 0.6) + 0.28 * border_mask * 0.6
            b = b * (1 - border_mask * 0.6) + 0.34 * border_mask * 0.6

            d_hex = sd_hex(x, y, 0.56)
            ring_outer = 1.0 - smoothstep(0.032 - aa, 0.032 + aa, abs(d_hex))

            d_tri = min(
                sd_segment(x, y, 0.0, -0.33, -0.30, 0.22),
                sd_segment(x, y, -0.30, 0.22, 0.30, 0.22),
                sd_segment(x, y, 0.30, 0.22, 0.0, -0.33),
            )
            tri_line = 1.0 - smoothstep(0.026 - aa, 0.026 + aa, d_tri)

            d_in = sd_segment(x, y, -0.50, -0.02, -0.14, -0.06)
            in_beam = 1.0 - smoothstep(0.020 - aa, 0.020 + aa, d_in)

            spec_val = 0.0
            sr = sg = sb = 0.0
            if 0.05 < x < 0.54:
                t_x = (x - 0.05) / 0.49
                spread = 0.04 + 0.21 * t_x
                cy = -0.04 + 0.08 * t_x
                dy = (y - cy) / spread
                if abs(dy) <= 1.15:
                    band = 1.0 - smoothstep(0.75, 1.12, abs(dy))
                    end_fade = 1.0 - smoothstep(0.42, 0.54, x)
                    start_fade = smoothstep(0.05, 0.14, x)
                    spec_val = band * end_fade * start_fade * 0.95
                    hue = clamp01((dy + 1.0) * 0.5) * 0.78
                    sr, sg, sb = hsv_rgb(hue, 0.95, 1.0)

            r = r * (1 - spec_val) + sr * spec_val
            g = g * (1 - spec_val) + sg * spec_val
            b = b * (1 - spec_val) + sb * spec_val

            hue_hex = (math.atan2(y, x) / (2.0 * math.pi)) % 1.0
            hr, hg, hb = hsv_rgb(hue_hex, 0.45, 0.95)
            r = r * (1 - ring_outer) + hr * ring_outer
            g = g * (1 - ring_outer) + hg * ring_outer
            b = b * (1 - ring_outer) + hb * ring_outer

            white_layer = clamp01(max(tri_line * 0.95, in_beam * 0.85))
            r = r * (1 - white_layer) + 0.94 * white_layer
            g = g * (1 - white_layer) + 0.96 * white_layer
            b = b * (1 - white_layer) + 0.99 * white_layer

            idx = (py_i * size + px_i) * 4
            buf[idx] = int(clamp01(r) * 255)
            buf[idx + 1] = int(clamp01(g) * 255)
            buf[idx + 2] = int(clamp01(b) * 255)
            buf[idx + 3] = int(alpha_box * 255)
    return bytes(buf)


def encode_png(rgba, size):
    raw = bytearray()
    stride = size * 4
    for y in range(size):
        raw.append(0)
        raw.extend(rgba[y * stride : (y + 1) * stride])

    def chunk(tag, data):
        return struct.pack(">I", len(data)) + tag + data + struct.pack(">I", zlib.crc32(tag + data) & 0xFFFFFFFF)

    ihdr = struct.pack(">IIBBBBB", size, size, 8, 6, 0, 0, 0)
    return b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", ihdr) + chunk(b"IDAT", zlib.compress(bytes(raw), 9)) + chunk(b"IEND", b"")


def write_icons():
    os.makedirs(OUT_DIR, exist_ok=True)
    sizes = [16, 24, 32, 48, 64, 128, 256]
    pngs = {s: encode_png(render_rgba(s), s) for s in sizes}

    with open(os.path.join(OUT_DIR, "icon.png"), "wb") as f:
        f.write(pngs[256])

    count = len(sizes)
    header = struct.pack("<HHH", 0, 1, count)
    offset = 6 + 16 * count
    entries = bytearray()
    payload = bytearray()
    for s in sizes:
        data = pngs[s]
        w_byte = 0 if s == 256 else s
        entries.extend(struct.pack("<BBBBHHII", w_byte, w_byte, 0, 0, 1, 32, len(data), offset))
        payload.extend(data)
        offset += len(data)

    with open(os.path.join(OUT_DIR, "icon.ico"), "wb") as f:
        f.write(header + entries + payload)

    # Apple ICNS (PNG-Chunks: ic07=128px, ic08=256px, ic09=512px)
    icns_specs = [(b"ic07", 128), (b"ic08", 256), (b"ic09", 512)]
    icns_body = bytearray()
    for tag, sz in icns_specs:
        data = pngs.get(sz) or encode_png(render_rgba(sz), sz)
        icns_body.extend(tag + struct.pack(">I", 8 + len(data)) + data)
    with open(os.path.join(OUT_DIR, "icon.icns"), "wb") as f:
        f.write(b"icns" + struct.pack(">I", 8 + len(icns_body)) + icns_body)

    print(f"Icons geschrieben nach {OUT_DIR} ({sizes} + icon.icns)")


if __name__ == "__main__":
    write_icons()
