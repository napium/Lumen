import hid
import time

def probe_ln_core():
    print("Suche nach Corsair Lighting Node CORE (0x1B1C:0x0C1A)...")
    devices = [d for d in hid.enumerate(0x1B1C, 0x0C1A)]
    if not devices:
        print("Kein Gerät mit 0x1B1C:0x0C1A gefunden!")
        return

    d = devices[0]
    print(f"Gefunden: {d['product_string']}")
    print(f"Pfad: {d['path']}")

    try:
        h = hid.device()
        h.open_path(d['path'])
        print("[+] Device erfolgreich geöffnet!")

        # Test 1: Sende Command 0x02 (Get Firmware Version)
        # In Corsair DIY Protokoll: 64 Byte Paket (oder 65 Byte inkl. Report ID 0x00 unter Windows)
        # [0x00 (Report ID), 0x02 (Cmd), 0x00, ...]
        pkt = bytearray(65)
        pkt[0] = 0x00  # Report ID
        pkt[1] = 0x02  # CMD_GET_FIRMWARE_VERSION
        
        # Teste hid.write
        written = h.write(pkt)
        print(f"[+] h.write(CMD 0x02) erfolgreich: {written} Bytes gesendet")
        
        # Lese Antwort (Timeout z.B. 1000ms)
        res = h.read(64, timeout_ms=1000)
        print(f"[+] Antwort auf 0x02 ({len(res)} Bytes):")
        print("    HEX : " + " ".join(f"{b:02X}" for b in res[:16]))
        if len(res) >= 3:
            print(f"    Firmware: v{res[0]}.{res[1]}.{res[2]}")

        # Test 2: Command 0x01 (Get Status)
        pkt = bytearray(65)
        pkt[0] = 0x00
        pkt[1] = 0x01
        h.write(pkt)
        res = h.read(64, timeout_ms=1000)
        print(f"\n[+] Antwort auf Status 0x01 ({len(res)} Bytes):")
        print("    HEX : " + " ".join(f"{b:02X}" for b in res[:16]))

        # Test 3: Command 0x03 (Get Device ID)
        pkt = bytearray(65)
        pkt[0] = 0x00
        pkt[1] = 0x03
        h.write(pkt)
        res = h.read(64, timeout_ms=1000)
        print(f"\n[+] Antwort auf DeviceID 0x03 ({len(res)} Bytes):")
        print("    HEX : " + " ".join(f"{b:02X}" for b in res[:16]))

        h.close()
    except Exception as e:
        print(f"[-] Fehler: {e}")

if __name__ == "__main__":
    probe_ln_core()
