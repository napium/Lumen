import hid
import time
import argparse
import sys
from typing import List, Tuple, Optional

# USB-IDs für Corsair Lighting Node CORE
CORSAIR_VID = 0x1B1C
LN_CORE_PID = 0x0C1A

# Corsair DIY HID-Protokoll Kommandos
CMD_GET_STATUS = 0x01
CMD_GET_FIRMWARE = 0x02
CMD_GET_DEVICE_ID = 0x03
CMD_WRITE_LED_COLOR_VALUES = 0x32
CMD_WRITE_LED_TRIGGER = 0x33
CMD_WRITE_LED_CLEAR = 0x37
CMD_WRITE_LED_MODE = 0x38  # 0x01 = Hardware, 0x02 = Software/Direct

# Standard-Lüfter-Presets (Anzahl LEDs pro Lüfter * 6 Lüfter)
FAN_PRESETS = {
    "ml_pro": 24,    # 6 x 4 LEDs
    "sp_pro": 48,    # 6 x 8 LEDs (SP RGB PRO / ELITE / ML ELITE)
    "hd":     72,    # 6 x 12 LEDs
    "ll":     96,    # 6 x 16 LEDs (LL120 / LL140)
    "ql":     204,   # 6 x 34 LEDs (QL120 / QL140)
}

MAX_LEDS_PER_PACKET = 50


def parse_hex_color(hex_str: str) -> Tuple[int, int, int]:
    """Konvertiert '#RRGGBB' oder 'RRGGBB' in (R, G, B) Integers."""
    s = hex_str.strip().lstrip('#')
    if len(s) == 3:
        s = "".join([c * 2 for c in s])
    if len(s) != 6:
        raise ValueError(f"Ungültiger Hex-Farbcode: '{hex_str}'. Erwartet z. B. 'FF0000' oder '#00AAFF'")
    return int(s[0:2], 16), int(s[2:4], 16), int(s[4:6], 16)


class CorsairLightingNodeCore:
    """
    Direct USB-HID Treiber für den Corsair Lighting Node CORE (0x1B1C:0x0C1A).
    Steuert bis zu 6 adressierbare Corsair RGB-Lüfter an Channel 0 direkt ohne iCUE.
    """

    def __init__(self, led_count: int = 96, debug: bool = False):
        self.led_count = max(1, min(led_count, 204))
        self.debug = debug
        self.device: Optional[hid.device] = None
        self.firmware_version: str = "Unbekannt"
        self.serial: str = "Unbekannt"
        self._software_mode_active: bool = False

    def connect(self) -> bool:
        """Öffnet den HID-Endpunkt des Lighting Node CORE und liest Firmware/Serial."""
        devices = hid.enumerate(CORSAIR_VID, LN_CORE_PID)
        if not devices:
            print("[-] Corsair Lighting Node CORE (0x1B1C:0x0C1A) nicht gefunden.")
            return False

        d = devices[0]
        self.serial = d.get("serial_number") or "N/A"
        path = d.get("path")

        try:
            self.device = hid.device()
            self.device.open_path(path)
            if self.debug:
                print(f"[+] Gerät geöffnet an Pfad: {path}")

            self.firmware_version = self.query_firmware()
            print(f"[+] Verbunden mit Corsair Lighting Node CORE (FW: {self.firmware_version}, Serial: {self.serial})")
            return True
        except Exception as e:
            print(f"[-] Fehler beim Verbinden: {e}")
            self.device = None
            return False

    def _send_command(self, payload: List[int]) -> bytes:
        """Sendet ein 65-Byte HID-Paket (Report ID 0x00 + 64 Byte Payload) und liest die Antwort."""
        if not self.device:
            raise RuntimeError("Gerät nicht verbunden.")

        pkt = bytearray(65)
        pkt[0] = 0x00  # Report ID
        length = min(len(payload), 64)
        pkt[1:1 + length] = payload[:length]

        self.device.write(pkt)
        res = self.device.read(64, timeout_ms=500)
        if self.debug and res and res[0] != 0x00:
            print(f"[!] Unerwarteter Status-Code auf CMD 0x{payload[0]:02X}: 0x{res[0]:02X}")
        return bytes(res)

    def query_firmware(self) -> str:
        """Liest die Firmware-Version via Command 0x02 aus."""
        res = self._send_command([CMD_GET_FIRMWARE])
        if len(res) >= 4:
            # Byte 0 = Status, Byte 1..3 = Major, Minor, Patch
            return f"v{res[1]}.{res[2]}.{res[3]}"
        return "Unbekannt"

    def set_software_mode(self, channel: int = 0) -> None:
        """Schaltet den LED-Kanal in den Software/Direct-Modus (0x02) und leert den Puffer."""
        self._send_command([CMD_WRITE_LED_CLEAR, channel])
        self._send_command([CMD_WRITE_LED_MODE, channel, 0x02])
        self._software_mode_active = True

    def set_hardware_mode(self, channel: int = 0) -> None:
        """Schaltet den LED-Kanal zurück in den Hardware-Modus (0x01)."""
        self._send_command([CMD_WRITE_LED_MODE, channel, 0x01])
        self._software_mode_active = False

    def set_leds(self, colors: List[Tuple[int, int, int]], channel: int = 0) -> bool:
        """
        Schreibt ein Array von (R, G, B)-Tupeln für jede LED auf den angegebenen Kanal
        und triggert das Update (0x33).
        """
        if not self.device:
            print("[-] Gerät ist nicht verbunden.")
            return False

        count = len(colors)
        r_vals = [c[0] & 0xFF for c in colors]
        g_vals = [c[1] & 0xFF for c in colors]
        b_vals = [c[2] & 0xFF for c in colors]

        try:
            # Sicherstellen, dass der Kanal einmalig im Software-Modus ist
            if not self._software_mode_active:
                self.set_software_mode(channel)

            # Farbkanäle (0=R, 1=G, 2=B) jeweils in 50-LED-Chunks übertragen
            for color_idx, channel_data in enumerate((r_vals, g_vals, b_vals)):
                offset = 0
                while offset < count:
                    chunk = channel_data[offset:offset + MAX_LEDS_PER_PACKET]
                    chunk_len = len(chunk)
                    cmd = [CMD_WRITE_LED_COLOR_VALUES, channel, offset, chunk_len, color_idx] + chunk
                    self._send_command(cmd)
                    offset += chunk_len

            # Frame übernehmen / flushen
            self._send_command([CMD_WRITE_LED_TRIGGER, 0xFF])
            return True
        except Exception as e:
            print(f"[-] Fehler beim Senden der LED-Daten: {e}")
            return False

    def set_all_color(self, r: int, g: int, b: int) -> bool:
        """Setzt alle konfigurierten LEDs auf eine einheitliche Farbe."""
        colors = [(r, g, b)] * self.led_count
        ok = self.set_leds(colors)
        if ok:
            print(f"[+] {self.led_count} LEDs auf RGB({r}, {g}, {b}) gesetzt.")
        return ok

    def turn_off(self) -> bool:
        """Schaltet alle LEDs aus."""
        return self.set_all_color(0, 0, 0)

    def close(self) -> None:
        """Schließt das HID-Handle sicher."""
        if self.device:
            try:
                self.device.close()
            except Exception:
                pass
            self.device = None
            if self.debug:
                print("[*] Device-Verbindung geschlossen.")


def run_demo(ctrl: CorsairLightingNodeCore):
    print(f"\nStarte Demo mit {ctrl.led_count} LEDs...")
    print("[1/3] Statisches Cyan RGB(0, 229, 255) für 2 Sekunden...")
    ctrl.set_all_color(0, 229, 255)
    time.sleep(2)

    print("[2/3] Statisches Violett RGB(180, 0, 255) für 2 Sekunden...")
    ctrl.set_all_color(180, 0, 255)
    time.sleep(2)

    print("[3/3] Farbverlauf über alle LEDs (Rot -> Blau) für 2 Sekunden...")
    gradient = []
    for i in range(ctrl.led_count):
        ratio = i / max(1, ctrl.led_count - 1)
        r = int(255 * (1.0 - ratio))
        b = int(255 * ratio)
        gradient.append((r, 0, b))
    ctrl.set_leds(gradient)
    time.sleep(2)
    print("[+] Demo abgeschlossen!")


def main():
    parser = argparse.ArgumentParser(
        description="Direct USB-HID RGB Controller für Corsair Lighting Node CORE (0x1B1C:0x0C1A)"
    )
    parser.add_argument(
        "--leds", "-l", type=int, default=96,
        help="Gesamtanzahl der LEDs (z.B. 48 für 6x SP Pro, 96 für 6x LL, 204 für 6x QL; Standard: 96)"
    )
    parser.add_argument("--debug", "-d", action="store_true", help="Debug-Ausgaben aktivieren")

    subparsers = parser.add_subparsers(dest="command", help="Befehle")
    subparsers.add_parser("demo", help="Führt einen kurzen Farbtest durch")
    subparsers.add_parser("info", help="Zeigt Firmware und Seriennummer")
    subparsers.add_parser("off", help="Schaltet alle LEDs aus")

    set_parser = subparsers.add_parser("set", help="Setzt eine statische Farbe für alle Lüfter")
    set_parser.add_argument("--color", "-c", required=True, help="Hex-Farbcode (z.B. 00E5FF)")

    args = parser.parse_args()

    ctrl = CorsairLightingNodeCore(led_count=args.leds, debug=args.debug)
    if not ctrl.connect():
        sys.exit(1)

    try:
        if args.command == "info":
            print(f"Firmware : {ctrl.firmware_version}")
            print(f"Serial   : {ctrl.serial}")
            print(f"Presets  : {FAN_PRESETS}")
        elif args.command == "off":
            ctrl.turn_off()
        elif args.command == "set":
            r, g, b = parse_hex_color(args.color)
            ctrl.set_all_color(r, g, b)
        elif args.command == "demo" or args.command is None:
            run_demo(ctrl)
    finally:
        ctrl.close()


if __name__ == "__main__":
    main()
