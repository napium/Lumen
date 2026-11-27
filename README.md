# RGB Software

Schlanke, eigene RGB-Steuerung für Windows – ohne Hintergrunddienste oder Bloatware (iCUE, RGB Fusion).
Die Hardware wird direkt über **USB-HID**, **SMBus (AMD FCH)** und **GPU-I2C (AMD ADL)** angesprochen.

## Unterstützte Hardware

| Gerät | Schnittstelle | Status | Modul |
| :--- | :--- | :--- | :--- |
| Gigabyte B550 Aorus Elite (ITE IT5702) | USB-HID | Fertig | `gigabyte_b550.py` |
| Corsair Lighting Node CORE (6 Lüfter) | USB-HID | Implementiert | `corsair_node_core.py` |
| Corsair H150i RGB PRO XT (AIO) | USB-HID | Implementiert | `corsair_h150i.py` |
| 4x Corsair Vengeance RGB Pro (RAM) | SMBus via PawnIO | Fertig (Direct-Mode) | `corsair_vengeance.py` |
| Gigabyte Radeon RX 7800 XT Gaming OC | GPU-I2C via ADL | Fertig (statische Farbe) | `gigabyte_gpu.py`, `amd_adl.py` |
| Sony DualSense (Lightbar, USB) | USB-HID | Fertig | `dualsense.py` |
| Corsair Slipstream / Virtuoso Headset | USB-HID | Pausiert | `probe_slipstream*.py` |

## Voraussetzungen

- Windows, Python 3 mit virtueller Umgebung (`venv`)
- Python-Pakete: `hidapi`, `psutil`, `numpy`, `soundcard`, `pycaw`
- [PawnIO](https://pawnio.eu) (`winget install namazso.PawnIO`) für den RAM-Zugriff; das Modul `pawnio\SmbusPIIX4.bin` liegt bei
- AMD-Treiber (`atiadlxx.dll`) für die GPU
- **Administrator-Terminal** für RAM/SMBus und `daemon.py`

## Verwendung

```powershell
.\venv\Scripts\python.exe rgb.py devices
.\venv\Scripts\python.exe rgb.py set --color 00E5FF --brightness 200 [--only ram,gpu]
.\venv\Scripts\python.exe rgb.py off
.\venv\Scripts\python.exe rgb.py effect rainbow --speed 0.3   # Strg+C beendet und schaltet alles aus
```

Geräte (`--only`): `board`, `fans`, `aio`, `ram`, `gpu`, `pad`.

**Effekte:** `static rainbow breathe comet fire aurora`
**Systemreaktiv:** `cpu gpu ram temp system audio` (`audio` = WASAPI-Loopback-FFT)

### Daemon (Auto-Audio)

`daemon.py` startet den Audio-Effekt, sobald z. B. Spotify Ton ausgibt, sonst läuft der Ruhe-Effekt.
Konfiguration in `rgb_config.json` (wird live neu gelesen):

| Schlüssel | Bedeutung |
| :--- | :--- |
| `idle_effect` | Effekt ohne Musik (`off`, `static`, `system`, …) |
| `idle_color` | Farbe `RRGGBB` (optional) |
| `idle_speed` | Geschwindigkeit des Ruhe-Effekts |
| `brightness` | 0–255 |
| `auto_audio` | Audio-Effekt automatisch starten |
| `player` | Prozessname, z. B. `Spotify.exe` |
| `stop_delay` | Sekunden Stille bis zurück zum Ruhe-Effekt |

Autostart: Aufgabenplanung mit höchsten Rechten, Aktion `venv\Scripts\python.exe daemon.py`.

### Einzelne Treiber & Tools

```powershell
.\venv\Scripts\python.exe scanner.py                       # USB-HID-Endpunkte auflisten
.\venv\Scripts\python.exe gigabyte_b550.py set --zone d_led1 --color FF0055
.\venv\Scripts\python.exe corsair_vengeance.py set --color 00E5FF
.\venv\Scripts\python.exe gigabyte_gpu.py set --color 00E5FF --brightness 200
.\venv\Scripts\python.exe smbus_scan.py                    # SMBus-Scan (Admin)
.\venv\Scripts\python.exe tetris_fans.py                   # Tetris-Bot auf den Lüftern
.\venv\Scripts\python.exe tetris_ram.py                    # Tetris-Bot auf dem RAM (Admin)
```

## Projektstruktur

- `rgb.py` – gemeinsame CLI und Effekt-Loop; `effects.py`, `metrics.py` – Effekte und Systemmetriken
- `daemon.py`, `rgb_config.json` – Hintergrundautomatik
- `gigabyte_*.py`, `corsair_*.py`, `amd_adl.py`, `dualsense.py` – Gerätetreiber
- `probe_*.py`, `scanner.py`, `smbus_scan.py`, `check_caps.py` – Reverse-Engineering- und Diagnosewerkzeuge
- `pawnio\` – PawnIO-Module
- `rust\` – Rust-Workspace (`rgb-core`, `rgb-cli`) für die geplante Portierung

## Roadmap

1. Python als Prototyp zur Verifikation der Protokolle (aktuell)
2. Portierung nach Rust: eine autarke `.exe` ohne Laufzeitabhängigkeiten
3. Oberfläche für Ruhe-Effekt und Auto-Audio (schreibt `rgb_config.json`)
4. Slipstream-Headset (benötigt USBPcap-Mitschnitt von iCUE)

Ausführliche Protokolldokumentation: [PROJECT.md](PROJECT.md).
