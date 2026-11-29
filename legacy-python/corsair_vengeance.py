"""Corsair Vengeance RGB Pro (DRAM) via SMBus/PawnIO. Statische Farbe per Effekt-Konfiguration.

Protokoll nach OpenRGB (CorsairDRAMController). Als Administrator ausführen.
  python corsair_vengeance.py set --color 00E5FF [--brightness 255]
  python corsair_vengeance.py off
"""
import argparse
import os
import sys
import time

from smbus_scan import MODULE, PawnIO, I2C_READ, I2C_WRITE

ADDRESSES = (0x58, 0x59, 0x5A, 0x5B)
PROTO_BYTE_DATA = 2

REG_RESET_BUFFER = 0x0B
REG_SET_BINARY_DATA = 0x20
REG_BINARY_START = 0x21
REG_STATUS = 0x30
REG_GET_CHECKSUM = 0x42
REG_WRITE_CONFIGURATION = 0x82
ID_EFFECT_CONFIGURATION = 1
MODE_STATIC = 0x10


def crc8(data):
    crc = 0
    for b in data:
        crc ^= b
        for _ in range(8):
            crc = ((crc << 1) ^ 0x07) & 0xFF if crc & 0x80 else (crc << 1) & 0xFF
    return crc


class Bus:
    def __init__(self):
        self.p = PawnIO(MODULE)

    def write(self, addr, reg, val):
        hr, _ = self.p.locked("ioctl_smbus_xfer", (addr, I2C_WRITE, reg, PROTO_BYTE_DATA, val), 0)
        if hr < 0:
            raise OSError(f"Write 0x{addr:02X} Reg 0x{reg:02X} fehlgeschlagen: 0x{hr & 0xFFFFFFFF:08X}")

    def read(self, addr, reg):
        hr, out = self.p.locked("ioctl_smbus_xfer", (addr, I2C_READ, reg, PROTO_BYTE_DATA), 1)
        if hr < 0 or not out:
            raise OSError(f"Read 0x{addr:02X} Reg 0x{reg:02X} fehlgeschlagen: 0x{hr & 0xFFFFFFFF:08X}")
        return out[0] & 0xFF

    def close(self):
        self.p.close()


def wait_ready(bus, addr):
    # Das Modul NAKt, solange es die Konfiguration übernimmt
    for _ in range(20):
        time.sleep(0.02)
        try:
            if bus.read(addr, REG_STATUS) & 0x08 == 0:
                return True
        except OSError:
            pass
    return False


REG_COLOR_BLOCK_1 = 0x31
PROTO_BLOCK_DATA = 5


def set_direct(bus, addr, colors):
    """colors: Liste von 10 (r, g, b). Direct-Mode (Protokoll 4+), ein 32-Byte-Block-Write."""
    pkt = [len(colors)] + [c for rgb in colors for c in rgb]
    pkt.append(crc8(pkt))
    block = bytes([len(pkt)] + pkt).ljust(40, b"\0")
    cells = [int.from_bytes(block[i:i + 8], "little") for i in range(0, 40, 8)]
    hr, _ = bus.p.locked("ioctl_smbus_xfer", (addr, I2C_WRITE, REG_COLOR_BLOCK_1, PROTO_BLOCK_DATA, *cells), 0)
    if hr < 0:
        raise OSError(f"Direct-Write 0x{addr:02X} fehlgeschlagen: 0x{hr & 0xFFFFFFFF:08X}")


def set_static(bus, addr, r, g, b, brightness=255):
    data = [MODE_STATIC, 0x00, 0x01, 0x00, r, g, b, brightness, r, g, b, brightness] + [0] * 8
    bus.write(addr, REG_RESET_BUFFER, 0x00)
    bus.write(addr, REG_BINARY_START, 0x00)
    for byte in data:
        bus.write(addr, REG_SET_BINARY_DATA, byte)
    if bus.read(addr, REG_GET_CHECKSUM) != crc8(data):
        raise OSError(f"0x{addr:02X}: CRC-Abweichung, Konfiguration nicht übernommen")
    bus.write(addr, REG_WRITE_CONFIGURATION, ID_EFFECT_CONFIGURATION)
    wait_ready(bus, addr)


def main():
    ap = argparse.ArgumentParser()
    sub = ap.add_subparsers(dest="cmd", required=True)
    s = sub.add_parser("set")
    s.add_argument("--color", required=True, help="RRGGBB")
    s.add_argument("--brightness", type=int, default=255)
    sub.add_parser("off")
    args = ap.parse_args()

    if args.cmd == "off":
        r = g = b = 0
    else:
        brightness = max(0, min(255, args.brightness))
        c = args.color.lstrip("#")
        r, g, b = (int(c[i:i + 2], 16) * brightness // 255 for i in (0, 2, 4))

    bus = Bus()
    try:
        for addr in ADDRESSES:
            try:
                set_direct(bus, addr, [(r, g, b)] * 10)
                print(f"0x{addr:02X}: ok")
            except OSError as e:
                print(e, file=sys.stderr)
    finally:
        bus.close()


if __name__ == "__main__":
    main()
