"""Bragi-Probe für das Virtuoso SE hinter dem Slipstream-Dongle (VID 1B1C, PID 0A40), Format wie in HeadsetControl.

Request (Report 0x02, 64 Byte): [0x02, target(0x09 Headset|0x08 Dongle), cmd(1=SET,2=GET), property, 0, value LE...]
Reply (Report 0x01): [0x01, from(1=Headset), cmd, status(0=ok,5=keine Property,9=verweigert), value LE...]
Nur lesend (GET). Properties: 02 Helligkeit, 03 Modus, 0D/0E Sleep, 0F Akku (Promille), 10 Ladestatus.
"""
import ctypes
import time

import hid

hid_dll = ctypes.WinDLL("hid.dll")
k32 = ctypes.WinDLL("kernel32.dll")
k32.CreateFileW.restype = ctypes.c_void_p
k32.CloseHandle.argtypes = [ctypes.c_void_p]
hid_dll.HidD_SetOutputReport.argtypes = [ctypes.c_void_p, ctypes.c_void_p, ctypes.c_ulong]

PROPS = {0x02: "Helligkeit", 0x03: "Modus", 0x0D: "Sleep an", 0x0E: "Sleep ms", 0x0F: "Akku", 0x10: "Laden"}


def main():
    devs = [d for d in hid.enumerate(0x1B1C, 0x0A40) if d["usage_page"] in (0xFF42, 0xFF58)]
    readers = []
    for d in devs:
        r = hid.device()
        r.open_path(d["path"])
        r.set_nonblocking(1)
        readers.append((f"{d['usage_page']:04X}/{d['usage']}", r))
    dev = next(d for d in devs if d["usage_page"] == 0xFF42 and d["usage"] == 1)
    h = k32.CreateFileW(dev["path"].decode(), 0xC0000000, 3, None, 3, 0, None)

    for target in (0x09, 0x08):
        for prop, name in PROPS.items():
            for _, rd in readers:
                while rd.read(64):
                    pass
            pkt = bytearray(64)
            pkt[0], pkt[1], pkt[2], pkt[3] = 0x02, target, 0x02, prop
            buf = (ctypes.c_ubyte * 64)(*pkt)
            t0 = time.time()
            ok = hid_dll.HidD_SetOutputReport(h, buf, 64)
            dt = time.time() - t0
            replies = []
            for _ in range(40):
                time.sleep(0.01)
                for rn, rd in readers:
                    r = rd.read(64)
                    while r and r[0] == 0x0E:  # unaufgeforderte Lautstärke-Events
                        r = rd.read(64)
                    if r:
                        replies.append(f"{rn}: {bytes(r[:12]).hex(' ')}")
                if replies:
                    break
            print(f"target={target:02X} {name:11s} write={'ok' if ok else 'FAIL'} ({dt:.2f}s) reply={replies}")
    for _, rd in readers:
        rd.close()
    k32.CloseHandle(h)


if __name__ == "__main__":
    main()
