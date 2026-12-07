# Custom RGB Software (Hardcore-Architektur)

Eigene schlanke RGB-Steuerung ohne Hintergrund-Dienste oder Bloatware (wie Corsair iCUE oder Gigabyte RGB Fusion).
Direkte Ansteuerung der Hardware über **USB-HID**, **SMBus (AMD FCH)** und **GPU-I2C**.

---

## 1. Hardware-Übersicht & Implementierungsstatus

| Komponente | Schnittstelle | VID : PID | Status | Treiber / Skript |
| :--- | :--- | :--- | :--- | :--- |
| **Gigabyte B550 Aorus Elite** | USB-HID (ITE IT5702) | `0x048D` : `0x5702` | **Fertig** | `gigabyte_b550.py` |
| **Corsair Lighting Node CORE (6 Lüfter)** | USB-HID | `0x1B1C` : `0x0C1A` | **Implementiert** | `corsair_node_core.py` |
| **Corsair H150i RGB PRO XT (AIO)** | USB-HID (CoolIT) | `0x1B1C` : `0x0C22` | **Implementiert** | `corsair_h150i.py` |
| **Corsair Slipstream Dongle (Virtuoso RGB)** | USB-HID (Bragi) | `0x1B1C` : `0x0A40` | **Erkannt (pausiert)** | Geplant |
| **4x Corsair Vengeance RGB Pro RAM** | SMBus / I2C (AMD FCH) | I2C `0x58`–`0x5B` | **Fertig (Direct-Mode)** | `corsair_vengeance.py` (PawnIO, `smbus_scan.py`) |
| **Logitech G305 Lightspeed (Maus, 1 LED)** | USB-HID (HID++ 2.0, Empfänger) | `0x046D` : `0xC53F` | **Fertig (statische Farbe)** | `rgb-core/src/logitech.rs` |
| **Gigabyte Radeon RX 7800 XT Gaming OC** | GPU I2C `0x62` via AMD ADL (RGB Fusion 2 GPU) | `1002:747E`, Subsys `1458:2413` | **Fertig (statische Farbe)** | `gigabyte_gpu.py`, `amd_adl.py` |

---

## 2. Detaillierte Hardware- & Protokoll-Dokumentation

### A. Gigabyte B550 Aorus Elite (Status: Fertig)
* **Chip:** ITE IT5702 (Firmware: `IT5702-GIGABYTE V2.0.10.0`)
* **HID-Endpunkt:** `UsagePage: 0xFF89`, `Usage: 0x00CC` (Col02)
* **Protokoll:** 64-Byte HID Feature-Reports (`0xCC`)
  * **Zonen-Paket:** `[0xCC, channel_id, 1 << (channel_id - 0x20), 0x00, ..., mode, speed, 0x00, B, G, R, ...]`
  * **Commit/Apply:** `[0xCC, 0x28, 0xFF, ...]`
* **Zonen-Mapping:**
  * `io` (`0x20`): Back I/O Shield Beleuchtung
  * `cpu_led` (`0x21`): 12V 4-Pin CPU RGB Header
  * `pch` (`0x22`): Chipset / PCH Kühlkörper
  * `pcie` (`0x23`): PCIe Slot Akzent
  * `led_c1` (`0x24`): Zweiter 12V 4-Pin RGB Header
  * `d_led1` (`0x25`): Digitaler 5V 3-Pin ARGB Header (Unten)
  * `d_led2` (`0x26`): Digitaler 5V 3-Pin ARGB Header (Oben)

### B. Corsair Lighting Node CORE (Status: Implementiert)
* **Hardware:** 6-Port Lüfter ARGB Controller (Lüfter 1 bis 6 in Serie)
* **Seriennummer:** `3720030A22987CAFB1C5A75F051C00F5`
* **Firmware:** `v0.9.16` (per Probe verifiziert)
* **HID-Endpunkt:** `Interface #0`, `UsagePage: 0xFFC0`, `Usage: 0x0001`
* **Protokoll:** Corsair DIY Protocol über 64/65-Byte HID Output Reports (`h.write()` mit Report ID `0x00`, jeweils 16/64-Byte Read-Quittierung)
  * `0x02`: Firmware Version abfragen (`[0x00, 0x02, ...]`)
  * `0x37`: LED-Puffer leeren (`[0x00, 0x37, channel]`)
  * `0x38`: Modus setzen (`[0x00, 0x38, channel, 0x02]` = Software/Direct Mode, `0x01` = Hardware Mode)
  * `0x32`: Farbdaten-Chunk pro Kanal (R/G/B separat, max. 50 LEDs pro Paket): `[0x00, 0x32, channel, offset, count, color_idx, values...]`
  * `0x33`: Frame übernehmen / flushen (`[0x00, 0x33, 0xFF]`)

### C. Corsair H150i RGB PRO XT (Status: Implementiert)
* **Hardware:** 360mm AIO-Wasserkühlung (16 einzeln adressierbare Pumpenkopf-LEDs)
* **Firmware:** `v1.1.32` (per Telemetrie verifiziert)
* **HID-Endpunkt:** `Interface #0`, `UsagePage: 0xFF00`, `Usage: 0x0001`
* **Protokoll:** Corsair CoolIT / Hydro Platinum Binary Protocol (64-Byte Pakete mit Report ID `0x00` voran auf Windows)
  * Byte 0: `0x3F` (Write Prefix)
  * Byte 1: `(seq << 3) | command` (Sequence `1..31` + 3-Bit Feature-Kommando)
  * Byte 63: **CRC-8** (Polynom `0x07` über Bytes `1..62`)
  * `0b000`: Telemetrie abfragen (Kühlmittel-Temp, Pumpen-RPM, Lüfter-RPM)
  * `0b100`, `0b101`, `0b110`: 16 Pumpenkopf-LEDs im `(B, G, R)`-Format übertragen & committen (`corsair_h150i.py`)

### D. Corsair Slipstream Multi-Device Receiver (Status: Erkannt)
* **Hardware:** 2.4 GHz USB-Dongle für das Corsair Virtuoso RGB Wireless Headset
* **Seriennummer:** `14998df6000600fc`
* **Steuerungs-Endpunkte:**
  * `Interface #3`: `UsagePage: 0xFF42`, `Usage: 0x0001` (Col05) & `Usage: 0x0002` (Col06)
  * `Interface #3`: `UsagePage: 0xFF58`, `Usage: 0x0001` (Col07)
* **Protokoll:** Corsair Peripheral Protocol mit Sub-Device-Routing
* **Stand (pausiert, niedrige Priorität):** Schreiben nur über `HidD_SetOutputReport` auf Col05 mit Report-ID `0x02` (63 Byte Payload); `hidapi` `write` scheitert (Timeout). Col07 (`0xFF58`) nimmt keine Writes an. Auf Bragi-artige Kommandos (`probe_slipstream_bragi.py`) kam keine reproduzierbare Antwort.
* **Test mit HeadsetControl-Format (`probe_virtuoso.py`):** Virtuoso XT/SE sprechen Bragi auf Report `0x02` (`[0x02, target 0x09, cmd 1=SET/2=GET, property, 0, Wert LE]`, Antwort Report `0x01`; Properties: `0x02` Helligkeit 0-1000, `0x03` Modus 1/2 (Software), `0x0F` Akku). Dort sind die Dongle-PIDs `0x0A3E`/`0x0A64`; unser Dongle hat `0x0A40`. Ergebnis: jeder Write läuft 5 s in ein Timeout, keine Antwort auf Col05/06/07, auch nicht mit gestopptem `CorsairService`. Vermutlich anderes Protokoll (älteres Virtuoso RGB Wireless SE). Nächster Schritt bleibt ein USBPcap-Mitschnitt von iCUE beim Ändern der Headset-LED.

### E. 4x Corsair Vengeance RGB Pro RAM (Status: Fertig, Direct-Mode)
* **Bus:** SMBus (PIIX4/AMD FCH, IO-Basis `0x0B00`), per Scan verifiziert: SPD `0x50`–`0x53`, RGB `0x58`–`0x5B`
* **Ansteuerung:** PawnIO (signierter Treiber, `winget install namazso.PawnIO`) + Modul `pawnio\SmbusPIIX4.bin`, Python-Wrapper in `smbus_scan.py`. Als Administrator ausführen.
* **Protokoll (OpenRGB CorsairDRAMController):** Geräteinfo (Reg `0x61`/`0x21`/`0x40`): alle 4 Module VID `0x1B1C`, PID `0x0101`, FW 1.3.66, Protokoll 4. **Direct-Mode** (verifiziert): ein Block-Write auf Reg `0x31` mit `[10, 10×RGB, CRC8]` (32 Byte; CRC8 Poly `0x07`). Block-Write im PawnIO-Modul: `ioctl_smbus_xfer` mit Protokoll 5, 5 Zellen = 40 Byte LE, erstes Byte = Länge. Die statische Effekt-Konfiguration (Reg `0x82`, `set_static`) wurde bestätigt, hatte aber keinen sichtbaren Effekt.
* **Offen:** Hardware-Effekte/Modi (optional).

### F. Gigabyte Radeon RX 7800 XT Gaming OC (Status: Fertig, statische Farbe)
* **Bus:** GPU-I2C über `atiadlxx.dll` (`ADL2_Display_WriteAndReadI2C`, Line 1, Adresse `0x62`, nur ADL-Adapter 0 antwortet). Controller-Antwort auf `[0xAB,0…]`: `AB 10 52 03`.
* **Protokoll (OpenRGB RGBFusion2GPU):** 8-Byte-Writes. Modus: `[0x88, mode, speed, brightness(0–0x63), 0, zone+1, 0, 0]`; Farbe Zone 0/1: `[0xB0, mode, R,G,B (Z0), R,G,B (Z1)]`, Zone 2: `[0xB1, mode, R,G,B, 0,0,0]`, Zone 3/4: `[0x40, R,G,B, zone+1, 0,0,0]`; 5 Zonen; Speichern: `[0xAA, 0…]`.
* **Stolperstein:** ADL-I2C schlägt nach der `0xAB`-Abfrage zeitweise mit -1 fehl, daher Retry-Schleifen in `gigabyte_gpu.py`.
* **Offen:** Weitere Modi (Breathing, Wave, …) und Einzelzonen-Steuerung.

---

## 3. Vorhandene Skripte & Verwendung

> Die Python-Prototypen liegen archiviert im Ordner `legacy-python/` (Sonden in `legacy-python/probes/`); die Pfade unten gelten relativ dazu. Aktiv genutzt werden nur `scripts/discover_hardware.py` und `scripts/make_icons.py`. Die Rust-Workspace `rust/` ist die Basis des Projekts.

### `scanner.py`
Listet alle USB-HID Endpunkte für Corsair (`0x1B1C`) und Gigabyte/ITE (`0x048D`) inklusive Pfad, Interface und Usage-Details auf.
```powershell
.\venv\Scripts\python.exe scanner.py
```

### `gigabyte_b550.py`
Vollständiger CLI- und Modul-Treiber für das B550 Aorus Elite.
```powershell
# Firmware und Zonen prüfen
.\venv\Scripts\python.exe gigabyte_b550.py info

# Alle Zonen synchron setzen (z. B. Cyan)
.\venv\Scripts\python.exe gigabyte_b550.py set --color 00E5FF

# Spezifische ARGB-Zone steuern
.\venv\Scripts\python.exe gigabyte_b550.py set --zone d_led1 --color FF0055

# Mainboard-LEDs ausschalten
.\venv\Scripts\python.exe gigabyte_b550.py off
```

### `smbus_scan.py` / `corsair_vengeance.py` (Admin-Terminal)
```powershell
.\venv\Scripts\python.exe smbus_scan.py
.\venv\Scripts\python.exe corsair_vengeance.py set --color 00E5FF
.\venv\Scripts\python.exe corsair_vengeance.py off
```

### `gigabyte_gpu.py`
```powershell
.\venv\Scripts\python.exe gigabyte_gpu.py info
.\venv\Scripts\python.exe gigabyte_gpu.py set --color 00E5FF --brightness 200
.\venv\Scripts\python.exe gigabyte_gpu.py off
```

### `rgb.py` (gemeinsame CLI, Admin-Terminal, auf Hardware getestet)
Steuert Board, Lüfter (Node CORE), AIO, RAM und GPU gemeinsam. Geräte: `board,fans,aio,ram,gpu`.
```powershell
.\venv\Scripts\python.exe rgb.py devices
.\venv\Scripts\python.exe rgb.py set --color 00E5FF --brightness 200 [--only ram,gpu]
.\venv\Scripts\python.exe rgb.py off
.\venv\Scripts\python.exe rgb.py effect NAME [--speed 0.3] [--color RRGGBB]   # Strg+C beendet, schaltet danach alles aus
```
Effekte: `static rainbow breathe comet fire aurora` | systemreaktiv: `cpu gpu ram temp audio system`.
`system` = Pumpenkopf/Board: CPU-Last, GPU: GPU-Last, RAM: Auslastung als Pegel, Lüfter: Wassertemperatur (blau 28 °C .. rot 45 °C).
`audio` = WASAPI-Loopback-FFT (Bass vorne, Höhen hinten, RAM als Pegel). Module: `effects.py`, `metrics.py`. Zusatzpakete: psutil, numpy, soundcard.

### `dualsense.py` (PS5-Controller, USB)
Lightbar per Output-Report `0x02` (VID `054C`, PID `0CE6`), als Gerät `pad` in `rgb.py` eingebunden (Audio: Pegel der unteren 8 Bänder, Farbe nach lautestem Band). Bluetooth nicht unterstützt (anderes Report-Format mit CRC). Controller wird nur beim Effektstart erkannt.
```powershell
.\venv\Scripts\python.exe dualsense.py set --color FF0055
.\venv\Scripts\python.exe dualsense.py off
```

### `daemon.py` (Auto-Audio bei Spotify)
Startet `rgb.py effect audio`, sobald `Spotify.exe` Ton ausgibt (pycaw-Peakmeter), sonst läuft der Ruhe-Effekt. Admin-Terminal, Strg+C beendet und schaltet alles aus.
Einstellungen in `rgb_config.json` (live neu gelesen, später per Rust-Oberfläche editierbar): `idle_effect` (auch `off`), `idle_color`, `idle_speed`, `brightness`, `auto_audio` (an/aus), `player`, `stop_delay`.
Autostart: Aufgabenplanung, "Mit höchsten Berechtigungen ausführen", Aktion `venv\Scripts\python.exe daemon.py`.

### `tetris_fans.py`
Tetris-Bot auf den 3 Frontlüftern (Spielfeld 3x9, Mitte unsichtbar), Optionen `--fps`, `--brightness`, `--mirror`, `--shift`. Verifiziert.

**Lüfter-Layout am Node CORE** (je Lüfter 8 LEDs, Ring im Uhrzeigersinn, LED 0 ca. 1:30 Uhr):
LEDs 0–7 vorne unten, 8–15 vorne mitte, 16–23 vorne oben, 24–31 hinten, 32–39 oben rechts, 40–47 oben links.
`rgb.py` nutzt dafür räumliche X-Positionen (`FAN_X`, `X_BOARD`, `X_AIO`, `X_RAM`, `X_GPU`) für eine Welle von links (Front) nach rechts (hinten).

### `tetris_ram.py`
Tetris-Bot auf den 4 RAM-Riegeln (4 Spalten x 10 Zeilen), Admin-Terminal.

### `probe_corsair_core.py`
Verifiziert die USB-HID Low-Level Kommunikation mit dem Lighting Node CORE (liest Firmware und Device-ID).
```powershell
.\venv\Scripts\python.exe probe_corsair_core.py
```

---

## 4. Architektur- & Entwicklungsstrategie (Python -> Rust)

Wir verfolgen einen zweistufigen Ansatz:

### Phase 1: Prototyping & Reverse-Engineering in Python (abgeschlossen, archiviert)
* **Ziel:** Schnelle Ermittlung und Verifikation aller proprietären Byte-Pakete, Checksums, Initialisierungssequenzen und Register direkt an der realen Hardware.
* **Vorteil:** Keine Compile-Zyklen, interaktive REPL/Tests, sofortiges Feedback bei Byte-Änderungen.

### Phase 2: Portierung nach Rust (Stand: Produktivbetrieb mit Tauri-v2-App)
* Workspace `rust\` mit:
  * `rgb-core`: Treiber (`board` 7 Zonen, `fans`, `aio`, `ram` via PawnIO, `gpu` 5 Zonen via ADL, `pad` USB, `macropad` via VialRGB Raw HID), Effekte (`static`, `gradient` Multi-Stop, `rainbow`, `breathe`, `comet`, `fire`, `aurora`, `tetris` RAM, `tetris_fans` Frontlüfter, `ambilight` Screen-Sync, `reactive`, `cpu`, `gpu`, `ram`, `temp`, `system`, `audio`, `audio_pulse`, `audio_vu`), Metriken (CPU/RAM, GPU-Last, Audio-FFT mit Gain, Screen-Sampler, Input-Puls), Config & Multi-Player-Erkennung (`Spotify.exe, vlc.exe` oder `*`).
  * `rgb-cli`: `rgb.exe` (CLI) und `rgb-daemon.exe` (fensterloser Hintergrunddienst ohne UI).
  * `rgb-tauri` (`Lumen`): Einheitliche Tauri-v2-Desktop-App (`rust\target\release\Lumen.exe`) mit eigenem Multi-Layer-Render-Loop (Compositor + 380 ms Crossfades + Gamma/Weißabgleich), Auto-Reconnect für alle Treiber, Power-/Lock-Screen-Stealth, Regel-Engine (`process`/`time`/`temp`), Temp-Wächter, lokaler HTTP-API (`127.0.0.1:27182`), rotierendem File-Log (`Lumen.log`), Single-Instance-Schutz, deklarativer `hardware.json`-Unterstützung und dynamischem System-Tray.
* **Tauri-UI (`rust\rgb-tauri\ui\`):** Hardware-Studio Dark Mode im 3-Spalten-Layout:
  * Header: Profil-Switcher + Profil-Verwaltung (Duplizieren, Umbenennen, Löschen, JSON-Import/Export), Undo/Redo (`Strg+Z`/`Strg+Y`), Einstellungen-Modal (Autostart, Auto-Audio Pro, Regeln, API, `hardware.json`-Export).
  * Linke Sidebar: Geräte mit SVG-Icons, animierten Switches, Kalibrierung (Gamma/Weißabgleich) & Gruppenverwaltung.
  * Mitte: Interaktiver 2D-HTML5-Canvas mit echten Hardware-Silhouetten, PC-Gehäuse-Kontur, Anker (Hardware-Karten und Smart-Home-Lampen docken an PC-Gehäuse, Monitor oder Raum an und wandern mit), Snap-Ausrichtung, Zoom/Pan und Hover-Test-Blitz.
  * Rechte Sidebar: Effekt-Karten-Grid, Multi-Stop-Gradient-Editor, Compositor-Overlay-Ebene und Offline-Hardware-Beleuchtung.
  * Footer: klickbarer Diagnose- & Log-Button, 16-Band-Audio-Equalizer und Telemetrie-Balken (die FPS-Anzeige wurde entfernt).
  * Canvas: runde Lüfter, verschieb-/skalierbares PC-Chassis, dynamischer Raum für Smart-Home/Peripherie, Monitor-Zone für Screen-Sync (`screen_box`), Mehrfachauswahl und Gruppen-Drag&Drop.
* Build: `cd rust; cargo build --release -p rgb-tauri` -> `rust\target\release\Lumen.exe` (enthält `requireAdministrator`-Manifest für PawnIO-RAM-Zugriff).
* Die Aufgabe **"RGB Daemon"** in der Aufgabenplanung startet `rust\target\release\Lumen.exe --minimized`.
* **Vorlage für andere PCs:** `TEMPLATE_GUIDE.md` + `scripts\discover_hardware.py` (Read-Only Hardware-Scan) + `scripts\make_icons.py` (Multi-Size-Icon-Generator).
* Die Python-Version bleibt als Referenz in `legacy-python/`.
* **Plattformen:** Windows (voll), Linux (AppImage) und macOS Apple Silicon (`.dmg`; kein SMBus-RAM/AMD-GPU-I2C). CI: `.github/workflows/release.yml` und `forge.yml`.
* **Härtung:** Cross-Origin/CSRF-Guard der lokalen API, WASM-Fuel-Limit (`50_000`), Host-Checks für Smart Home/Nanoleaf, App-Slug-Sanitizing im Build-Generator, lock-/allokationsfreier Audio-Callback (kein Knacken bei Headsets), 10-s-Backoff für offline Smart-Home-Ziele.

---

## 5. Produkt-Roadmap & Ausbauplan (Masterplan)

Alle fünf Ausbauphasen (A–E) sind implementiert und verifiziert:
- **Phase A (Fundament & Release):** GitHub-Release-Workflow (Windows `.exe`/Setup + Linux `.AppImage` + Checksummen), `macropad` in Offline-Liste, dynamisches Tray-Menü, Profil-/Gruppen-CRUD, Single-Instance-Schutz, File-Logger (`Lumen.log`) + Diagnose-Modal.
- **Phase B (Studio-UI & Animationen):** Hardware-Studio-Design, SVG-Geräte-Icons, animierte Switches/Sliders, Undo/Redo & Shortcuts, Multi-Stop-Gradient-Editor, Effekt-Karten, echte Hardware-Silhouetten + Gehäuse-Raster/Snap/Zoom/Hover-Test, weiche 380-ms-Crossfades, 16-Band-Equalizer & Telemetrie-Balken.
- **Phase C (Profi-Engine):** Compositor-Overlay-Ebene (`add`/`alpha`/`mask`/`normal`), Gamma- & Weißabgleich-Kalibrierung, Lüfter-Tetris (`tetris_fans`), Screen-Sync (`ambilight`), `audio_pulse`/`audio_vu` + Gain, Eingabe-Puls (`reactive`) und Benachrichtigungs-Flash.
- **Phase D (System-Intelligenz):** Windows-Lock-Screen-/Standby-Stealth (`system.rs`), Auto-Reconnect für alle Treiber, Multi-Player-Audio (`*` / Liste), Wassertemp-Wächter und Regel-Engine (Prozess/Uhrzeit/Temperatur).
- **Phase E (Baukasten & API):** Deklarative `hardware.json`, lokale HTTP-API (`127.0.0.1:27182`: `/status`, `/profile`, `/brightness`, `/notify`, `/off`), 7-Zonen-Board & 5-Zonen-GPU, veraltete `rgb-gui` entfernt.
- **Weiterhin pausiert (niedrige Priorität):** Slipstream-Headset (`0x1B1C:0x0A40`, erfordert USBPcap-Mitschnitt von iCUE).

### Ausbau-Plan Phase F–J (Modulare Plattform)
Alle Zusatzmodule lassen sich im Einstellungs-Reiter **Module** gezielt ein- und ausschalten (damit Nutzer/Freunde nur das sehen und ausführen, was auf ihrem System vorhanden ist):

- **Phase F – Modul-Schalter & Release-Fix:**
  * Einstellungs-Dialog auf saubere **Tabs** umstellen (*Allgemein*, *Module*, *Automatisierung*, *Cooling*, *Smart Home*, *Nanoleaf*, *Plugins & Forge*).
  * `ModuleConfig` in `rgb_profiles.json` (`smarthome`, `h150i_cooling`, `nanoleaf`, `openrgb_bridge`, `wasm_plugins`, `forge`, `local_api`, `ambilight`, `audio_pro`).
  * `.github/workflows/release.yml`: `artifacts` vor `sha256sum`/`gh release` flach in `release_files/` sammeln.
- **Phase G – Raum- & Smart-Home-Ökosystem (Home Assistant, Yeelight & WLED):**
  * **Home Assistant:** REST-Sync (`light.*` Entitäten, z. B. Yeelight Stripes & Leuchten), automatische Entity-Erkennung (`GET /api/states`), gedrosselte Updates mit Änderungs-Schwelle, freie Zuordnung zu Canvas-Position/Global.
  * **Yeelight LAN & WLED/DDP:** Direkte TCP-LAN-Steuerung (Port `55443`) und WLED-DDP-UDP-Streaming (Port `4048`) sowie Darstellung als Raum-Karten im 2D-Canvas.
- **Phase H – H150i Cooling & Lüfter-/Pumpenkurven:**
  * CoolIT/Platinum-Protokoll (`CMD_SET_COOLING = 0x14`) in `h150i.rs`: Auslesen von Pump-/Lüfter-RPM & Duty, Pumpenmodus (*Leise* / *Ausbalanciert* / *Extrem*), Festwert oder 7-Punkt-Kurve (`°C -> %`) pro Lüfterkanal.
  * Interaktiver Kurven-Editor + Live-RPM-Telemetrie im Cooling-Tab.
- **Phase I – Direkte Nanoleaf-Steuerung (ohne Home Assistant):**
  * Lokale OpenAPI (`Port 16021`): 1-Klick-Pairing (`POST /api/v1/new`), Auslesen des echten Wand-Layouts (`panelLayout/layout`) und Echtzeit-UDP-Streaming (`extControl v2`, Port `60222`) inklusive Darstellung der realen Panel-Geometrie im 2D-Canvas.
- **Phase J – Cross-Vendor-Plugin-System (OpenRGB + WASM) & Custom-Build-Generator (früher „Lumen Forge“):**
  * **OpenRGB-SDK-Bridge:** Nativer TCP-Client (Port `6742`, `ORGB`-Protokoll) bindet beliebige Dritt-Hardware (ASUS, MSI, Razer, …) direkt in Canvas & Effekte ein.
  * **Plugin-Loader (`plugins/`):** Sandboxed WebAssembly-Plugins (`.wasm` via `wasmi`) für eigene Effekte/Protokolle sowie deklarative `.rgbplugin.json` HID-Treiber.
  * **Custom-Build-Generator:** In-App-Generator & Scanner (`discover_local_hardware` / `discover.json`-Upload), automatisches Hardware-Mapping, Export von `hardware.json` + Forge-Build-Konfig und GitHub-Actions-Workflow (`.github/workflows/forge.yml`) für maßgeschneiderte Freunde-Releases.
