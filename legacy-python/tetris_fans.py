"""Tetris-Bot auf den 3 Frontlüftern (je 8 LEDs im Ring -> 3x3-Umfang): Spielfeld 3 breit x 9 hoch.
Die Mitte jedes Lüfters hat keine LED (Steine dort sind unsichtbar). Beenden mit Strg+C.

  python tetris_fans.py [--fps 6] [--brightness 200] [--mirror] [--shift N]
"""
import argparse
import time

import tetris_ram as T
from corsair_node_core import CorsairLightingNodeCore

T.W, T.H = 3, 9
T.ROTS = {k: [r for r in T.rotations(v) if max(x for x, _ in r) < T.W] for k, v in T.SHAPES.items()}

# LED k eines Rings -> Zelle (x, y) im 3x3-Block, im Uhrzeigersinn ab oben rechts (LED 0 ~ 1:30 Uhr)
RING = [(2, 0), (2, 1), (2, 2), (1, 2), (0, 2), (0, 1), (0, 0), (1, 0)]
FAN_BLOCK = [2, 1, 0]  # Fan von oben nach unten -> LED-Block am Node CORE


class FanDisplay:
    def __init__(self, brightness, mirror, shift):
        self.br = brightness
        self.c = CorsairLightingNodeCore(led_count=48)
        self.c.connect()
        self.ring = [(2 - x if mirror else x, y) for x, y in (RING[(k + shift) % 8] for k in range(8))]

    def show(self, grid):
        px = [(0, 0, 0)] * 48
        for f, block in enumerate(FAN_BLOCK):
            for k, (x, y) in enumerate(self.ring):
                c = grid[3 * f + y][x] or (0, 0, 0)
                px[block * 8 + k] = tuple(v * self.br // 255 for v in c)
        self.c.set_leds(px)

    def close(self):
        self.show([[None] * T.W for _ in range(T.H)])
        self.c.close()


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--fps", type=float, default=6)
    ap.add_argument("--brightness", type=int, default=200)
    ap.add_argument("--mirror", action="store_true", help="Ring gegen den Uhrzeigersinn")
    ap.add_argument("--shift", type=int, default=0, help="Ring-Startpunkt verschieben")
    a = ap.parse_args()
    disp = FanDisplay(max(0, min(255, a.brightness)), a.mirror, a.shift)
    delay = 1 / a.fps
    try:
        while True:
            lines = T.play(disp, delay)
            print(f"Game over - {lines} Linien")
            for _ in range(3):
                disp.show([[(255, 0, 0)] * T.W for _ in range(T.H)])
                time.sleep(0.3)
                disp.show([[None] * T.W for _ in range(T.H)])
                time.sleep(0.3)
    except KeyboardInterrupt:
        pass
    finally:
        disp.close()


if __name__ == "__main__":
    main()
