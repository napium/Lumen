import hid
import time
import argparse
import sys
from typing import Dict, List, Tuple, Optional

# USB-IDs für Gigabyte B550 Aorus Elite RGB Controller
ITE_VID = 0x048D
ITE_PID = 0x5702
REPORT_ID = 0xCC

# Zonendefinitionen für das Gigabyte B550 Aorus Elite
# Format: "key": (channel_id, "Beschreibung")
ZONES: Dict[str, Tuple[int, str]] = {
    "io":       (0x20, "Back I/O Shield Beleuchtung"),
    "cpu_led":  (0x21, "12V CPU RGB Header (4-Pin)"),
    "pch":      (0x22, "Chipset / PCH Kühlkörper"),
    "pcie":     (0x23, "PCIe Slot Akzent"),
    "led_c1":   (0x24, "12V RGB Header 2 (4-Pin)"),
    "d_led1":   (0x25, "Digital ARGB Header 1 (Bottom, 3-Pin 5V)"),
    "d_led2":   (0x26, "Digital ARGB Header 2 (Top, 3-Pin 5V)"),
}

# Unterstützte Hardware-Modi
MODES = {
    "static":      0x01,
    "pulse":       0x02,
    "flash":       0x03,
    "color_cycle": 0x04,
    "off":         0x01,  # Off = Static mit RGB (0,0,0)
}

def parse_hex_color(hex_str: str) -> Tuple[int, int, int]:
    """Konvertiert '#RRGGBB' oder 'RRGGBB' in (R, G, B) Integers."""
    s = hex_str.strip().lstrip('#')
    if len(s) == 3:
        s = "".join([c*2 for c in s])
    if len(s) != 6:
        raise ValueError(f"Ungültiger Hex-Farbcode: '{hex_str}'. Erwartet z. B. 'FF0000' oder '#00AAFF'")
    return int(s[0:2], 16), int(s[2:4], 16), int(s[4:6], 16)


class GigabyteIT5702Controller:
    """
    Direct USB-HID Treiber für den ITE IT5702 RGB-Controller
    auf Gigabyte Mainboards (z. B. B550 Aorus Elite).
    Kommuniziert direkt via 64-Byte Feature-Reports ohne RGB Fusion oder Hintergrund-Dienste.
    """

    def __init__(self, debug: bool = False):
        self.debug = debug
        self.device: Optional[hid.device] = None
        self.firmware_version: str = "Unbekannt"

    def find_device_path(self) -> Optional[bytes]:
        """Sucht gezielt nach dem HID-Interface mit UsagePage 0xFF89 / Usage 0x00CC."""
        for d in hid.enumerate(ITE_VID, ITE_PID):
            usage = d.get('usage', 0)
            upage = d.get('usage_page', 0)
            # Usage 0x00CC ist der Steuerungs-Endpunkt für Feature Reports
            if usage == 0x00CC and upage == 0xFF89:
                return d.get('path')
        # Fallback auf ersten gefundenen Endpunkt falls Usage nicht gemeldet wird
        devices = hid.enumerate(ITE_VID, ITE_PID)
        if devices:
            return devices[0].get('path')
        return None

    def connect(self) -> bool:
        """Öffnet den HID-Endpunkt und fragt die Firmware-Identifikation ab."""
        path = self.find_device_path()
        if not path:
            print("[-] Gigabyte IT5702 Controller (0x048D:0x5702) nicht im System gefunden.")
            return False

        try:
            self.device = hid.device()
            self.device.open_path(path)
            if self.debug:
                print(f"[+] Gerät geöffnet an Pfad: {path}")

            # Firmware-Version abfragen (Command 0x60)
            self.firmware_version = self.query_firmware()
            print(f"[+] Verbunden mit Gigabyte IT5702: {self.firmware_version}")
            return True
        except Exception as e:
            print(f"[-] Fehler beim Verbinden: {e}")
            self.device = None
            return False

    def query_firmware(self) -> str:
        """Sendet Command 0x60 um Firmware-Typ und Version auszulesen."""
        if not self.device:
            return "Nicht verbunden"
        try:
            cmd = bytearray(65)
            cmd[0] = REPORT_ID
            cmd[1] = 0x60
            self.device.send_feature_report(cmd)
            time.sleep(0.01)
            res = self.device.get_feature_report(REPORT_ID, 65)
            
            # Text ab Byte 12 dekodieren
            raw_text = bytes(res[12:]).split(b'\x00')[0]
            clean_str = raw_text.decode('ascii', errors='ignore').strip()
            return clean_str if clean_str else "IT5702 Unbekannt"
        except Exception as e:
            if self.debug:
                print(f"[-] Fehler beim Auslesen der Firmware: {e}")
            return "Unbekannt"

    def _build_zone_packet(self, channel_id: int, r: int, g: int, b: int, mode: int = 0x01, speed: int = 0x5A) -> bytearray:
        """
        Erstellt einen 65-Byte HID Feature-Report für eine spezifische Zone.
        Byte 0:  0xCC (Report ID)
        Byte 1:  channel_id (0x20..0x26)
        Byte 2:  1 << (channel_id - 0x20) (Bitmaske für den Zielkanal)
        Byte 11: mode (0x01: Static, 0x02: Pulse, 0x03: Flash, 0x04: Color Cycle)
        Byte 12: speed (0x5A / 90 Standard)
        Byte 14: Blue (0..255)
        Byte 15: Green (0..255)
        Byte 16: Red (0..255)
        """
        pkt = bytearray(65)
        pkt[0] = REPORT_ID
        pkt[1] = channel_id
        pkt[2] = 1 << (channel_id - 0x20)
        pkt[11] = mode & 0xFF
        pkt[12] = speed & 0xFF
        pkt[14] = b & 0xFF
        pkt[15] = g & 0xFF
        pkt[16] = r & 0xFF
        return pkt

    def _build_apply_packet(self) -> bytearray:
        """
        Erstellt das Commit/Apply-Paket, welches die Farbkonfiguration in der Hardware aktiviert.
        Byte 0: 0xCC (Report ID)
        Byte 1: 0x28 (Apply Command)
        Byte 2: 0xFF (Alle Kanäle übernehmen)
        """
        pkt = bytearray(65)
        pkt[0] = REPORT_ID
        pkt[1] = 0x28
        pkt[2] = 0xFF
        return pkt

    def set_zone_color(self, zone_name: str, r: int, g: int, b: int, mode_name: str = "static", speed: int = 0x5A, auto_apply: bool = True) -> bool:
        """Setzt die Farbe und den Modus einer bestimmten Zone."""
        if not self.device:
            print("[-] Gerät ist nicht verbunden.")
            return False

        zone_key = zone_name.lower()
        if zone_key not in ZONES:
            print(f"[-] Unbekannte Zone '{zone_name}'. Verfügbar: {list(ZONES.keys())}")
            return False

        channel_id, desc = ZONES[zone_key]
        mode_val = MODES.get(mode_name.lower(), 0x01)
        if mode_name.lower() == "off":
            r, g, b = 0, 0, 0

        pkt = self._build_zone_packet(channel_id, r, g, b, mode=mode_val, speed=speed)
        try:
            self.device.send_feature_report(pkt)
            if self.debug:
                print(f"[>] Zone '{zone_name}' ({desc}): RGB({r}, {g}, {b}) Modus: {mode_name}")
            if auto_apply:
                self.apply()
            return True
        except Exception as e:
            print(f"[-] Fehler beim Setzen der Zone {zone_name}: {e}")
            return False

    def set_all_colors(self, r: int, g: int, b: int, mode_name: str = "static", speed: int = 0x5A) -> bool:
        """Setzt alle Zonen (Mainboard-LEDs, D_LED Header, 12V RGB) synchron auf eine Farbe."""
        if not self.device:
            print("[-] Gerät ist nicht verbunden.")
            return False

        mode_val = MODES.get(mode_name.lower(), 0x01)
        if mode_name.lower() == "off":
            r, g, b = 0, 0, 0

        try:
            for zone_key, (channel_id, desc) in ZONES.items():
                pkt = self._build_zone_packet(channel_id, r, g, b, mode=mode_val, speed=speed)
                self.device.send_feature_report(pkt)
                time.sleep(0.005)

            self.apply()
            print(f"[+] Alle Mainboard-Zonen auf RGB({r}, {g}, {b}) [{mode_name}] gesetzt.")
            return True
        except Exception as e:
            print(f"[-] Fehler beim Aktualisieren aller Zonen: {e}")
            return False

    def apply(self) -> bool:
        """Aktiviert die gestagten LED-Änderungen in der Hardware."""
        if not self.device:
            return False
        try:
            pkt = self._build_apply_packet()
            self.device.send_feature_report(pkt)
            return True
        except Exception as e:
            print(f"[-] Fehler beim Apply: {e}")
            return False

    def turn_off_all(self) -> bool:
        """Schaltet alle LEDs auf dem Mainboard komplett aus."""
        return self.set_all_colors(0, 0, 0, mode_name="static")

    def close(self):
        """Schließt den HID-Handle sicher."""
        if self.device:
            try:
                self.device.close()
            except Exception:
                pass
            self.device = None
            if self.debug:
                print("[*] Device-Verbindung geschlossen.")


def run_demo(ctrl: GigabyteIT5702Controller):
    print("\nVerfügbare Zonen auf dem Gigabyte B550 Aorus Elite:")
    for k, (ch, desc) in ZONES.items():
        print(f"  - {k:<10} (Channel 0x{ch:02X}): {desc}")

    # Test 1: Sanftes Rot
    print("\n[1/4] Teste: Statisches Rot RGB(255, 0, 0) für 2 Sekunden...")
    ctrl.set_all_colors(255, 0, 0)
    time.sleep(2)

    # Test 2: Kühles Blau
    print("\n[2/4] Teste: Statisches Cyberpunk-Cyan/Blau RGB(0, 180, 255) für 2 Sekunden...")
    ctrl.set_all_colors(0, 180, 255)
    time.sleep(2)

    # Test 3: Warmes Weiß
    print("\n[3/4] Teste: Warmweiß RGB(255, 200, 150) für 2 Sekunden...")
    ctrl.set_all_colors(255, 200, 150)
    time.sleep(2)

    # Test 4: Zonen einzeln ansteuern
    print("\n[4/4] Teste Zonen-Mix:")
    print("      - I/O Shield & PCH: Violett RGB(180, 0, 255)")
    print("      - D_LED1 & D_LED2:  Türkis  RGB(0, 255, 120)")
    ctrl.set_zone_color("io", 180, 0, 255, auto_apply=False)
    ctrl.set_zone_color("pch", 180, 0, 255, auto_apply=False)
    ctrl.set_zone_color("d_led1", 0, 255, 120, auto_apply=False)
    ctrl.set_zone_color("d_led2", 0, 255, 120, auto_apply=False)
    ctrl.apply()
    time.sleep(2)

    print("\n[+] Demo-Durchlauf erfolgreich abgeschlossen!")


def main():
    parser = argparse.ArgumentParser(description="Direct USB-HID RGB Controller für Gigabyte B550 Aorus Elite (ITE 5702)")
    subparsers = parser.add_subparsers(dest="command", help="Befehle")

    # Command: demo
    subparsers.add_parser("demo", help="Führt den Farbwechsel-Test durch")

    # Command: set
    set_parser = subparsers.add_parser("set", help="Setzt Farbe für alle oder bestimmte Zonen")
    set_parser.add_argument("--color", "-c", required=True, help="Hex-Farbcode (z.B. FF0000, 00FFAA, '#123456')")
    set_parser.add_argument("--zone", "-z", choices=list(ZONES.keys()) + ["all"], default="all", help="Ziel-Zone (Standard: all)")
    set_parser.add_argument("--mode", "-m", choices=list(MODES.keys()), default="static", help="Lichtmodus (Standard: static)")
    set_parser.add_argument("--speed", "-s", type=int, default=0x5A, help="Geschwindigkeit (0-255, Standard: 90/0x5A)")

    # Command: off
    subparsers.add_parser("off", help="Schaltet alle Mainboard-LEDs aus")

    # Command: info
    subparsers.add_parser("info", help="Liest Firmware und Zonen-Informationen aus")

    args = parser.parse_args()

    ctrl = GigabyteIT5702Controller(debug=True)
    if not ctrl.connect():
        sys.exit(1)

    try:
        if args.command == "demo" or args.command is None:
            run_demo(ctrl)
        elif args.command == "off":
            ctrl.turn_off_all()
        elif args.command == "info":
            print(f"Firmware : {ctrl.firmware_version}")
            print("\nUnterstützte Zonen:")
            for k, (ch, desc) in ZONES.items():
                print(f"  {k:<10} | Channel 0x{ch:02X} | {desc}")
        elif args.command == "set":
            r, g, b = parse_hex_color(args.color)
            if args.zone == "all":
                ctrl.set_all_colors(r, g, b, mode_name=args.mode, speed=args.speed)
            else:
                ctrl.set_zone_color(args.zone, r, g, b, mode_name=args.mode, speed=args.speed)
                print(f"[+] Zone '{args.zone}' auf RGB({r}, {g}, {b}) [{args.mode}] gesetzt.")
    finally:
        ctrl.close()

if __name__ == "__main__":
    main()
