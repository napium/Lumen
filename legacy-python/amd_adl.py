"""AMD-GPU-I2C über ADL (atiadlxx.dll): Adapter-Liste und I2C-Zugriff (wie OpenRGB i2c_smbus_amdadl)."""
import ctypes
import re
from ctypes import c_char_p, c_int, c_size_t, c_void_p

ADL_OK = 0
ACTION_READ, ACTION_WRITE = 1, 2
ADAPTER_INFO_SIZE = 1572


class ADLI2C(ctypes.Structure):
    _fields_ = [
        ("iSize", c_int), ("iLine", c_int), ("iAddress", c_int), ("iOffset", c_int),
        ("iAction", c_int), ("iSpeed", c_int), ("iDataSize", c_int), ("pcData", c_char_p),
    ]


_ALLOC = ctypes.WINFUNCTYPE(c_void_p, c_int)
_malloc_fn = ctypes.cdll.msvcrt.malloc
_malloc_fn.restype = c_void_p
_malloc_fn.argtypes = [c_size_t]


@_ALLOC
def _alloc(size):
    return _malloc_fn(size)


class AdlGpu:
    def __init__(self):
        self.lib = ctypes.WinDLL("atiadlxx.dll")
        self.ctx = c_void_p()
        if self.lib.ADL2_Main_Control_Create(_alloc, 1, ctypes.byref(self.ctx)) != ADL_OK:
            raise OSError("ADL2_Main_Control_Create fehlgeschlagen")

    def adapters(self):
        n = c_int()
        self.lib.ADL2_Adapter_NumberOfAdapters_Get(self.ctx, ctypes.byref(n))
        buf = ctypes.create_string_buffer(ADAPTER_INFO_SIZE * n.value)
        # Struktur beginnt mit iSize; wird vom Treiber nicht gesetzt erwartet
        if self.lib.ADL2_Adapter_AdapterInfo_Get(self.ctx, buf, c_int(len(buf))) != ADL_OK:
            raise OSError("ADL2_Adapter_AdapterInfo_Get fehlgeschlagen")
        out = []
        for i in range(n.value):
            raw = buf.raw[i * ADAPTER_INFO_SIZE:(i + 1) * ADAPTER_INFO_SIZE]
            idx = int.from_bytes(raw[4:8], "little")
            bus, dev, fn, ven = (int.from_bytes(raw[264 + 4 * k:268 + 4 * k], "little") for k in range(4))
            name = raw[280:536].split(b"\0")[0].decode(errors="replace")
            pnp = raw[1312:1568].split(b"\0")[0].decode(errors="replace")
            out.append({"index": idx, "bus": bus, "dev": dev, "fn": fn, "vendor": ven, "name": name, "pnp": pnp})
        return out

    def i2c(self, adapter, addr, action, data, line=1, offset=0, size=None):
        n = size if size is not None else len(data)
        buf = ctypes.create_string_buffer(bytes(data).ljust(max(n, 1), b"\0"), max(n, 1))
        req = ADLI2C(ctypes.sizeof(ADLI2C), line, addr << 1, offset, action, 100, n, ctypes.cast(buf, c_char_p))
        rc = self.lib.ADL2_Display_WriteAndReadI2C(self.ctx, adapter, ctypes.byref(req))
        return rc, buf.raw[:n]

    def write(self, adapter, addr, data, line=1):
        return self.i2c(adapter, addr, ACTION_WRITE, data, line)[0]

    def read(self, adapter, addr, n, line=1, offset=0):
        return self.i2c(adapter, addr, ACTION_READ, b"\0" * n, line, offset, n)

    def close(self):
        self.lib.ADL2_Main_Control_Destroy(self.ctx)


def pnp_ids(pnp):
    m = re.search(r"VEN_([0-9A-F]{4}).*DEV_([0-9A-F]{4}).*SUBSYS_([0-9A-F]{4})([0-9A-F]{4})", pnp.upper())
    return m.groups() if m else None
