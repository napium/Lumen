# Lumen

![Lumen](branding/banner.jpg)

Schlanke, ressourcenschonende Desktop-RGB-Steuerung und Lichtzentrale in **Rust + Tauri v2** – ohne Hintergrund-Bloatware wie iCUE, RGB Fusion oder Armoury Crate.  
Steuert interne PC-Hardware direkt über **USB-HID**, **SMBus** und **GPU-I2C** und bindet auf Wunsch auch **Smart-Home-Raumlicht** (Home Assistant, Yeelight, WLED, Nanoleaf), **H150i-Lüfterkurven**, **OpenRGB** und **WASM/HID-Plugins** ein.

> **Ausführliches Benutzerhandbuch:** Alle Einstellungen, Smart-Home-Anleitungen, API-Endpunkte und Fehlerbehebung findest du in **[DOKUMENTATION.md](DOKUMENTATION.md)**.

![Lumen – 2D-Canvas mit Raum, PC-Gehäuse und Monitor-Zone für Screen-Sync](screenshots/05-screenshot-ambilight.png)

---

## Features

- **2D-Live-Canvas & Studio:** Geräte per Drag & Drop wie im eigenen Gehäuse anordnen (Gehäuse-Kontur verschieb- und skalierbar, Karten und Smart-Home-Lampen (Home Assistant, Yeelight, WLED, Nanoleaf) docken automatisch an PC-Gehäuse, Monitor oder Raum an und wandern mit dem jeweiligen Bereich mit, Snap-Hilfslinien, Mausrad-Zoom & Pan); LEDs live anzeigen (Lüfter kreisrund), einzeln per Klick oder Auswahlrechteck einfärben, per Hover-Test aufblitzen lassen und Änderungen mit **Undo / Redo** (`Strg+Z` / `Strg+Y`) zurücknehmen. Sobald Smart-Home-Lampen, Nanoleaf, Peripherie oder ein Monitor vorhanden sind, erscheint automatisch ein **Raum** um das Gehäuse.
- **Mehrfachauswahl & Gruppen:** Geräte per Auswahlrechteck oder `Shift`/`Strg` in der Liste markieren und per Drag & Drop (auch Smart-Home/Nanoleaf) in Gruppen verschieben. Einzelne Gruppen lassen sich vom Audio-Visualizer ausklammern.
- **Screen-Sync mit Monitor-Zone:** Im Canvas gibt es ein frei skalierbares PC-Gehäuse und einen verschieb- und skalierbaren Monitor mit Live-Vorschau; Lampen werden anhand ihrer Position zum Bildschirm zugeordnet.
- **Szenen, Lüfterkurven-Editor & Co.:** 1-Klick-Szenen, ziehbarer SVG-Lüfterkurven-Editor, Rechtsklick-Kontextmenü, Deutsch/Englisch, Erststart-Onboarding und **automatischem Update** (Ein-Klick-Download, signiert, mit Neustart) über GitHub Releases.
- **Dynamische Hardware-Erkennung & Gerätetest (`↻ Erkennen`):** Erkennt unterstützte Mainboards (Gigabyte ITE), GPUs (Gigabyte AMD), RAM-Riegel (1–8 Stück auf SMBus), Corsair-Lüfter/AIOs, DualSense-Controller, Logitech-Lightspeed-Mäuse (HID++, z. B. G305, 1 LED) und beliebige QMK/VialRGB-Tastaturen automatisch zur Laufzeit – inklusive R/G/B/Weiß-Hardware-Test und einstellbarer Lüfter-LED-Anzahl (`24`–`204`).
- **20 Effekte, Compositor & Kalibrierung:** `System`, `Statisch`, `Verlauf` (2–6 Stopps), `Atmen`, `Regenbogen`, `Komet`, `Feuer`, `Aurora`, `Tetris (RAM)`, `Tetris (Lüfter)`, `Screen-Sync (Ambilight)`, `Eingabe-Puls`, `Wassertemp`, `CPU-Last`, `GPU-Last`, `RAM-Pegel`, `Audio Welle / Bass / VU` und `Aus` – kombinierbar über eine zweite **Overlay-Ebene (Compositor)** sowie **Gamma & RGB-Weißabgleich** pro Gerät.
- **Offline- / Hardware-Beleuchtung:** Speichert eigenständige Beleuchtungsmodi direkt im Controller/Flash (Mainboard, GPU, Node CORE, RAM, VialRGB), damit sie beim Booten und nach dem Beenden aktiv bleiben.
- **Auto-Audio & Mini-Equalizer:** Erkennt aktive Wiedergabe (einzelne `.exe`-Liste oder `*` für alle Apps unter Windows via WASAPI, `playerctl` unter Linux, `osascript` unter macOS; der Audio-Visualizer nutzt unter macOS ScreenCaptureKit) mit einstellbarem Nachlauf, Empfindlichkeit und 16-Band-Spektrum im Footer.
- **H150i Cooling & Lüfterkurven:** Liest Kühlmitteltemperatur sowie Pumpen-/Lüfterdrehzahlen aus und steuert Pumpenmodus (*Leise / Ausbalanciert / Extrem*) sowie 7-Punkt-Lüfterkurven. Zu finden im Lüfter-Fenster (Icon links neben dem Zahnrad).
- **Mainboard-Lüfter (Windows via PawnIO, Linux via hwmon):** Liest Drehzahlen und Sensoren eines ITE-Super-I/O-Chips (getestet: IT8688E) und steuert pro Kanal BIOS-Automatik, feste Drehzahl oder Kurve (Mindestdrehzahl 20 %). Beim Beenden übernimmt wieder das BIOS (unter Windows nach einem Absturz beim nächsten Start von Lumen). Ebenfalls im Lüfter-Fenster.
- **Smart Home & Raumlicht:** Synchronisiert den Raum direkt über **Home Assistant** (REST + Discovery), **Yeelight LAN TCP**, **WLED DDP** (UDP Echtzeit) und **Nanoleaf Direktsteuerung** (OpenAPI-Pairing + UDP v2) – mit eigener Helligkeit pro Gerät.
- **Automatisierung, Schutz & Lokale HTTP-API:** Automatisches Stealth bei Windows-Sperre / Monitor-Standby, Wassertemp-Warnung, Spielprofile (automatischer Profilwechsel beim Spielstart) sowie eine lokale HTTP-API (`127.0.0.1:27182`) für Stream Deck & Skripte.
- **Smartphone-Companion (PWA):** Steuert Profile, Effekt, Farbe, Helligkeit, Geschwindigkeit und Smart-Home-Geräte (Home Assistant, Yeelight, WLED, Nanoleaf) per Webapp im WLAN. Aktivierung unter *Einstellungen → Automatisierung*, Kopplung per QR-Code (Standard: aus, Port `27183`, nur private Netze, Token-geschützt).
- **Spiele-Integration (optionale Module, standardmäßig aus):** **CS2 Game State Integration** (Port `27184`, Teamfarbe CT/T, Bombe gelegt/entschärft/explodiert), **Razer-Chroma-REST-Emulator** (Port `54235`, nur REST-API, nicht das SDK) und **SteelSeries-GameSense-Emulator** (Port `51248`). Die CS2-Anbindung wurde bisher nur mit simulierten Payloads getestet.
- **OpenRGB Bridge, Plugins & Custom-Build-Generator:** Bindet OpenRGB-SDK-Geräte (`6742`) ein – übernommene Geräte lassen sich in der 2D-Ansicht positionieren, nicht übernommene bleiben unangetastet –, lädt eigene `.wasm`-Effekte (Sandbox mit Fuel-Limit) und `.rgbplugin.json`-HID-Geräte aus `plugins/` und erzeugt mit dem **Custom-Build-Generator** maßgeschneiderte Builds für weitere PCs.
- **Sicherheit:** Lokale API nur auf `127.0.0.1`, Änderungen nur per `POST`, mit Prüfung von `Origin` und `Host`; Companion-Server nur für Geräte im lokalen Netz und nur nach Kopplung (Token als SHA-256-Hash gespeichert, Verbindung unverschlüsselt); Smart-Home-Token verschlüsselt (Windows DPAPI); Plugins erst nach Bestätigung, mit Größen- und Speicherlimits.
- **Profile, Tray & Diagnose:** JSON-Profile mit Duplizieren/Umbenennen/Export/Import, System-Tray mit Schnellschaltern, Einzelinstanz-Schutz und integriertes Diagnose-/Log-Fenster (`Lumen.log`).
- **Modulare Architektur:** Jedes optionale Modul (Smart Home, Cooling, Nanoleaf, OpenRGB, Plugins, Forge, HTTP-API) lässt sich im Einstellungs-Menü (`⚙`) einzeln deaktivieren.

---

## Screenshots

**Szenen, Effekte und Live-Canvas** – Geräte frei im Gehäuse anordnen, Effekte per Klick wählen:

![Hauptansicht mit Szenen, Effekten und 2D-Canvas](screenshots/01-screenshot-main.png)

**Eigener Geräte-Effekt, Kalibrierung und Tetris auf dem RAM** – jedes Gerät lässt sich einzeln überschreiben (hier: *Tetris (RAM)* auf den Vengeance-Riegeln):

![Geräte-Override mit Tetris (RAM) und Farbkalibrierung](screenshots/04-screenshot-tetris-ram.png)

**Einstellungen & Module** – Autostart, Auto-Audio und Werkzeuge sowie einzeln abschaltbare Module:

| Allgemein | Module |
| :---: | :---: |
| ![Einstellungen: Allgemein](screenshots/02-screenshot-options-1.png) | ![Einstellungen: Module](screenshots/03-screenshot-options-2.png) |

---

## Schnellstart (fertiges Release)

Lade dir unter **[Releases](https://github.com/napium/Lumen/releases)** das passende Paket herunter:
- **Windows:** `Lumen.exe` (portabel) oder `Lumen_..._x64-setup.exe`
- **Linux:** `Lumen_..._amd64.AppImage` (`chmod +x Lumen_*.AppImage && ./Lumen_*.AppImage`)
  - Läuft seit 0.6.4 mit Einschränkungen: USB-HID-Geräte (Mainboard-RGB, Corsair, DualSense, VialRGB), Smart Home, Effekte, Audio-Visualizer (PulseAudio/PipeWire, benötigt `pactl` und `parec`) und Mainboard-Lüfter (über den Kernel-Treiber `it87`/`nct6775`) funktionieren. **Nicht verfügbar:** Screen-Sync (ausgeblendet), SMBus-RAM und AMD-GPU-I2C (Windows-only). Für den Zugriff ohne `sudo` die udev-Regel aus `scripts/70-lumen.rules` installieren (siehe Abschnitt Voraussetzungen).
- **macOS (Apple Silicon):** `Lumen_..._aarch64.dmg` (USB-HID-Geräte, Smart Home, Effekte, Audio-Visualizer & Screen-Sync – dafür einmalig die Berechtigung *Bildschirmaufnahme* erteilen; SMBus-RAM und AMD-GPU-I2C sind Windows-only)
  - Meldet macOS „Lumen.app ist beschädigt“ (die App ist nicht von Apple notarisiert), nach dem Kopieren nach `/Programme` einmal ausführen: `xattr -cr /Applications/Lumen.app`

### Hinweise für Windows
- **RAM-Steuerung (SMBus):** Erfordert [PawnIO](https://pawnio.eu) (`winget install namazso.PawnIO`), das Modul `pawnio\SmbusPIIX4.bin` (AMD FCH) sowie **Administratorrechte**.
- **GPU-Steuerung:** Benötigt den installierten AMD-Treiber (`atiadlxx.dll`).
- **Autostart:** Kann im Einstellungs-Menü (`⚙ → Allgemein`) aktiviert werden (Windows: Aufgabenplanung-Aufgabe `RGB Daemon` mit `--minimized`; Linux: `.desktop`-Datei; macOS: LaunchAgent).
- **Einstellungen:** Unter Windows installiert Lumen nach `C:\Program Files\Lumen`; `rgb_profiles.json`, `rgb_config.json` und `Lumen.log` liegen dann in `%APPDATA%\Lumen`. Portabel oder selbst gebaut liegen sie im Ordner der `.exe` bzw. in einem übergeordneten Ordner, in dem sie bereits existieren.
- **Konkurrierende RGB-Software** (iCUE, RGB Fusion usw.) sollte deaktiviert sein, da sie sonst auf dieselben HID-Endpunkte schreibt.

*(Hinweis: Das vorkompilierte Release ist auf das Referenz-Setup zugeschnitten. Wie du Lumen für **deinen eigenen PC oder Freunde** anpasst, steht im nächsten Abschnitt.)*

---

## Anleitung: Eigene Version für deinen PC (oder Freunde) erstellen

Lumen ist bewusst als **Baukasten** aufgebaut, damit du oder eine KI (z. B. GitHub Copilot CLI) die Software schnell auf beliebige Hardware zuschneiden können.

### Voraussetzungen zum Selbst-Bauen

**Windows:**
- [Rustup](https://rustup.rs/) (`stable-x86_64-pc-windows-msvc`)
- Visual Studio Build Tools (Desktopentwicklung mit C++)
- Python 3 mit `hidapi` (nur für das Hardware-Scan- und Icon-Skript in `scripts/`):
  ```powershell
  python -m venv venv
  .\venv\Scripts\pip install hidapi
  ```
- Optional für RAM-SMBus: `winget install namazso.PawnIO`

**Linux (Debian / Ubuntu):**
```bash
sudo apt-get update
sudo apt-get install -y build-essential pkg-config libwebkit2gtk-4.1-dev \
  libappindicator3-dev librsvg2-dev patchelf libasound2-dev libudev-dev libusb-1.0-0-dev
```
*(Für USB-HID ohne `sudo` unter Linux die mitgelieferte udev-Regel installieren: `sudo cp scripts/70-lumen.rules /etc/udev/rules.d/ && sudo udevadm control --reload && sudo udevadm trigger`. Für die Mainboard-Lüfter zusätzlich den Kernel-Treiber laden: `sudo modprobe it87` (bzw. `nct6775`), dauerhaft über `/etc/modules-load.d/`.)*

---

### Schritt 1: Hardware auf dem Ziel-PC scannen (Read-Only)

Klone das Repository und starte den Hardware-Scanner (schreibt nichts auf die Hardware):

```powershell
git clone https://github.com/napium/Lumen.git
cd Lumen
.\venv\Scripts\python.exe scripts\discover_hardware.py
```

Das Skript listet automatisch auf:
- **Mainboard** (`Win32_BaseBoard`)
- **GPUs** inkl. PCI `VEN_...&DEV_...&SUBSYS_...`
- **RAM-Module** & ob PawnIO installiert ist
- **Alle USB-HID-Geräte** bekannter RGB-Hersteller (`Corsair`, `Gigabyte`, `ASUS`, `MSI`, `ASRock`, `NZXT`, `Lian Li`, `Razer`, `Logitech`, `Sony`, …) inkl. `VID:PID`, `interface`, `usage_page`, `usage`
- **Laufende Hersteller-Dienste**, die blockieren könnten

---

### Schritt 2A: Automatisch von einer KI anpassen lassen (empfohlen)

Das Repository enthält in **`TEMPLATE_GUIDE.md`** eine fertige Bauanleitung für KI-Assistenten.  
Öffne Copilot CLI (oder eine andere Coding-KI) im geklonten Ordner und gib z. B. diesen Prompt ein:

> Lies `TEMPLATE_GUIDE.md` und führe `scripts/discover_hardware.py` aus.  
> Passe danach die Treiber in `rust/rgb-core`, das 2D-Layout in `rust/rgb-tauri/src/engine.rs` und `ui/app.js` sowie Branding/Icon auf meine Hardware an (meine Lüfter haben X LEDs pro Lüfter und sind so im Gehäuse angeordnet: …). Baue anschließend das Release.

---

### Schritt 2B: Manuell anpassen

1. **Treiber prüfen / ergänzen (`rust\rgb-core\src\`):**
   - **Lüfter-LEDs anpassen:** In `nodecore.rs` `LEDS` ändern (z. B. `48` für 6× SP Pro, `96` für 6× LL120, `204` für 6× QL).
   - **GPU-Subsystem-ID anpassen:** In `gpu.rs` `SUBSYS` auf die Ausgabe von `discover_hardware.py` setzen (`SUBSYS_24131458` → `("1002", "747E", "2413", "1458")`).
   - **RAM-Slots anpassen:** In `ram.rs` `ADDRESSES` auf die bestückten DIMM-Adressen kürzen/erweitern (mit `legacy-python\smbus_scan.py` als Admin ermittelbar).
   - **Neue Hersteller einbinden:** Neues Modul nach dem Vorbild von `board.rs` (Feature-Reports) oder `nodecore.rs` (Output-Reports) erstellen, das `Device`-Trait implementieren und in `rgb-core\src\lib.rs` (`open_devices`) registrieren.
2. **2D-Gehäuse-Karten anordnen (`rust\rgb-tauri\src\engine.rs` & `ui\app.js`):**
   - In `KNOWN_SPECS` und `local_layout()` die Karten (`id`, `hw_id`, `led_offset`, `default_leds`, `default_pos`) passend zum Gehäuse definieren. Ein physischer Controller (z. B. Node CORE) kann über `led_offset` in mehrere Karten (Front, Oben, Hinten) aufgeteilt werden.
   - In `ui\app.js` unter `getBoxSize(dev)` die Pixelgröße der Karten anpassen.
3. **Optional: Eigenes Branding & Icon:**
   - App-Name in `rust\rgb-tauri\Cargo.toml` (`[[bin]] name`), `tauri.conf.json`, `src\main.rs` und `ui\index.html` ändern.
      - Neues Multi-Size-Icon generieren: `python scripts\make_icons.py` (erzeugt `.ico`, `.png`, `.icns` und `ui\logo.png`; oder eigene Dateien in `rust\rgb-tauri\icons\` ablegen).

---

### Schritt 3: Release bauen & starten

**Standalone-Binary (schnell):**
```powershell
cd rust
cargo build --release -p rgb-tauri
```
Die fertige Datei liegt unter `rust\target\release\Lumen.exe` (unter Linux: `rust/target/release/Lumen`).

**Vollständiges Paket mit Tauri CLI (NSIS-Installer unter Windows / `.AppImage` unter Linux / `.dmg` unter macOS):**
```powershell
cargo install tauri-cli --version "^2"
cd rust\rgb-tauri
cargo tauri build
```

---

## Referenz-Hardware & CLI

Die Python-Prototypen liegen archiviert in `legacy-python/` (Sonden in `legacy-python/probes/`); die Rust-Workspace in `rust/` ist die Basis des Projekts.

| Komponente | Schnittstelle | Rust-Modul | Python-Prototyp (`legacy-python/`) |
| :--- | :--- | :--- | :--- |
| Gigabyte B550 Aorus Elite (IT5702) | USB-HID | `board.rs` | `gigabyte_b550.py` |
| Corsair Lighting Node CORE | USB-HID | `nodecore.rs` | `corsair_node_core.py` |
| Corsair H150i RGB PRO XT (AIO) | USB-HID | `h150i.rs` | `corsair_h150i.py` |
| Corsair Vengeance RGB Pro (RAM) | SMBus (PawnIO) | `ram.rs` | `corsair_vengeance.py` |
| Gigabyte RX 7800 XT (RGB Fusion 2) | GPU-I2C (ADL) | `gpu.rs` | `gigabyte_gpu.py` |
| Sony DualSense (USB-Hotplug) | USB-HID | `dualsense.rs` | `dualsense.py` |
| Logitech Lightspeed-Maus (z. B. G305, Hotplug) | USB-HID (HID++ 2.0, Feature `0x8070`) | `logitech.rs` | – |

Zusätzlich steht die CLI (`rust\target\release\rgb.exe`) bereit:
```powershell
rgb.exe devices
rgb.exe set --color 00E5FF --only fans --hold 10
rgb.exe effect rainbow --speed 0.3 --brightness 200
rgb.exe off
```

Vollständige Einstellungs- & Smart-Home-Anleitung: [DOKUMENTATION.md](DOKUMENTATION.md) · KI-Vorlage: [TEMPLATE_GUIDE.md](TEMPLATE_GUIDE.md).
