"""Read-Only Hardware-Discovery für SpectraSync (für maßgeschneiderte Builds auf neuen PCs).

Sammelt ohne Schreibzugriffe:
  - USB-HID-Geräte bekannter RGB-Hersteller (VID/PID, Name, UsagePage/Usage, Interface)
  - Mainboard & GPUs (inkl. PCI VEN/DEV/SUBSYS für ADL/NVAPI)
  - RAM-Module & SMBus-Controller (falls PawnIO installiert ist)
  - Konkurrierende RGB-Dienste

Ausführung: python scripts/discover_hardware.py [--json]
"""
import argparse
import json
import os
import platform
import subprocess

KNOWN_VENDORS = {
    0x1B1C: "Corsair",
    0x048D: "Gigabyte (ITE)",
    0x0B05: "ASUS Aura",
    0x1462: "MSI Mystic Light",
    0x26CE: "ASRock Polychrome",
    0x1E71: "NZXT",
    0x0CF2: "Lian Li",
    0x1532: "Razer",
    0x046D: "Logitech",
    0x054C: "Sony DualSense",
    0x1038: "SteelSeries",
    0x2516: "Cooler Master",
    0x0C70: "Aquacomputer",
    0x31E3: "Wooting",
    0xCB00: "0xCB (QMK/Vial)",
}

CONFLICTING_SERVICES = [
    "CorsairService", "CorsairDeviceControlService", "LightingService",
    "AsusCertService", "RGBFusion", "LEDKeeper2", "NZXT CAM", "L-Connect",
]


def ps_json(cmd):
    try:
        out = subprocess.check_output(
            ["powershell", "-NoProfile", "-Command", f"{cmd} | ConvertTo-Json -Depth 3"],
            stderr=subprocess.DEVNULL, text=True, timeout=10,
        ).strip()
        if not out:
            return []
        data = json.loads(out)
        return data if isinstance(data, list) else [data]
    except Exception:
        return []


def scan_hid():
    try:
        import hid
    except ImportError:
        return {"error": "Python-Paket 'hid' fehlt (pip install hidapi)"}
    found = []
    seen = set()
    for d in hid.enumerate():
        vid, pid = d.get("vendor_id", 0), d.get("product_id", 0)
        key = (vid, pid, d.get("interface_number", -1), d.get("usage_page", 0), d.get("usage", 0))
        if vid in KNOWN_VENDORS and key not in seen:
            seen.add(key)
            found.append({
                "vendor": KNOWN_VENDORS[vid],
                "vid": f"0x{vid:04X}",
                "pid": f"0x{pid:04X}",
                "product": d.get("product_string") or "",
                "interface": d.get("interface_number"),
                "usage_page": f"0x{d.get('usage_page', 0):04X}",
                "usage": f"0x{d.get('usage', 0):04X}",
            })
    return found


def scan_system():
    board = ps_json("Get-CimInstance Win32_BaseBoard | Select Manufacturer,Product")
    gpus = ps_json("Get-CimInstance Win32_VideoController | Select Name,PNPDeviceID")
    ram = ps_json("Get-CimInstance Win32_PhysicalMemory | Select DeviceLocator,Manufacturer,PartNumber,Capacity")
    services = ps_json("Get-Service | Select Name,Status")
    conflicts = [s for s in services if any(c.lower() in s.get("Name", "").lower() for c in CONFLICTING_SERVICES)]
    return {
        "os": platform.platform(),
        "board": board,
        "gpus": gpus,
        "ram": ram,
        "pawnio_dll_exists": os.path.exists(r"C:\Program Files\PawnIO\PawnIOLib.dll"),
        "conflicting_services": conflicts,
    }


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--json", action="store_true", help="Ausgabe als JSON")
    args = ap.parse_args()

    report = {
        "hid_devices": scan_hid(),
        "system": scan_system(),
    }

    if args.json:
        print(json.dumps(report, indent=2, ensure_ascii=False))
        return

    print("=== SpectraSync Hardware-Discovery ===\n")
    print("Mainboard:")
    for b in report["system"]["board"]:
        print(f"  - {b.get('Manufacturer')} {b.get('Product')}")
    print("\nGPUs (für ADL/NVAPI Subsystem-ID):")
    for g in report["system"]["gpus"]:
        print(f"  - {g.get('Name')} | {g.get('PNPDeviceID')}")
    print("\nRAM-Module:")
    for m in report["system"]["ram"]:
        cap_gb = round(int(m.get("Capacity") or 0) / (1024 ** 3))
        print(f"  - {m.get('DeviceLocator')}: {m.get('Manufacturer')} {m.get('PartNumber')} ({cap_gb} GB)")
    print(f"\nPawnIO installiert: {report['system']['pawnio_dll_exists']}")

    print("\nBekannte RGB-HID-Geräte:")
    if isinstance(report["hid_devices"], dict):
        print(f"  [!] {report['hid_devices']['error']}")
    elif not report["hid_devices"]:
        print("  (keine passenden VIDs gefunden)")
    else:
        for h in report["hid_devices"]:
            print(f"  - {h['vendor']}: {h['vid']}:{h['pid']} '{h['product']}' (if={h['interface']}, up={h['usage_page']}, u={h['usage']})")

    if report["system"]["conflicting_services"]:
        print("\nMögliche konkurrierende RGB-Dienste:")
        for s in report["system"]["conflicting_services"]:
            print(f"  - {s.get('Name')} ({s.get('Status')})")


if __name__ == "__main__":
    main()
