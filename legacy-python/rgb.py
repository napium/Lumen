"""Gemeinsames CLI für alle RGB-Geräte (als Administrator ausführen, wegen RAM/SMBus).

  python rgb.py devices
  python rgb.py set --color 00E5FF [--brightness 200] [--only ram,gpu]
  python rgb.py off
  python rgb.py effect NAME [--speed 0.3] [--color RRGGBB] [--brightness 255] [--only ...]   # Strg+C beendet
Effekte: static rainbow breathe comet fire aurora | cpu gpu ram temp system audio
Geräte: board, fans, aio, ram, gpu, pad (DualSense)
"""
import argparse
import math
import sys
import threading
import time

import effects
from metrics import Metrics

LEDS = {"fans": 48, "aio": 16, "ram": 10}

# Räumliche Position: x 0 = links/Front .. 1 = rechts/hinten (Blick von vorne), y 0 = unten .. 1 = oben.
# Lüfter-LEDs am Node CORE, je 8 pro Lüfter, in Port-Reihenfolge:
FAN_X = [0.04, 0.04, 0.04, 0.95, 0.65, 0.35]  # v. unten, v. mitte, v. oben, hinten, oben rechts, oben links
FAN_Y = [0.10, 0.50, 0.90, 0.50, 1.00, 1.00]
RING = 0.03  # Ausdehnung eines Lüfterrings in X
RING_Y = 0.08
X_BOARD, X_AIO, X_RAM, X_GPU = 0.30, 0.50, (0.62, 0.78), 0.50
X_PAD = 0.10  # Controller: reagiert wie die Front (Bass)
METRICS = Metrics()


def fan_positions():
    out = []
    for i in range(LEDS["fans"]):
        a = 2 * math.pi * (i % 8) / 8
        out.append((FAN_X[i // 8] + RING * math.cos(a), FAN_Y[i // 8] + RING_Y * math.sin(a)))
    return out


def aio_positions():
    n = LEDS["aio"]
    return [(X_AIO + RING * math.cos(2 * math.pi * i / n), 0.5 + RING_Y * math.sin(2 * math.pi * i / n)) for i in range(n)]


def parse_color(s):
    s = s.lstrip("#")
    return tuple(int(s[i:i + 2], 16) for i in (0, 2, 4))


def scale(rgb, br):
    return tuple(int(c * br / 255) for c in rgb)


class Board:
    name, rate = "board", 8

    def open(self):
        from gigabyte_b550 import GigabyteIT5702Controller, ZONES
        self.zones = list(ZONES)
        self.c = GigabyteIT5702Controller()
        return self.c.connect()

    def show(self, fx, t):
        r, g, b = fx(t, X_BOARD, 0.5, self.name)
        for z in self.zones:
            self.c.set_zone_color(z, r, g, b, auto_apply=False)
        self.c.apply()

    def close(self):
        self.c.close()


class Strip:
    """USB-HID-Streifen mit mehreren LEDs (Lüfter-Controller, AIO)."""

    def __init__(self, name, rate, factory, positions):
        self.name, self.rate, self.factory, self.positions = name, rate, factory, positions
        self.last_poll = 0.0

    def open(self):
        self.c = self.factory()
        return self.c.connect()

    def show(self, fx, t):
        if self.name == "aio" and time.time() - self.last_poll > 2:
            self.last_poll = time.time()
            METRICS.liquid = self.c.get_status().get("liquid_temp_c", METRICS.liquid)
        self.c.set_leds([fx(t, x, y, self.name) for x, y in self.positions])

    def close(self):
        self.c.close()


class Ram:
    name, rate = "ram", 20

    def open(self):
        from corsair_vengeance import ADDRESSES, Bus
        self.addrs = ADDRESSES
        try:
            self.bus = Bus()
        except (OSError, SystemExit) as e:
            print(f"[-] RAM: {e}")
            return False
        return True

    def show(self, fx, t):
        from corsair_vengeance import set_direct
        n = len(self.addrs) - 1
        for m, addr in enumerate(self.addrs):
            x = X_RAM[0] + (X_RAM[1] - X_RAM[0]) * m / n
            set_direct(self.bus, addr, [fx(t, x, i / (LEDS["ram"] - 1), self.name) for i in range(LEDS["ram"])])

    def close(self):
        self.bus.close()


class Gpu:
    name, rate = "gpu", 4

    def open(self):
        from gigabyte_gpu import GigabyteGpu
        try:
            self.g = GigabyteGpu()
        except (OSError, FileNotFoundError) as e:
            print(f"[-] GPU: {e}")
            return False
        return True

    def show(self, fx, t):
        from gigabyte_gpu import BRIGHTNESS_MAX
        rgb = fx(t, X_GPU, 0.0, self.name)
        self.g.set_all(rgb, BRIGHTNESS_MAX if any(rgb) else 0)

    def close(self):
        self.g.close()


class Pad:
    name, rate = "pad", 30

    def open(self):
        from dualsense import DualSense
        self.ds = DualSense()
        return self.ds.connect()

    def show(self, fx, t):
        self.ds.set_color(fx(t, X_PAD, 0.5, self.name))

    def close(self):
        self.ds.set_color((0, 0, 0))
        self.ds.close()


def build_devices(only):
    from corsair_h150i import CorsairH150iProXT
    from corsair_node_core import CorsairLightingNodeCore
    everything = {
        "board": Board(),
        "fans": Strip("fans", 30, lambda: CorsairLightingNodeCore(led_count=LEDS["fans"]), fan_positions()),
        "aio": Strip("aio", 20, lambda: CorsairH150iProXT(led_count=LEDS["aio"]), aio_positions()),
        "ram": Ram(),
        "gpu": Gpu(),
        "pad": Pad(),
    }
    names = only.split(",") if only else list(everything)
    unknown = [n for n in names if n not in everything]
    if unknown:
        raise SystemExit(f"Unbekannte Geräte: {unknown}. Verfügbar: {list(everything)}")
    opened = []
    for n in names:
        d = everything[n]
        try:
            ok = d.open()
        except Exception as e:
            print(f"[-] {n}: {e}")
            ok = False
        if ok:
            opened.append(d)
    return opened


def run_once(devices, fx):
    errors = []

    def work(d):
        try:
            d.show(fx, 0.0)
        except Exception as e:
            errors.append(f"{d.name}: {e}")

    threads = [threading.Thread(target=work, args=(d,)) for d in devices]
    [t.start() for t in threads]
    [t.join() for t in threads]
    for e in errors:
        print(f"[-] {e}")


def run_loop(devices, fx):
    stop = threading.Event()
    t0 = time.time()

    def work(d):
        period = 1 / d.rate
        while not stop.is_set():
            start = time.time()
            try:
                d.show(fx, start - t0)
            except Exception as e:
                print(f"[-] {d.name}: {e}")
                time.sleep(1)
            stop.wait(max(0, period - (time.time() - start)))

    threads = [threading.Thread(target=work, args=(d,), daemon=True) for d in devices]
    [t.start() for t in threads]
    try:
        while True:
            time.sleep(0.5)
    except KeyboardInterrupt:
        stop.set()
        [t.join(timeout=2) for t in threads]


def main():
    ap = argparse.ArgumentParser()
    sub = ap.add_subparsers(dest="cmd", required=True)

    def common(p, color_required=False):
        p.add_argument("--only", help="Kommagetrennt: board,fans,aio,ram,gpu")
        p.add_argument("--brightness", type=int, default=255, help="0-255")

    common(sub.add_parser("devices"))
    p = sub.add_parser("set"); common(p); p.add_argument("--color", required=True)
    common(sub.add_parser("off"))
    p = sub.add_parser("effect"); common(p)
    p.add_argument("name", choices=effects.NAMES)
    p.add_argument("--color", help="RRGGBB (static, breathe, comet)")
    p.add_argument("--speed", type=float, default=0.3, help="Geschwindigkeit (Zyklen pro Sekunde)")
    a = ap.parse_args()

    br = max(0, min(255, a.brightness))
    devices = build_devices(a.only)
    if not devices:
        sys.exit("Keine Geräte verfügbar.")
    try:
        if a.cmd == "devices":
            print("Verbunden:", ", ".join(d.name for d in devices))
            return
        if a.cmd == "off":
            base = effects.static((0, 0, 0))
        elif a.cmd == "set":
            base = effects.static(parse_color(a.color))
        else:
            color = parse_color(a.color) if a.color else None
            base = effects.make(a.name, color, a.speed, METRICS)
            METRICS.start(effects.NEEDS.get(a.name, set()))
        fx = lambda t, x, y, dev: scale(base(t, x, y, dev), br)
        if a.cmd == "effect":
            print("Effekt läuft, Strg+C zum Beenden.")
            run_loop(devices, fx)
            METRICS.stop()
            run_once(devices, lambda t, x, y, dev: (0, 0, 0))
        else:
            run_once(devices, fx)
            print("ok")
    finally:
        for d in devices:
            try:
                d.close()
            except Exception:
                pass


if __name__ == "__main__":
    main()
