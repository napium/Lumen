import hid

TARGET_VIDS = {
    0x1B1C: "Corsair",
    0x048D: "Gigabyte / ITE Tech"
}

def decode_path(path):
    if isinstance(path, bytes):
        try:
            return path.decode('utf-8')
        except UnicodeDecodeError:
            try:
                return path.decode('latin-1')
            except Exception:
                return repr(path)
    return str(path)

def scan_devices():
    print("=" * 70)
    print("USB-HID Device Scanner (Fokus: Corsair 0x1B1C & Gigabyte/ITE 0x048D)")
    print("=" * 70)
    
    devices = hid.enumerate()
    print(f"Gesamtanzahl gefundener HID-Endpunkte im System: {len(devices)}\n")
    
    found_count = 0
    grouped = {}

    for d in devices:
        vid = d.get('vendor_id', 0)
        if vid in TARGET_VIDS:
            found_count += 1
            key = (vid, d.get('product_id', 0), d.get('serial_number', ''))
            if key not in grouped:
                grouped[key] = []
            grouped[key].append(d)

    if not grouped:
        print("[-] Keine Geräte mit VID 0x1B1C oder 0x048D gefunden.")
        print("    Hinweis: Stelle sicher, dass das Skript ausreichende Zugriffsrechte hat.")
        return

    for (vid, pid, serial), endpoints in grouped.items():
        vendor_name = TARGET_VIDS.get(vid, "Unbekannt")
        product_name = endpoints[0].get('product_string') or "Unbekanntes Modell"
        mfr_name = endpoints[0].get('manufacturer_string') or vendor_name
        rel_num = endpoints[0].get('release_number', 0)
        
        print(f"[{vendor_name}] {product_name}")
        print(f"  Hersteller     : {mfr_name}")
        print(f"  VID / PID      : 0x{vid:04X} : 0x{pid:04X}")
        print(f"  Seriennummer   : {serial if serial else 'N/A'}")
        print(f"  Firmware-Rel   : 0x{rel_num:04X} ({rel_num})")
        print(f"  Gefundene HID-Interfaces / Endpunkte: {len(endpoints)}")
        
        for idx, ep in enumerate(endpoints):
            iface = ep.get('interface_number', -1)
            upage = ep.get('usage_page', 0)
            usage = ep.get('usage', 0)
            path = decode_path(ep.get('path', b''))
            print(f"    -> Interface #{iface} | UsagePage: 0x{upage:04X} | Usage: 0x{usage:04X}")
            print(f"       Pfad: {path}")
        print("-" * 70)

    print(f"\n[+] Scan abgeschlossen. {found_count} Interfaces für {len(grouped)} physikalische/logische Geräte erkannt.")

if __name__ == "__main__":
    scan_devices()
