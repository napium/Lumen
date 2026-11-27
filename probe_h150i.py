import hid

CORSAIR_VID = 0x1B1C
H150I_PRO_XT_PID = 0x0C22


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


def probe():
    print("Suche nach Corsair H150i RGB PRO XT (0x1B1C:0x0C22)...")
    devices = hid.enumerate(CORSAIR_VID, H150I_PRO_XT_PID)
    if not devices:
        print("[-] Gerät nicht gefunden!")
        return

    d = devices[0]
    print(f"Gefunden: {d.get('product_string')} | Pfad: {d.get('path')}")

    h = hid.device()
    h.open_path(d["path"])
    print("[+] Device geöffnet!")

    # Sende Status-Abfrage: Feature 0b000, Seq 1
    buf = bytearray(64)
    buf[0] = 0x3F
    buf[1] = (1 << 3) | 0b000
    buf[2] = 0xFF
    buf[63] = crc8_0x07(buf[1:63])

    # Auf Windows mit Report ID 0x00 voran (65 Bytes)
    pkt = bytes([0x00]) + bytes(buf)
    written = h.write(pkt)
    print(f"[+] h.write() -> {written} Bytes gesendet")

    res = h.read(64, timeout_ms=1000)
    print(f"[+] Antwort ({len(res)} Bytes):")
    print("    HEX: " + " ".join(f"{b:02X}" for b in res[:32]))
    if len(res) == 64:
        calc_crc = crc8_0x07(bytes(res[1:63]))
        print(f"    CRC-Check: empfangen=0x{res[63]:02X}, berechnet=0x{calc_crc:02X}")
        # In hydro_platinum: Byte 2 = FW minor/major?, Byte 7-8 = Temp, Byte 15-16 = Fan1 RPM, Byte 29-30 = Pump RPM
        if len(res) >= 32:
            temp_raw = res[7] + (res[8] << 8)
            print(f"    Raw Temp bytes [7..8]: {res[7]:02X} {res[8]:02X} -> {res[8] + res[7]/256.0:.2f} °C")
    h.close()


if __name__ == "__main__":
    probe()
