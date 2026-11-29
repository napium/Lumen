import hid
import sys

def probe():
    print("Suche nach Gigabyte ITE 5702 Device...")
    devices = [d for d in hid.enumerate(0x048D, 0x5702)]
    
    if not devices:
        print("Kein Gerät mit 0x048D:0x5702 gefunden!")
        return

    print(f"Gefundene Endpunkte: {len(devices)}")
    for i, d in enumerate(devices):
        print(f"\n--- Endpunkt #{i} ---")
        print(f"Path: {d['path']}")
        print(f"UsagePage: 0x{d['usage_page']:04X}, Usage: 0x{d['usage']:04X}")
        print(f"Interface: {d['interface_number']}")

        try:
            h = hid.device()
            h.open_path(d['path'])
            print("  [+] Erfolgreich geöffnet!")
            
            # Versuche Feature Report 0xCC abzufragen
            try:
                # 64 Bytes oder 65 Bytes (inkl. Report ID)
                rep = h.get_feature_report(0xCC, 65)
                print(f"  [+] Feature Report 0xCC Antwort ({len(rep)} Bytes):")
                print("      " + " ".join(f"{b:02X}" for b in rep[:32]))
                # Als ASCII dekodieren falls Text
                ascii_str = "".join(chr(b) if 32 <= b <= 126 else "." for b in rep)
                print(f"      ASCII: {ascii_str[:40]}")
            except Exception as e:
                print(f"  [-] get_feature_report(0xCC) fehlgeschlagen: {e}")

            # Versuche Test-Command 0x60 abzufragen (Identity Query)
            try:
                # Sende Query Packet [0xCC, 0x60, 0x00, 0x00, ...] gepaddet auf 65 Bytes
                cmd = bytearray(65)
                cmd[0] = 0xCC
                cmd[1] = 0x60
                h.send_feature_report(cmd)
                print("  [+] send_feature_report([0xCC, 0x60, ...]) gesendet!")
                
                # Jetzt Antwort lesen
                res = h.get_feature_report(0xCC, 65)
                print(f"  [+] Antwort nach 0x60 ({len(res)} Bytes):")
                print("      " + " ".join(f"{b:02X}" for b in res[:32]))
                ascii_str = "".join(chr(b) if 32 <= b <= 126 else "." for b in res)
                print(f"      ASCII: {ascii_str}")
            except Exception as e:
                print(f"  [-] send_feature_report(0x60) fehlgeschlagen: {e}")

            h.close()
        except Exception as e:
            print(f"  [-] Fehler beim Öffnen: {e}")

if __name__ == "__main__":
    probe()
