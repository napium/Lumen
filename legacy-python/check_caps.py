import hid
import ctypes
from ctypes import wintypes

# Windows HIDP_CAPS via hid.dll
hid_dll = ctypes.WinDLL("hid.dll")
kernel32 = ctypes.WinDLL("kernel32.dll")

class HIDP_CAPS(ctypes.Structure):
    _fields_ = [
        ("Usage", wintypes.USHORT),
        ("UsagePage", wintypes.USHORT),
        ("InputReportByteLength", wintypes.USHORT),
        ("OutputReportByteLength", wintypes.USHORT),
        ("FeatureReportByteLength", wintypes.USHORT),
        ("Reserved", wintypes.USHORT * 17),
        ("NumberLinkCollectionNodes", wintypes.USHORT),
        ("NumberInputButtonCaps", wintypes.USHORT),
        ("NumberInputValueCaps", wintypes.USHORT),
        ("NumberInputDataIndices", wintypes.USHORT),
        ("NumberOutputButtonCaps", wintypes.USHORT),
        ("NumberOutputValueCaps", wintypes.USHORT),
        ("NumberOutputDataIndices", wintypes.USHORT),
        ("NumberFeatureButtonCaps", wintypes.USHORT),
        ("NumberFeatureValueCaps", wintypes.USHORT),
        ("NumberFeatureDataIndices", wintypes.USHORT),
    ]

GENERIC_READ = 0x80000000
GENERIC_WRITE = 0x40000000
FILE_SHARE_READ = 0x00000001
FILE_SHARE_WRITE = 0x00000002
OPEN_EXISTING = 3
INVALID_HANDLE_VALUE = wintypes.HANDLE(-1).value


def get_caps(path_bytes: bytes):
    path_str = path_bytes.decode("utf-8")
    handle = kernel32.CreateFileW(
        path_str,
        0,  # Query metadata without exclusive R/W
        FILE_SHARE_READ | FILE_SHARE_WRITE,
        None,
        OPEN_EXISTING,
        0,
        None
    )
    if handle == INVALID_HANDLE_VALUE:
        return None
    ppd = ctypes.c_void_p()
    caps = HIDP_CAPS()
    if hid_dll.HidD_GetPreparsedData(handle, ctypes.byref(ppd)):
        hid_dll.HidP_GetCaps(ppd, ctypes.byref(caps))
        hid_dll.HidD_FreePreparsedData(ppd)
    kernel32.CloseHandle(handle)
    return caps


def main():
    devices = hid.enumerate(0x1B1C, 0x0A40)
    for d in devices:
        caps = get_caps(d["path"])
        if caps:
            print(
                f"UsagePage=0x{caps.UsagePage:04X} Usage=0x{caps.Usage:04X} | "
                f"In={caps.InputReportByteLength} Out={caps.OutputReportByteLength} Feat={caps.FeatureReportByteLength} | "
                f"Path={d['path'].decode()}"
            )


if __name__ == "__main__":
    main()
