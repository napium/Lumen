"""Erzeugt alle Lumen-Markenassets aus den Quellbildern in branding/.

Quellen:
- branding/logo-transparent.png  Logo mit echtem Alphakanal (2048x2048)
- branding/design-reference.jpg  Logo + LUMEN-Schriftzug auf dunklem Metall

Schreibt:
- rust/rgb-tauri/icons/icon.png|ico|icns   App-Icon (Logo auf dunklem Squircle)
- rust/rgb-tauri/ui/logo.png               freigestelltes Logo (Header, Favicon)
- rust/rgb-tauri/ui/wordmark.png           freigestellter LUMEN-Schriftzug
- rust/rgb-tauri/ui/splash-logo.png        Logo für die Startanimation (hochauflösend)
- rust/rgb-tauri/ui/splash-wordmark.png    Schriftzug für die Startanimation (hochauflösend)
- branding/banner.jpg                      verkleinertes Banner für die README

Benötigt: pip install pillow numpy
"""
import os

import numpy as np
from PIL import Image

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
BRAND = os.path.join(ROOT, "branding")
ICON_DIR = os.path.join(ROOT, "rust", "rgb-tauri", "icons")
UI_DIR = os.path.join(ROOT, "rust", "rgb-tauri", "ui")


def cut_out(img, lo):
    """Licht auf dunklem Grund -> RGBA. Alles unter `lo` (Hintergrund/Schachbrett) wird transparent."""
    a = np.asarray(img.convert("RGB")).astype(np.float32)
    m = a.max(axis=2)
    alpha = np.clip((m - lo) / (255.0 - lo), 0.0, 1.0)
    color = a / np.maximum(m, 1.0)[..., None] * 255.0
    out = np.dstack([color, alpha * 255.0]).clip(0, 255).astype(np.uint8)
    return Image.fromarray(out, "RGBA")


def fade_edges(rgba, margin):
    """Blendet die äußeren `margin` Pixel aus, damit angeschnittene Netz-Linien keine harte Kante bekommen."""
    w, h = rgba.size
    yy, xx = np.mgrid[0:h, 0:w].astype(np.float32)
    d = np.minimum(np.minimum(xx, w - 1 - xx), np.minimum(yy, h - 1 - yy))
    t = np.clip(d / margin, 0.0, 1.0)
    f = t * t * (3 - 2 * t)
    arr = np.asarray(rgba).copy()
    arr[..., 3] = (arr[..., 3].astype(np.float32) * f).astype(np.uint8)
    return Image.fromarray(arr, "RGBA")


def square_crop(img, cx, cy, side):
    h = side // 2
    return img.crop((cx - h, cy - h, cx - h + side, cy - h + side))


def squircle_mask(size, margin, n=4.6, ss=4):
    big = size * ss
    yy, xx = np.mgrid[0:big, 0:big].astype(np.float32)
    r = big / 2 - margin * big
    v = (np.abs(xx - big / 2) / r) ** n + (np.abs(yy - big / 2) / r) ** n
    mask = Image.fromarray(((v <= 1.0) * 255).astype(np.uint8), "L")
    return mask.resize((size, size), Image.LANCZOS)


def app_icon(mark, size=1024):
    """Dunkler Squircle mit leichtem Verlauf, darauf das Logo."""
    mask = squircle_mask(size, 0.045)
    t = np.linspace(0, 1, size, dtype=np.float32)[:, None, None]
    top, bot = np.array([20, 24, 34], np.float32), np.array([7, 8, 12], np.float32)
    rgb = np.broadcast_to(top + (bot - top) * t, (size, size, 3))
    tile = Image.fromarray(np.dstack([rgb, np.full((size, size, 1), 255, np.float32)]).astype(np.uint8), "RGBA")
    logo = mark.resize((int(size * 0.94), int(size * 0.94)), Image.LANCZOS)
    off = (size - logo.width) // 2
    layer = Image.new("RGBA", (size, size), (0, 0, 0, 0))
    layer.paste(logo, (off, off))
    out = Image.alpha_composite(tile, layer)
    out.putalpha(mask)
    return out


def trim(rgba, pad_frac):
    bbox = rgba.getchannel("A").point(lambda v: 255 if v > 24 else 0).getbbox()
    c = rgba.crop(bbox)
    pad = int(max(c.size) * pad_frac)
    out = Image.new("RGBA", (c.width + 2 * pad, c.height + 2 * pad), (0, 0, 0, 0))
    out.paste(c, (pad, pad))
    return out


def main():
    os.makedirs(ICON_DIR, exist_ok=True)

    logo = Image.open(os.path.join(BRAND, "logo-transparent.png")).convert("RGBA")
    bbox = logo.getchannel("A").point(lambda v: 255 if v > 8 else 0).getbbox()
    cx, cy = (bbox[0] + bbox[2]) // 2, (bbox[1] + bbox[3]) // 2
    side = int(max(bbox[2] - bbox[0], bbox[3] - bbox[1]) * 1.04)
    mark_tight = fade_edges(square_crop(logo, cx, cy, side).resize((1024, 1024), Image.LANCZOS), margin=24)
    mark_tight.resize((256, 256), Image.LANCZOS).save(os.path.join(UI_DIR, "logo.png"), optimize=True)

    icon = app_icon(mark_tight, 1024)
    icon.resize((512, 512), Image.LANCZOS).save(os.path.join(ICON_DIR, "icon.png"), optimize=True)
    icon.save(
        os.path.join(ICON_DIR, "icon.ico"),
        format="ICO",
        sizes=[(16, 16), (24, 24), (32, 32), (48, 48), (64, 64), (128, 128), (256, 256)],
    )
    icon.save(os.path.join(ICON_DIR, "icon.icns"), format="ICNS")

    design = Image.open(os.path.join(BRAND, "design-reference.jpg"))
    word = cut_out(design.crop((0, 990, design.width, 1230)), lo=52)
    word = trim(word, 0.04)
    word = word.resize((640, int(640 * word.height / word.width)), Image.LANCZOS)
    word.save(os.path.join(UI_DIR, "wordmark.png"), optimize=True)

    banner = design.convert("RGB")
    banner.resize((1400, int(1400 * banner.height / banner.width)), Image.LANCZOS).save(
        os.path.join(BRAND, "banner.jpg"), quality=88, optimize=True
    )

    # Die Startanimation läuft als CSS-Animation aus diesen großen Bildern, damit sie auf jedem Display scharf bleibt
    mark_tight.resize((640, 640), Image.LANCZOS).save(os.path.join(UI_DIR, "splash-logo.png"), optimize=True)
    word_big = trim(cut_out(design.crop((0, 990, design.width, 1230)), lo=52), 0.04)
    word_big = word_big.resize((1280, int(1280 * word_big.height / word_big.width)), Image.LANCZOS)
    word_big.save(os.path.join(UI_DIR, "splash-wordmark.png"), optimize=True)

    print("Fertig:", ICON_DIR, UI_DIR)


if __name__ == "__main__":
    main()
