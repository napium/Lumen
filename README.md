# SpectraSync

Schlanke, ressourcenschonende Desktop-RGB-Steuerung in **Rust + Tauri v2** – ohne Hintergrund-Bloatware wie iCUE, RGB Fusion oder Armoury Crate.  
Steuert kompatible Hardware direkt über **USB-HID**, **SMBus** und **GPU-I2C**, inklusive interaktiver **2D-Live-Vorschau**, **Auto-Audio-Visualizer**, **RAM-Tetris**, **System-Tray** und **Autostart-Toggle**.

---

## Features

- **2D-Live-Canvas:** Geräte frei per Drag & Drop wie im eigenen Gehäuse anordnen; LEDs in Echtzeit mit 30 FPS anzeigen und per Klick oder Auswahlrechteck einzeln einfärben.
- **Zonen & Gruppen:** Geräte einzeln, als Gruppe oder global steuern (inkl. individueller Helligkeit und An/Aus-Toggle).
- **Effekte:** `Statisch`, `Farbverlauf`, `Atmen`, `Regenbogen`, `Komet`, `Feuer`, `Aurora`, `Tetris (RAM)` sowie systemreaktive Modi (`System`, `CPU`, `GPU`, `RAM`, `Wassertemp`, `Audio-Visualizer`).
- **Auto-Audio:** Erkennt automatisch aktive Wiedergabe (z. B. `Spotify.exe` unter Windows via WASAPI, `playerctl` unter Linux) und wechselt bei Stille zurück zum Ruhe-Effekt.
- **Profile & Tray:** Profile als JSON (`rgb_profiles.json`), Profil-Schnellwechsel im System-Tray, Schließen minimiert in den Tray, **Beenden** aktiviert die gespeicherte Hardware-Beleuchtung (oder schaltet alle LEDs aus).
- **Offline- / Hardware-Beleuchtung:** Speichert eigenständige Einstellungen direkt in Mainboard (IT5702), GPU (RGB Fusion 2), Lüfter-Controller (Node CORE) und RAM (Vengeance RGB Pro), damit sie beim Booten und ohne laufendes Programm angezeigt werden (inkl. optionaler Geräte-Ausnahmen).

---

## Schnellstart (fertiges Release)

Lade dir unter **[Releases](https://github.com/napium/SpectraSync/releases)** das passende Paket herunter:
- **Windows:** `SpectraSync.exe` (portabel) oder `SpectraSync_..._x64-setup.exe`
- **Linux:** `SpectraSync_..._amd64.AppImage` (`chmod +x SpectraSync_*.AppImage && ./SpectraSync_*.AppImage`)

### Hinweise für Windows
- **RAM-Steuerung (SMBus):** Erfordert [PawnIO](https://pawnio.eu) (`winget install namazso.PawnIO`), das Modul `pawnio\SmbusPIIX4.bin` (AMD FCH) sowie **Administratorrechte**.
- **GPU-Steuerung:** Benötigt den installierten AMD-Treiber (`atiadlxx.dll`).
- **Autostart:** Kann direkt oben rechts in der App aktiviert werden (legt eine Aufgabenplanung-Aufgabe `RGB Daemon` mit `--minimized` an).
- **Konkurrierende RGB-Software** (iCUE, RGB Fusion usw.) sollte deaktiviert sein, da sie sonst auf dieselben HID-Endpunkte schreibt.

*(Hinweis: Das vorkompilierte Release ist auf das Referenz-Setup zugeschnitten. Wie du SpectraSync für **deinen eigenen PC oder Freunde** anpasst, steht im nächsten Abschnitt.)*

---

## Anleitung: Eigene Version für deinen PC (oder Freunde) erstellen

SpectraSync ist bewusst als **Baukasten** aufgebaut, damit du oder eine KI (z. B. GitHub Copilot CLI) die Software schnell auf beliebige Hardware zuschneiden können.

### Voraussetzungen zum Selbst-Bauen

**Windows:**
- [Rustup](https://rustup.rs/) (`stable-x86_64-pc-windows-msvc`)
- Visual Studio Build Tools (Desktopentwicklung mit C++)
- Python 3 mit `hidapi` (nur für das Hardware-Scan- und Icon-Skript):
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
*(Für USB-HID ohne `sudo` unter Linux ggf. eine passende `udev`-Regel für deine Hersteller-VIDs anlegen.)*

---

### Schritt 1: Hardware auf dem Ziel-PC scannen (Read-Only)

Klone das Repository und starte den Hardware-Scanner (schreibt nichts auf die Hardware):

```powershell
git clone https://github.com/napium/SpectraSync.git
cd SpectraSync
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
   - **RAM-Slots anpassen:** In `ram.rs` `ADDRESSES` auf die bestückten DIMM-Adressen kürzen/erweitern (mit `smbus_scan.py` als Admin ermittelbar).
   - **Neue Hersteller einbinden:** Neues Modul nach dem Vorbild von `board.rs` (Feature-Reports) oder `nodecore.rs` (Output-Reports) erstellen, das `Device`-Trait implementieren und in `rgb-core\src\lib.rs` (`open_devices`) registrieren.
2. **2D-Gehäuse-Karten anordnen (`rust\rgb-tauri\src\engine.rs` & `ui\app.js`):**
   - In `KNOWN_SPECS` und `local_layout()` die Karten (`id`, `hw_id`, `led_offset`, `default_leds`, `default_pos`) passend zum Gehäuse definieren. Ein physischer Controller (z. B. Node CORE) kann über `led_offset` in mehrere Karten (Front, Oben, Hinten) aufgeteilt werden.
   - In `ui\app.js` unter `getBoxSize(dev)` die Pixelgröße der Karten anpassen.
3. **Optional: Eigenes Branding & Icon:**
   - App-Name in `rust\rgb-tauri\Cargo.toml` (`[[bin]] name`), `tauri.conf.json`, `src\main.rs` und `ui\index.html` ändern.
   - Neues Multi-Size-Icon generieren: `python scripts\make_icons.py` (oder eigene `icon.ico` / `icon.png` in `rust\rgb-tauri\icons\` ablegen).

---

### Schritt 3: Release bauen & starten

**Standalone-Binary (schnell):**
```powershell
cd rust
cargo build --release -p rgb-tauri
```
Die fertige Datei liegt unter `rust\target\release\SpectraSync.exe` (unter Linux: `rust/target/release/SpectraSync`).

**Vollständiges Paket mit Tauri CLI (NSIS-Installer unter Windows / `.AppImage` unter Linux):**
```powershell
cargo install tauri-cli --version "^2"
cd rust\rgb-tauri
cargo tauri build
```

---

## Referenz-Hardware & CLI

| Komponente | Schnittstelle | Rust-Modul | Python-Prototyp |
| :--- | :--- | :--- | :--- |
| Gigabyte B550 Aorus Elite (IT5702) | USB-HID | `board.rs` | `gigabyte_b550.py` |
| Corsair Lighting Node CORE | USB-HID | `nodecore.rs` | `corsair_node_core.py` |
| Corsair H150i RGB PRO XT (AIO) | USB-HID | `h150i.rs` | `corsair_h150i.py` |
| Corsair Vengeance RGB Pro (RAM) | SMBus (PawnIO) | `ram.rs` | `corsair_vengeance.py` |
| Gigabyte RX 7800 XT (RGB Fusion 2) | GPU-I2C (ADL) | `gpu.rs` | `gigabyte_gpu.py` |
| Sony DualSense (USB-Hotplug) | USB-HID | `dualsense.rs` | `dualsense.py` |

Zusätzlich steht die CLI (`rust\target\release\rgb.exe`) bereit:
```powershell
rgb.exe devices
rgb.exe set --color 00E5FF --only fans --hold 10
rgb.exe effect rainbow --speed 0.3 --brightness 200
rgb.exe off
```

Weitere Details zu Protokollen und Architektur: [PROJECT.md](PROJECT.md) · KI-Vorlage: [TEMPLATE_GUIDE.md](TEMPLATE_GUIDE.md).
