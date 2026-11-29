"""Erzeugt das minimalistische SpectraSync-Logo (geometrisches S-Monogramm in einem dunklen Squircle).

Schreibt:
- rust/rgb-tauri/icons/icon.png (256x256)
- rust/rgb-tauri/icons/icon.ico (16..256 px)
- rust/rgb-tauri/icons/icon.icns (128, 256, 512 px)
- rust/rgb-tauri/ui/logo.png (512x512 für den Splashscreen)
"""
import math
import os
import struct
import zlib

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
OUT_DIR = os.path.join(ROOT, "rust", "rgb-tauri", "icons")
UI_LOGO = os.path.join(ROOT, "rust", "rgb-tauri", "ui", "logo.png")


def clamp01(x):
    return 0.0 if x < 0.0 else (1.0 if x > 1.0 else x)


def lerp(a, b, t):
    return a + (b - a) * t


def lerp_rgb(c1, c2, t):
    t = clamp01(t)
    return (lerp(c1[0], c2[0], t), lerp(c1[1], c2[1], t), lerp(c1[2], c2[2], t))


def smoothstep(e0, e1, x):
    t = clamp01((x - e0) / (e1 - e0))
    return t * t * (3.0 - 2.0 * t)


def sd_squircle(px, py, r, n=4.6):
    # Glatte Superellipse (Apple/Studio-Squircle)
    ax = abs(px) / r
    ay = abs(py) / r
    val = (ax ** n + ay ** n) ** (1.0 / n)
    return (val - 1.0) * r


def sd_capsule(px, py, ax, ay, bx, by, r):
    pax, pay = px - ax, py - ay
    bax, bay = bx - ax, by - ay
    denom = bax * bax + bay * bay
    h = clamp01((pax * bax + pay * bay) / denom) if denom > 0 else 0.0
    return math.hypot(pax - bax * h, pay - bay * h) - r


def sd_oriented_box(px, py, ax, ay, bx, by, th):
    l = math.hypot(bx - ax, by - ay)
    dx, dy = (bx - ax) / l, (by - ay) / l
    qx = px - (ax + bx) * 0.5
    qy = py - (ay + by) * 0.5
    lx = abs(dx * qx + dy * qy) - l * 0.5
    ly = abs(-dy * qx + dx * qy) - th * 0.5
    return math.hypot(max(lx, 0.0), max(ly, 0.0)) + min(max(lx, ly), 0.0)


def spectral_color(t):
    # Präziser 3-Punkt Studio-Verlauf: Cyan -> Indigo -> Coral/Magenta
    c0 = (0.18, 0.85, 0.98)  # #2ED9FA
    c1 = (0.42, 0.44, 0.98)  # #6B70FA
    c2 = (0.95, 0.28, 0.58)  # #F24794
    t = clamp01(t)
    if t < 0.5:
        return lerp_rgb(c0, c1, t * 2.0)
    return lerp_rgb(c1, c2, (t - 0.5) * 2.0)


def sd_poly(px, py, pts):
    # Exaktes Signed-Distance-Field eines beliebigen konvexen/einfachen Polygons
    d = 1e9
    s = 1.0
    n = len(pts)
    for i in range(n):
        ax, ay = pts[i]
        bx, by = pts[(i + 1) % n]
        ex, ey = bx - ax, by - ay
        wx, wy = px - ax, py - ay
        proj = clamp01((wx * ex + wy * ey) / (ex * ex + ey * ey))
        dx, dy = wx - ex * proj, wy - ey * proj
        d = min(d, dx * dx + dy * dy)
        c1 = py >= ay
        c2 = py < by
        c3 = ex * wy > ey * wx
        if (c1 and c2 and c3) or ((not c1) and (not c2) and (not c3)):
            s = -s
    return s * math.sqrt(d)


def sample_pixel(x, y, aa):
    # Kachel: abgerundeter Squircle
    d_box = sd_squircle(x, y, 0.90, 4.6)
    alpha_box = 1.0 - smoothstep(-aa, aa, d_box)
    if alpha_box <= 0.001:
        return (0.0, 0.0, 0.0, 0.0)

    # Tiefes eloxiertes Graphit mit feinem Lichtverlauf von oben
    bg_t = clamp01(0.5 - 0.5 * y)
    r = lerp(0.056, 0.098, bg_t)
    g = lerp(0.062, 0.106, bg_t)
    b = lerp(0.078, 0.132, bg_t)

    # Subtile 1px-Kante am Squircle-Rand
    rim = smoothstep(-0.028, -0.010, d_box) * (1.0 - smoothstep(-0.010, 0.006, d_box))
    rim_bright = lerp(0.16, 0.36, bg_t)
    r = lerp(r, rim_bright * 0.95, rim * 0.6)
    g = lerp(g, rim_bright * 0.98, rim * 0.6)
    b = lerp(b, rim_bright * 1.08, rim * 0.6)

    # Zweigeteiltes, flaches CNC-Monogramm ("S"-Sync-Marke mit parallelem Negativ-Spalt):
    r_corn = 0.022
    top_poly = [
        (-0.38, -0.38),
        (-0.26, -0.50),
        ( 0.40, -0.50),
        ( 0.31, -0.32),
        (-0.20, -0.32),
        (-0.20, -0.22),
        ( 0.36, -0.04),
        ( 0.30,  0.10),
        (-0.38, -0.12),
    ]
    bot_poly = [(-px, -py) for (px, py) in top_poly]

    d_top = sd_poly(x, y + 0.055, top_poly) - r_corn
    d_bot = sd_poly(x, y - 0.055, bot_poly) - r_corn

    # Flache, präzise Kanten (kein schwammiger Röhren-Sheen)
    m_top = 1.0 - smoothstep(-aa, aa, d_top)
    if m_top > 0.001:
        tw = clamp01(0.5 - y * 1.1)
        cr, cg, cb = lerp_rgb((0.83, 0.86, 0.92), (0.98, 0.99, 1.00), tw)
        r = lerp(r, cr, m_top)
        g = lerp(g, cg, m_top)
        b = lerp(b, cb, m_top)

    m_bot = 1.0 - smoothstep(-aa, aa, d_bot)
    if m_bot > 0.001:
        t_spec = clamp01((x + 0.40) * 0.62 + (y + 0.15) * 0.68)
        sr, sg, sb = spectral_color(t_spec)
        r = lerp(r, sr, m_bot)
        g = lerp(g, sg, m_bot)
        b = lerp(b, sb, m_bot)

    return (r, g, b, alpha_box)


def render_rgba(size):
    aa = 1.6 / size
    buf = bytearray(size * size * 4)
    # 2x2 Supersampling für glatte, druckreife Kurven auf jeder Icon-Größe
    sub = (-0.25, 0.25)
    for py_i in range(size):
        for px_i in range(size):
            ar = ag = ab = aa_acc = 0.0
            for sy in sub:
                y = ((py_i + 0.5 + sy) / size) * 2.0 - 1.0
                for sx in sub:
                    x = ((px_i + 0.5 + sx) / size) * 2.0 - 1.0
                    cr, cg, cb, ca = sample_pixel(x, y, aa)
                    ar += cr * ca
                    ag += cg * ca
                    ab += cb * ca
                    aa_acc += ca
            idx = (py_i * size + px_i) * 4
            if aa_acc > 0.001:
                buf[idx] = int(clamp01(ar / aa_acc) * 255)
                buf[idx + 1] = int(clamp01(ag / aa_acc) * 255)
                buf[idx + 2] = int(clamp01(ab / aa_acc) * 255)
                buf[idx + 3] = int(clamp01(aa_acc * 0.25) * 255)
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
    sizes = [16, 24, 32, 48, 64, 128, 256, 512]
    pngs = {s: encode_png(render_rgba(s), s) for s in sizes}

    with open(os.path.join(OUT_DIR, "icon.png"), "wb") as f:
        f.write(pngs[256])

    with open(UI_LOGO, "wb") as f:
        f.write(pngs[512])

    ico_sizes = [16, 24, 32, 48, 64, 128, 256]
    count = len(ico_sizes)
    header = struct.pack("<HHH", 0, 1, count)
    offset = 6 + 16 * count
    entries = bytearray()
    payload = bytearray()
    for s in ico_sizes:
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
        data = pngs[sz]
        icns_body.extend(tag + struct.pack(">I", 8 + len(data)) + data)
    with open(os.path.join(OUT_DIR, "icon.icns"), "wb") as f:
        f.write(b"icns" + struct.pack(">I", 8 + len(icns_body)) + icns_body)

    print(f"Icons geschrieben nach {OUT_DIR} + {UI_LOGO}")


if __name__ == "__main__":
    write_icons()
