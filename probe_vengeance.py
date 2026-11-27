"""Liest Geräteinfo der Corsair-DRAM-Controller (nur Lesen/Info-Anforderung)."""
from corsair_vengeance import ADDRESSES, Bus, crc8, REG_BINARY_START, REG_GET_CHECKSUM, REG_STATUS

REG_GET_DEVICE_INFO = 0x61
REG_GET_BINARY_DATA = 0x40

bus = Bus()
try:
    for addr in ADDRESSES:
        bus.write(addr, REG_GET_DEVICE_INFO, 0x00)
        bus.write(addr, REG_BINARY_START, 0x00)
        d = [bus.read(addr, REG_GET_BINARY_DATA) for _ in range(32)]
        crc = bus.read(addr, REG_GET_CHECKSUM)
        print(f"0x{addr:02X} status=0x{bus.read(addr, REG_STATUS):02X} crc {'ok' if crc == crc8(d) else 'MISMATCH'}")
        print("  ", " ".join(f"{b:02X}" for b in d))
        print(f"   VID=0x{d[1]:02X}{d[0]:02X} PID=0x{d[3]:02X}{d[2]:02X} FW={d[9]}.{d[8]}.{(d[11] << 8) | d[10]} proto={d[28]}")
finally:
    bus.close()
