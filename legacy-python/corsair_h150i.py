import hid
import time
import argparse
import itertools
import sys
from typing import List, Tuple, Optional, Dict, Any

# USB-IDs für Corsair H150i RGB PRO XT
CORSAIR_VID = 0x1B1C
H150I_PRO_XT_PID = 0x0C22

# CoolIT / Hydro Platinum Protokoll-Konstanten
WRITE_PREFIX = 0x3F
CMD_GET_STATUS = 0b000
CMD_SET_COOLING = 0b001  # bzw. 0x14 Feature
CMD_SET_LIGHTING1 = 0b100  # LEDs 20..39
CMD_SET_LIGHTING2 = 0b101  # LEDs 0..19 (inkl. 16 Pumpenkopf-LEDs)
CMD_SET_LIGHTING3 = 0b110  # Commit / Rest

PUMP_LED_COUNT = 16


def crc8_0x07(data: bytes) -> int:
    """Berechnet CRC-8 mit Polynom 0x07 (SMBus PEC)."""
    crc = 0
    for byte in data:
        crc ^= byte
        for _ in range(8):
            if crc & 0x80:
                crc = ((crc << 1) ^ 0x07) & 0xFF
            else:
                crc = (crc << 1) & 0xFF
    return crc


def parse_hex_color(hex_str: str) -> Tuple[int, int, int]:
    """Konvertiert '#RRGGBB' oder 'RRGGBB' in (R, G, B) Integers."""
    s = hex_str.strip().lstrip('#')
    if len(s) == 3:
        s = "".join([c * 2 for c in s])
    if len(s) != 6:
        raise ValueError(f"Ungültiger Hex-Farbcode: '{hex_str}'. Erwartet z. B. 'FF0000' oder '#00AAFF'")
    return int(s[0:2], 16), int(s[2:4], 16), int(s[4:6], 16)


class CorsairH150iProXT:
    """
    Direct USB-HID Treiber für die Corsair H150i RGB PRO XT (0x1B1C:0x0C22).
    Steuert die 16 adressierbaren LEDs am Pumpenkopf und liest Kühlmittel-Temp & Pumpendrehzahl aus.
    """

    def __init__(self, led_count: int = PUMP_LED_COUNT, debug: bool = False):
        self.led_count = max(1, min(led_count, 40))
        self.debug = debug
        self.device: Optional[hid.device] = None
        self._seq: int = 1

    def _next_seq(self) -> int:
        seq = self._seq
        self._seq = (self._seq % 31) + 1
        return seq

    def connect(self) -> bool:
        """Öffnet den HID-Endpunkt der H150i RGB PRO XT."""
        devices = hid.enumerate(CORSAIR_VID, H150I_PRO_XT_PID)
        if not devices:
            print("[-] Corsair H150i RGB PRO XT (0x1B1C:0x0C22) nicht gefunden.")
            return False

        d = devices[0]
        try:
            self.device = hid.device()
            self.device.open_path(d["path"])
            if self.debug:
                print(f"[+] Gerät geöffnet an Pfad: {d['path']}")
            return True
        except Exception as e:
            print(f"[-] Fehler beim Verbinden: {e}")
            self.device = None
            return False

    def _send_command(self, feature: Optional[int], command: int, data: bytes = b"") -> bytes:
        """
        Sendet ein 64-Byte CoolIT-Paket (mit vorangestellter Report ID 0x00 auf Windows)
        inklusive Sequence-Counter und CRC-8 (0x07) am letzten Byte.
        """
        if not self.device:
            raise RuntimeError("Gerät nicht verbunden.")

        buf = bytearray(64)
        buf[0] = WRITE_PREFIX
        buf[1] = (self._next_seq() << 3) | (command & 0b111)

        start = 2
        if feature is not None:
            buf[2] = feature & 0xFF
            start = 3

        if data:
            max_len = 63 - start
            chunk = data[:max_len]
            buf[start:start + len(chunk)] = chunk

        buf[63] = crc8_0x07(bytes(buf[1:63]))

        pkt = bytes([0x00]) + bytes(buf)
        self.device.write(pkt)
        res = bytes(self.device.read(64, timeout_ms=1000))

        if len(res) == 64:
            calc = crc8_0x07(res[1:63])
            if calc != res[63] and self.debug:
                print(f"[!] CRC-Warnung in Antwort: erwartet 0x{calc:02X}, erhalten 0x{res[63]:02X}")
        return res

    def get_status(self) -> Dict[str, Any]:
        """Liest aktuelle Telemetriedaten (Flüssigkeitstemperatur, Pumpen- & Lüfter-RPM)."""
        res = self._send_command(0xFF, CMD_GET_STATUS)
        if len(res) < 32:
            return {}

        liquid_temp = res[8] + (res[7] / 256.0)
        fan1_rpm = res[15] + (res[16] << 8)
        fan2_rpm = res[22] + (res[23] << 8)
        pump_rpm = res[29] + (res[30] << 8)
        fw_major = res[2] >> 4
        fw_minor = res[2] & 0x0F
        fw_patch = res[3]

        return {
            "firmware": f"v{fw_major}.{fw_minor}.{fw_patch}",
            "liquid_temp_c": round(liquid_temp, 2),
            "pump_rpm": pump_rpm,
            "fan1_rpm": fan1_rpm,
            "fan2_rpm": fan2_rpm,
        }

    def set_leds(self, colors: List[Tuple[int, int, int]]) -> bool:
        """
        Setzt die RGB-Farben der H150i RGB PRO XT (16 Pumpenkopf-LEDs).
        Farben werden im Format (B, G, R) übertragen:
          - LIGHTING1 (0b100): LEDs 0..19
          - LIGHTING2 (0b101): LEDs 20..39 (falls > 20 LEDs)
          - LIGHTING3 (0b110): LEDs 40..59 (falls > 40 LEDs)
        """
        if not self.device:
            print("[-] Gerät ist nicht verbunden.")
            return False

        # Auf mindestens self.led_count auffüllen
        padded = list(colors) + [(0, 0, 0)] * max(0, self.led_count - len(colors))

        def pack_bgr(chunk: List[Tuple[int, int, int]]) -> bytes:
            return bytes(itertools.chain(*((b & 0xFF, g & 0xFF, r & 0xFF) for r, g, b in chunk)))

        try:
            self._send_command(None, CMD_SET_LIGHTING1, data=pack_bgr(padded[:20]))
            if len(padded) > 20:
                self._send_command(None, CMD_SET_LIGHTING2, data=pack_bgr(padded[20:40]))
            if len(padded) > 40:
                self._send_command(None, CMD_SET_LIGHTING3, data=pack_bgr(padded[40:60]))
            return True
        except Exception as e:
            print(f"[-] Fehler beim Setzen der LEDs: {e}")
            return False

    def set_all_color(self, r: int, g: int, b: int) -> bool:
        """Setzt alle Pumpenkopf-LEDs auf eine statische Farbe."""
        ok = self.set_leds([(r, g, b)] * self.led_count)
        if ok:
            print(f"[+] H150i Pumpenkopf ({self.led_count} LEDs) auf RGB({r}, {g}, {b}) gesetzt.")
        return ok

    def turn_off(self) -> bool:
        """Schaltet die Beleuchtung am Pumpenkopf aus."""
        return self.set_all_color(0, 0, 0)

    def close(self) -> None:
        if self.device:
            try:
                self.device.close()
            except Exception:
                pass
            self.device = None
            if self.debug:
                print("[*] Device-Verbindung geschlossen.")


def run_demo(ctrl: CorsairH150iProXT):
    status = ctrl.get_status()
    print(f"[+] Telemetrie: Temp={status.get('liquid_temp_c')} °C | Pumpe={status.get('pump_rpm')} RPM | FW={status.get('firmware')}")

    print("\n[1/3] Statisches Cyan RGB(0, 229, 255) für 2 Sekunden...")
    ctrl.set_all_color(0, 229, 255)
    time.sleep(2)

    print("[2/3] Statisches Violett RGB(180, 0, 255) für 2 Sekunden...")
    ctrl.set_all_color(180, 0, 255)
    time.sleep(2)

    print("[3/3] Farbverlauf über die 16 Pumpen-LEDs (Rot -> Blau) für 2 Sekunden...")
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
        description="Direct USB-HID Treiber für Corsair H150i RGB PRO XT (0x1B1C:0x0C22)"
    )
    parser.add_argument("--debug", "-d", action="store_true", help="Debug-Ausgaben aktivieren")

    subparsers = parser.add_subparsers(dest="command", help="Befehle")
    subparsers.add_parser("demo", help="Führt einen Farbtest und Telemetrie-Check durch")
    subparsers.add_parser("status", help="Liest Kühlmittel-Temperatur und Pumpen-RPM aus")
    subparsers.add_parser("off", help="Schaltet die Pumpenkopf-LEDs aus")

    set_parser = subparsers.add_parser("set", help="Setzt eine statische Farbe für den Pumpenkopf")
    set_parser.add_argument("--color", "-c", required=True, help="Hex-Farbcode (z.B. 00E5FF)")

    args = parser.parse_args()

    ctrl = CorsairH150iProXT(debug=args.debug)
    if not ctrl.connect():
        sys.exit(1)

    try:
        if args.command == "status":
            st = ctrl.get_status()
            for k, v in st.items():
                print(f"  {k:<15}: {v}")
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
