"""Effekte: fx(t, x, y, dev) -> (r, g, b).  x = 0 (Front, links) .. 1 (hinten, rechts), y = 0 (unten) .. 1 (oben)."""
import colorsys
import math


def hsv(h, v=1.0, s=1.0):
    return tuple(int(c * 255) for c in colorsys.hsv_to_rgb(h % 1.0, s, max(0.0, min(1.0, v))))


def mul(rgb, k):
    return tuple(int(c * max(0.0, min(1.0, k))) for c in rgb)


def heat_color(v):
    """0 = blau, 0.5 = gelbgrün, 1 = rot."""
    return hsv(0.6 * (1 - max(0.0, min(1.0, v))))


def fire_color(h):
    h = max(0.0, min(1.0, h))
    return (int(255 * min(1, h * 2.2)), int(255 * max(0, min(1, h * 2.2 - 0.7))), int(255 * max(0, min(1, h * 3 - 2.2))))


def static(color, **_):
    return lambda t, x, y, dev: color


def rainbow(speed, **_):
    return lambda t, x, y, dev: hsv(x - t * speed)


def breathe(color, speed, **_):
    return lambda t, x, y, dev: mul(color, 0.05 + 0.95 * (math.sin(t * speed * 2 * math.pi - math.pi / 2) + 1) / 2)


def comet(color, speed, **_):
    """Kopf läuft von der Front nach hinten, Schweif dahinter; Farbe wechselt pro Durchlauf."""
    tail, span = 0.18, 1.5

    def f(t, x, y, dev):
        p = t * speed * 2
        head = (p % span) - 0.15
        base = color or hsv(0.13 * int(p / span))
        d = head - x
        k = math.exp(-d / tail) if d >= 0 else math.exp(d / 0.03)
        return mul(base, 0.03 + k)
    return f


def fire(speed, **_):
    def f(t, x, y, dev):
        s = t * speed * 4
        n = 0.5 + 0.25 * math.sin(x * 7 + s * 3.1) + 0.15 * math.sin(x * 13 - s * 5.3 + y * 4) + 0.1 * math.sin(y * 9 + s * 7.7 + x * 3)
        return fire_color(n * (1.15 - 0.6 * y))
    return f


def aurora(speed, **_):
    def f(t, x, y, dev):
        s = t * speed
        hue = 0.55 + 0.2 * math.sin(x * 3 + s * 1.5 + y)
        v = 0.25 + 0.75 * (0.5 + 0.5 * math.sin(x * 5 - s * 3 + y * 2))
        return hsv(hue, v ** 1.5)
    return f


def _level(v, dev, y, color):
    """RAM-Riegel zeigen einen Pegel von unten, alle anderen Geräte die Gesamtfarbe."""
    if dev == "ram":
        return color if y <= v else mul(color, 0.04)
    return color


def metric(name, m):
    def f(t, x, y, dev):
        if name == "cpu":
            v = m.cpu
        elif name == "gpu":
            v = m.gpu
        elif name == "ram":
            v = m.ram
        elif name == "temp":
            v = (m.liquid - 28) / 17  # 28 °C blau .. 45 °C rot
        return _level(max(0.0, min(1.0, v)), dev, y, heat_color(v))
    return f


def system(m):
    """Pumpenkopf (und Board) = CPU-Last, GPU = GPU-Last, RAM = Auslastung als Pegel, Lüfter = Wassertemperatur."""
    def f(t, x, y, dev):
        if dev == "ram":
            return _level(m.ram, dev, y, heat_color(m.ram))
        if dev == "gpu":
            return heat_color(m.gpu)
        if dev in ("aio", "board"):
            return heat_color(m.cpu)
        return heat_color((m.liquid - 28) / 17)
    return f


def audio(m):
    """Frequenzband je nach x-Position (Bass vorne, Höhen hinten); RAM zeigt den Pegel als Balken."""
    def f(t, x, y, dev):
        b = m.bands
        if dev == "pad":
            top = max(range(len(b)), key=b.__getitem__)
            return mul(hsv(0.66 - 0.66 * top / (len(b) - 1)), 0.03 + 0.97 * max(b[:8]))
        v = b[min(len(b) - 1, int(x * len(b)))]
        color = hsv(0.66 - 0.66 * x, 1.0)
        if dev == "ram":
            return color if y <= v else mul(color, 0.03)
        return mul(color, 0.04 + 0.96 * v)
    return f


NEEDS = {"cpu": {"sys"}, "ram": {"sys"}, "gpu": {"gpu"},
         "temp": set(), "system": {"sys", "gpu"}, "audio": {"audio"}}
SIMPLE = {"static": static, "rainbow": rainbow, "breathe": breathe, "comet": comet, "fire": fire, "aurora": aurora}
REACTIVE = ["cpu", "gpu", "ram", "temp", "system", "audio"]
NAMES = list(SIMPLE) + REACTIVE


def make(name, color, speed, metrics):
    if name in SIMPLE:
        return SIMPLE[name](color=color or (255, 255, 255) if name != "comet" else color, speed=speed)
    if name == "system":
        return system(metrics)
    if name == "audio":
        return audio(metrics)
    return metric(name, metrics)
