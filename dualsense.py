"""Sony DualSense (PS5) Lightbar + Spieler-LEDs über USB (VID 054C, PID 0CE6).

  python dualsense.py set --color FF0055 [--brightness 255]
  python dualsense.py off
Output-Report 0x02 (63 Byte, Layout wie hid-playstation): [1] valid_flag0, [2] valid_flag1 (0x04 Lightbar, 0x10 Spieler-LEDs),
[39] valid_flag2 (0x02 Lightbar-Setup), [42] lightbar_setup, [43] led_brightness, [44] player_leds, [45..47] R G B.
"""
import argparse

import hid

VID, PID = 0x054C, 0x0CE6


class DualSense:
    def __init__(self):
        self.dev = None

    def connect(self):
        info = next((d for d in hid.enumerate(VID, PID)), None)
        if not info:
            print("[-] DualSense nicht gefunden (per USB verbinden)")
            return False
        self.dev = hid.device()
        self.dev.open_path(info["path"])
        print(f"[+] Verbunden mit {info['product_string']}")
        return True

    def set_color(self, rgb, player_leds=0):
        buf = bytearray(63)
        buf[0] = 0x02
        buf[2] = 0x04 | 0x10
        buf[39] = 0x02
        buf[42] = 0x02  # Standard-Blau-Animation beim Start abschalten
        buf[44] = player_leds & 0x1F
        buf[45], buf[46], buf[47] = rgb
        return self.dev.write(bytes(buf)) > 0

    def set_leds(self, colors):
        return self.set_color(colors[0])

    def close(self):
        if self.dev:
            self.dev.close()
            self.dev = None


def main():
    ap = argparse.ArgumentParser()
    sub = ap.add_subparsers(dest="cmd", required=True)
    p = sub.add_parser("set")
    p.add_argument("--color", required=True)
    p.add_argument("--brightness", type=int, default=255)
    sub.add_parser("off")
    a = ap.parse_args()
    ds = DualSense()
    if not ds.connect():
        return
    if a.cmd == "off":
        rgb = (0, 0, 0)
    else:
        c = a.color.lstrip("#")
        rgb = tuple(int(int(c[i:i + 2], 16) * a.brightness / 255) for i in (0, 2, 4))
    print("ok" if ds.set_color(rgb) else "[-] Schreiben fehlgeschlagen")
    ds.close()


if __name__ == "__main__":
    main()
