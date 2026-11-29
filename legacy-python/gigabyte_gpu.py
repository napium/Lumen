"""Gigabyte Radeon RX 7800 XT Gaming OC (RGB Fusion 2 GPU, I2C 0x62) über AMD ADL.

Protokoll nach OpenRGB (GigabyteRGBFusion2GPUController). Ohne 'save' bleibt die Farbe nicht über Neustarts erhalten.
  python gigabyte_gpu.py info
  python gigabyte_gpu.py set --color 00E5FF [--brightness 255]
  python gigabyte_gpu.py off
  python gigabyte_gpu.py save      # aktuelle Einstellung dauerhaft im Controller speichern
"""
import argparse
import sys
import time

from amd_adl import AdlGpu, pnp_ids

ADDR = 0x62
ZONES = 5
MODE_STATIC = 0x01
REG_COLOR, REG_MODE, REG_COLOR_LEFT_MID, REG_COLOR_RIGHT = 0x40, 0x88, 0xB0, 0xB1
BRIGHTNESS_MAX = 0x63
SUBSYS_7800XT_GAMING_OC = ("1002", "747E", "2413", "1458")


class GigabyteGpu:
    def __init__(self):
        self.adl = AdlGpu()
        self.adapter = self._find_adapter()
        self.zone_color = [(0, 0, 0)] * 4

    def _find_adapter(self):
        for a in self.adl.adapters():
            if pnp_ids(a["pnp"]) != SUBSYS_7800XT_GAMING_OC:
                continue
            for _ in range(60):
                self.adl.write(a["index"], ADDR, bytes([0xAB] + [0] * 7))
                rc, d = self.adl.read(a["index"], ADDR, 4)
                if rc == 0 and d[0] == 0xAB and d[1:4] != b"\xab\xab\xab":
                    self.version = d
                    return a["index"]
                time.sleep(0.05)
        raise OSError("RGB-Fusion2-Controller (0x62) auf keinem ADL-Adapter gefunden")

    def _w(self, pkt):
        # Der ADL-I2C-Zugriff schlägt direkt nach einer Leseabfrage zeitweise fehl, daher Wiederholungen
        for _ in range(100):
            if self.adl.write(self.adapter, ADDR, bytes(pkt)) == 0:
                return
            time.sleep(0.03)
        raise OSError(f"I2C-Write fehlgeschlagen: {bytes(pkt).hex()}")

    def set_static(self, zone, rgb, brightness=BRIGHTNESS_MAX):
        if zone < 4:
            self.zone_color[zone] = rgb
        self._w([REG_MODE, MODE_STATIC, 0x02, brightness, 0x00, zone + 1, 0, 0])
        if zone < 2:
            c0, c1 = self.zone_color[0], self.zone_color[1]
            self._w([REG_COLOR_LEFT_MID, MODE_STATIC, *c0, *c1])
        elif zone == 2:
            self._w([REG_COLOR_RIGHT, MODE_STATIC, *self.zone_color[2], 0, 0, 0])
        else:
            self._w([REG_COLOR, *rgb, zone + 1, 0, 0, 0])

    def set_all(self, rgb, brightness=BRIGHTNESS_MAX):
        for z in range(ZONES):
            self.set_static(z, rgb, brightness)

    def save(self):
        self._w([0xAA] + [0] * 7)

    def close(self):
        self.adl.close()


def main():
    ap = argparse.ArgumentParser()
    sub = ap.add_subparsers(dest="cmd", required=True)
    s = sub.add_parser("set")
    s.add_argument("--color", required=True, help="RRGGBB")
    s.add_argument("--brightness", type=int, default=255, help="0-255")
    for n in ("info", "off", "save"):
        sub.add_parser(n)
    a = ap.parse_args()

    gpu = GigabyteGpu()
    try:
        if a.cmd == "info":
            print(f"ADL-Adapter {gpu.adapter}, Controller-Antwort: {gpu.version.hex()}")
        elif a.cmd == "off":
            gpu.set_all((0, 0, 0), 0)
        elif a.cmd == "set":
            c = a.color.lstrip("#")
            rgb = tuple(int(c[i:i + 2], 16) for i in (0, 2, 4))
            gpu.set_all(rgb, max(0, min(255, a.brightness)) * BRIGHTNESS_MAX // 255)
        elif a.cmd == "save":
            gpu.save()
        print("ok")
    except OSError as e:
        sys.exit(str(e))
    finally:
        gpu.close()


if __name__ == "__main__":
    main()
