# Lumen – KI-Template für maßgeschneiderte PC-Builds

Dieses Dokument ist eine direkte Handlungsanweisung für eine KI (z. B. Copilot CLI), um auf Basis dieser Codebasis für einen neuen Windows-PC eine maßgeschneiderte, leichte RGB-Steuerung (ohne Hersteller-Bloatware) zu erstellen.

---

## Schritt 1: Hardware automatisch ermitteln (Read-Only)

Führe auf dem Ziel-PC zuerst das Discovery-Skript aus (Admin-Terminal empfohlen):

```powershell
python scripts\discover_hardware.py
```

*(Falls noch kein Python-`hid` vorhanden ist: `pip install hidapi`, oder die Ausgabe mit `--json` parsen.)*

Das Skript liefert:
1. **Mainboard** (`Win32_BaseBoard`) – bestimmt den Mainboard-RGB-Controller.
2. **GPU** (`Win32_VideoController` -> `VEN_xxxx&DEV_xxxx&SUBSYS_xxxxxxxx`) – nötig für GPU-I2C.
3. **RAM-Module** (`Win32_PhysicalMemory` + PawnIO-Status) – Modell/Anzahl der Riegel.
4. **USB-HID-Geräte** bekannter RGB-Hersteller (`VID:PID`, `interface`, `usage_page`, `usage`).
5. **Konkurrierende Dienste** (z. B. iCUE, Armoury Crate, RGB Fusion, L-Connect), die vor Tests gestoppt werden sollten.

Falls RAM via SMBus gesteuert werden soll und PawnIO fehlt:
- `winget install namazso.PawnIO` (oder ohne RAM fortfahren).
- Hinweis AMD vs. Intel: `pawnio\SmbusPIIX4.bin` gilt für AMD AM4/AM5 (FCH PIIX4). Bei Intel-Boards das passende PawnIO-SMBus-Modul (`SmbusI801.bin` aus der PawnIO-Modulsammlung) nutzen.

Klärung mit dem Nutzer (1 kurze Rückfrage):
- Wie viele LEDs haben die angeschlossenen Lüfter/Strips pro Kanal? (z. B. Corsair SP Pro = 8, HD = 12, LL = 16, QL = 34; Standard-ARGB = nach Modell).
- Wie sind die Komponenten im Gehäuse räumlich angeordnet (Front, Oben, Unten, Hinten, Mainboard, AIO, RAM, GPU, Peripherie)?

---

## Schritt 2: Treiber in `rust\rgb-core\src\` anpassen oder ergänzen

Jedes Gerät implementiert das Trait `Device` aus `rust\rgb-core\src\lib.rs`:

```rust
pub trait Device: Send {
    fn name(&self) -> &'static str;        // Eindeutige Hardware-ID, z. B. "fans", "gpu"
    fn rate(&self) -> f32;                 // Ziel-FPS (HID 20-30 Hz, Board 8 Hz, GPU I2C 4 Hz)
    fn led_count(&self) -> usize;          // Gesamtzahl steuerbarer LEDs dieses Controllers
    fn led_positions(&self) -> Vec<(f32, f32)>; // Fallback-Koordinaten (x: 0..1, y: 0..1)
    fn show_colors(&mut self, colors: &[Rgb]) -> Result<()>; // Hauptpfad für Lumen
    fn show(&mut self, fx: Fx, t: f32) -> Result<()>;        // CLI-Pfad
    fn close(&mut self) -> Result<()>;     // LEDs beim Beenden ausschalten
}
```

### Bestehende Module wiederverwenden / anpassen
- **Corsair Lighting Node CORE (`nodecore.rs`, `1B1C:0C1A`):** `LEDS` auf Gesamt-LED-Zahl anpassen (bis 204 LEDs unterstützt).
- **Corsair H150i / CoolIT (`h150i.rs`, `1B1C:0C22`):** `LEDS` (16 Pumpen-LEDs) und ggf. PID anpassen.
- **Gigabyte Mainboard (`board.rs`, `048D:5702`):** Für viele Gigabyte B550/X570/B650/Z690-Boards direkt kompatibel (Feature-Report `0xCC`).
- **Corsair Vengeance RGB Pro RAM (`ram.rs`):** `ADDRESSES` an bestückte Slots anpassen (z. B. `[0x58, 0x5A]` bei 2 Riegeln statt 4).
- **AMD Gigabyte GPU (`gpu.rs`):** `SUBSYS` auf die mit `discover_hardware.py` gefundene `(VEN, DEV, SUBSYS_LOW, SUBSYS_HIGH)` umstellen! (Achtung: in `PNPDeviceID` steht `SUBSYS_<LOW4><HIGH4>`, z. B. `SUBSYS_24131458` -> `("1002", "747E", "2413", "1458")`).
- **DualSense (`dualsense.rs`, `054C:0CE6`):** Läuft bereits mit automatischem USB-Hotplug.

### Neue Geräte hinzufügen
1. Neues Modul `rust\rgb-core\src\<name>.rs` anlegen (als Vorlage `board.rs` für Feature-Reports oder `nodecore.rs` für Output-Reports nutzen; `OpenRGB`-Protokollreferenzen als Vorlage für bytegenaue Pakete verwenden).
2. Modul in `rust\rgb-core\src\lib.rs` (`pub mod <name>;`) und `open_devices()` registrieren.
3. Vor der UI-Integration immer zuerst mit der CLI einzeln an realer Hardware verifizieren:
   `rgb.exe set --color FF0055 --only <name> --hold 10`

---

## Schritt 3: 2D-Canvas & Gehäuse-Aufteilung (`rust\rgb-tauri\`)

Die Zuordnung zwischen physischen Controllern (`hw_id`) und verschiebbaren 2D-Karten (`id`) ist **deklarativ über `hardware.json`** konfigurierbar (Export in der App über *Einstellungen → hardware.json exportieren*):

1. **`hardware.json`** (bzw. Fallback `default_card_specs()` in `rust\rgb-tauri\src\state.rs`):
   - `id`: eindeutiger Karten-Key (z. B. `"fans_front"`, `"aio"`, `"gpu"`).
   - `hw_id`: muss mit `Device::name()` übereinstimmen. Mehrere Karten dürfen auf dieselbe `hw_id` zeigen (z. B. 1× Node CORE aufgeteilt in Front/Oben/Hinten über `led_offset` und `default_leds`).
   - `default_pos`: Standard-Position `[x, y]` (`0..1`) im 2D-Canvas passend zum Gehäuse des Freundes.
   - `canvas_span`: räumliche Ausdehnung `[w, h]` (`0..1`) für Effekte.
2. **`rust\rgb-tauri\src\engine.rs`**:
   - **`local_layout(id, count)`**: Bestimmt die relative LED-Geometrie (`0..1`) innerhalb der Karte (Ringe, Balken, Strip, Einzel-Node).
   - **Hotplug-Geräte** (z. B. DualSense / VialRGB): Werden automatisch überwacht und verbinden sich beim Einstecken live.
3. **`rust\rgb-tauri\ui\app.js`**:
   - **`getBoxSize(dev)`**: Pixelgröße `[Breite, Höhe]` der jeweiligen Karte im Canvas festlegen.
   - **`EFFECTS`**: Bei Bedarf neue Effekte aus `rgb-core\src\effects.rs` eintragen.

---

## Schritt 4: Branding, Icon & Build

1. **Name & Metadata anpassen** (optional eigener Name für den Freund):
   - `rust\rgb-tauri\Cargo.toml` -> `[[bin]] name = "<AppName>"`
   - `rust\rgb-tauri\tauri.conf.json` -> `"productName"`, `"identifier"`, `windows[0].title`
   - `rust\rgb-tauri\src\main.rs` -> Tray-Tooltip
   - `rust\rgb-tauri\ui\index.html` -> `<title>` und `.brand-title`
2. **Icon neu generieren** (oder eigene PNG/ICO unter `rust\rgb-tauri\icons\` ablegen):
   ```powershell
   python scripts\make_icons.py
   ```
   (erzeugt `.ico`, `.png`, `.icns` und `ui\logo.png`; Python-Prototypen liegen in `legacy-python\`, die Rust-Workspace `rust\` ist die Basis.)
3. **Standard-Profile anpassen:** `rust\rgb-tauri\src\state.rs` (`ProfileStore::default()`).
4. **Release bauen:**
   ```powershell
   cd rust
   cargo build --release -p rgb-tauri
   ```
   Ergebnis ist eine einzige eigenständige `.exe` unter `rust\target\release\<AppName>.exe`.
5. **Autostart einrichten (Admin nötig, falls RAM/PawnIO genutzt wird):**
   - Die App mit dem NSIS-Installer (`cargo tauri build`) nach `C:\Program Files` installieren und den Autostart in den Einstellungen einschalten.
   - Keine Aufgabe mit höchsten Rechten für eine `.exe` in einem beschreibbaren Ordner (Projektordner, Downloads, AppData) anlegen: Jedes Programm könnte die Datei austauschen und so Adminrechte erlangen.
