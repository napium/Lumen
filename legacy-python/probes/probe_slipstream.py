import hid
import ctypes
from ctypes import wintypes
import time

hid_dll = ctypes.WinDLL("hid.dll")
k32 = ctypes.WinDLL("kernel32.dll")

GENERIC_READ = 0x80000000
GENERIC_WRITE = 0x40000000
FILE_SHARE_READ = 0x00000001
FILE_SHARE_WRITE = 0x00000002
OPEN_EXISTING = 3


def open_win_handle(path_bytes: bytes):
    return k32.CreateFileW(
        path_bytes.decode("utf-8"),
        GENERIC_READ | GENERIC_WRITE,
        FILE_SHARE_READ | FILE_SHARE_WRITE,
        None,
        OPEN_EXISTING,
        0,
        None,
    )


def set_out(handle, pkt: bytes) -> bool:
    buf = (ctypes.c_ubyte * len(pkt))(*pkt)
    return bool(hid_dll.HidD_SetOutputReport(handle, buf, len(pkt)))


def get_in(handle, report_id: int, size: int = 64):
    buf = (ctypes.c_ubyte * size)()
    buf[0] = report_id
    ok = hid_dll.HidD_GetInputReport(handle, buf, size)
    return bool(ok), bytes(buf)


def main():
    devices = hid.enumerate(0x1B1C, 0x0A40)
    col05 = next(d for d in devices if d["usage_page"] == 0xFF42 and d["usage"] == 0x0001)
    col06 = next(d for d in devices if d["usage_page"] == 0xFF42 and d["usage"] == 0x0002)

    h5 = hid.device()
    h5.open_path(col05["path"])
    h5.set_nonblocking(1)
    h6 = hid.device()
    h6.open_path(col06["path"])
    h6.set_nonblocking(1)

    win5 = open_win_handle(col05["path"])
    _, init_in = get_in(win5, 0x01, 64)

    # Flush any pending reads
    while h5.read(64): pass
    while h6.read(64): pass

    print("Scanning pkt[1] = 0x00..0x30 with pkt[0]=0x02 (and pkt[2]=0x02,0x01,0x00)...")
    for b1 in range(0x00, 0x31):
        for b2 in (0x00, 0x01, 0x02, 0x0D, 0x12):
            pkt = bytearray(64)
            pkt[0] = 0x02
            pkt[1] = b1
            pkt[2] = b2
            pkt[3] = 0x01
            set_out(win5, bytes(pkt))
            time.sleep(0.005)
            r5 = h5.read(64)
            r6 = h6.read(64)
            if r5 or r6:
                print(f"  [!] HIT b1=0x{b1:02X} b2=0x{b2:02X}: r5={bytes(r5[:16]).hex(' ') if r5 else '[]'} | r6={bytes(r6[:16]).hex(' ') if r6 else '[]'}")

    _, end_in = get_in(win5, 0x01, 64)
    if end_in != init_in:
        print("get_in changed to:", end_in[:32].hex(" "))
    else:
        print("Done, no r5/r6 hits and get_in unchanged.")

    k32.CloseHandle(win5)
    h5.close()
    h6.close()


if __name__ == "__main__":
    main()
