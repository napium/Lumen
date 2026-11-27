"""Read-only SMBus scan (AMD FCH, PIIX4) via PawnIO. Probes 0x50-0x5F for RAM SPD/RGB controllers.

Voraussetzung: PawnIO installiert (winget install namazso.PawnIO), Python als Administrator starten.
"""
import ctypes
import os
import struct
import sys
from ctypes import wintypes

HERE = os.path.dirname(os.path.abspath(__file__))
MODULE = os.path.join(HERE, "pawnio", "SmbusPIIX4.bin")
DLL_PATHS = [
    r"C:\Program Files\PawnIO\PawnIOLib.dll",
    os.path.join(HERE, "pawnio", "PawnIOLib.dll"),
]

I2C_READ, I2C_WRITE = 1, 0
PROTO_BYTE_DATA = 2
MUTEX_NAME = "Global\\Access_SMBUS.HTP.Method"


class PawnIO:
    def __init__(self, module_path):
        dll = next((p for p in DLL_PATHS if os.path.exists(p)), None)
        if not dll:
            sys.exit("PawnIOLib.dll nicht gefunden. Installiere PawnIO: winget install namazso.PawnIO")
        self.lib = ctypes.WinDLL(dll)
        self.h = ctypes.c_void_p()
        self._check(self.lib.pawnio_open(ctypes.byref(self.h)), "open")
        blob = open(module_path, "rb").read()
        self._check(self.lib.pawnio_load(self.h, blob, ctypes.c_size_t(len(blob))), "load")
        k32 = ctypes.WinDLL("kernel32", use_last_error=True)
        k32.CreateMutexW.restype = wintypes.HANDLE
        k32.CreateMutexW.argtypes = [wintypes.LPVOID, wintypes.BOOL, wintypes.LPCWSTR]
        self.k32 = k32
        self.mutex = k32.CreateMutexW(None, False, MUTEX_NAME)

    @staticmethod
    def _check(hr, what):
        if hr < 0:
            raise OSError(f"PawnIO {what} fehlgeschlagen: HRESULT 0x{hr & 0xFFFFFFFF:08X}")

    def execute(self, name, args=(), out_cells=0):
        inp = (ctypes.c_uint64 * max(len(args), 1))(*[a & 0xFFFFFFFFFFFFFFFF for a in args])
        out = (ctypes.c_uint64 * max(out_cells, 1))()
        ret = ctypes.c_size_t()
        hr = self.lib.pawnio_execute(
            self.h, name.encode(), inp, ctypes.c_size_t(len(args)),
            out, ctypes.c_size_t(out_cells), ctypes.byref(ret),
        )
        return hr, list(out)[: ret.value]

    def locked(self, name, args=(), out_cells=0):
        self.k32.WaitForSingleObject(self.mutex, 2000)
        try:
            return self.execute(name, args, out_cells)
        finally:
            self.k32.ReleaseMutex(self.mutex)

    def close(self):
        self.lib.pawnio_close(self.h)


def main():
    if not os.path.exists(MODULE):
        sys.exit(f"Modul fehlt: {MODULE}")
    p = PawnIO(MODULE)
    try:
        hr, out = p.execute("ioctl_identity", (), 3)
        if hr < 0:
            sys.exit(f"identity fehlgeschlagen: 0x{hr & 0xFFFFFFFF:08X}")
        print(f"Controller: {struct.pack('<Q', out[0]).rstrip(chr(0).encode()).decode(errors='replace')}  "
              f"IO-Basis: 0x{out[1]:X}  PCI-IDs: 0x{out[2]:016X}")
        print("Scan 0x50-0x5F (nur Lesezugriff):")
        for addr in range(0x50, 0x60):
            hr, out = p.locked("ioctl_smbus_xfer", (addr, I2C_READ, 0x00, PROTO_BYTE_DATA), 1)
            if hr >= 0:
                print(f"  0x{addr:02X}: antwortet (Reg 0x00 = 0x{out[0] & 0xFF:02X})" if out else f"  0x{addr:02X}: antwortet")
    finally:
        p.close()


if __name__ == "__main__":
    main()
