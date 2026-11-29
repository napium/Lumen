import ctypes
import time

import hid

hid_dll = ctypes.WinDLL("hid.dll")
k32 = ctypes.WinDLL("kernel32.dll")
k32.CreateFileW.restype = ctypes.c_void_p
k32.CloseHandle.argtypes = [ctypes.c_void_p]
hid_dll.HidD_SetOutputReport.argtypes = [ctypes.c_void_p, ctypes.c_void_p, ctypes.c_ulong]

RIDS = (0x01, 0x02, 0x08, 0x09)


def open_handle(path: bytes):
    return k32.CreateFileW(path.decode(), 0xC0000000, 3, None, 3, 0, None)


def set_out(handle, pkt: bytes) -> bool:
    buf = (ctypes.c_ubyte * len(pkt))(*pkt)
    return bool(hid_dll.HidD_SetOutputReport(handle, buf, len(pkt)))


def main():
    devs = hid.enumerate(0x1B1C, 0x0A40)
    readers = []
    for d in devs:
        if d["usage_page"] in (0xFF42, 0xFF58):
            h = hid.device()
            h.open_path(d["path"])
            h.set_nonblocking(1)
            readers.append((d, h))
    writers = [(d, open_handle(d["path"])) for d, _ in readers if d["usage"] == 1]

    for wd, wh in writers:
        ok_any = 0
        for rid in RIDS:
            for cmd in (0x02, 0x01, 0x07, 0x09, 0x0D):
                for prop in (0x00, 0x01, 0x02, 0x03, 0x0F, 0x11):
                    for _, h in readers:
                        while h.read(64):
                            pass
                    pkt = bytearray(64)
                    pkt[0], pkt[1], pkt[2] = rid, cmd, prop
                    if not set_out(wh, bytes(pkt)):
                        continue
                    ok_any += 1
                    time.sleep(0.02)
                    for rd, h in readers:
                        r = h.read(64)
                        if r:
                            print(
                                f"HIT write@0x{wd['usage_page']:04X} rid={rid:02X} cmd={cmd:02X} "
                                f"prop={prop:02X} -> read@0x{rd['usage_page']:04X}/{rd['usage']}: "
                                f"{bytes(r[:24]).hex(' ')}"
                            )
        print(f"0x{wd['usage_page']:04X}: {ok_any} accepted writes")

    for _, h in readers:
        h.close()
    for _, wh in writers:
        k32.CloseHandle(wh)


if __name__ == "__main__":
    main()
