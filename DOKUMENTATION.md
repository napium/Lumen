# Lumen – Benutzerhandbuch & Konfigurations-Dokumentation

Diese Dokumentation beschreibt alle Funktionen und Einstellungsmöglichkeiten von **Lumen** (`Lumen.exe`) – von Effekten, Hardware-Erkennung und Lüfterkurven bis hin zu **Smart Home (Home Assistant, Yeelight, WLED, Nanoleaf)**, **Automatisierungsregeln**, **HTTP-API** und **Plugins**.

---

## Inhaltsverzeichnis

1. [Oberfläche & Grundbedienung](#1-oberfläche--grundbedienung)
2. [Effekte, Ebenen (Compositor) & Farbkalibrierung](#2-effekte-ebenen-compositor--farbkalibrierung)
3. [Hardware-Erkennung, Gerätetest & Offline-Beleuchtung](#3-hardware-erkennung-gerätetest--offline-beleuchtung)
4. [Allgemeine Einstellungen & Module](#4-allgemeine-einstellungen--module)
5. [H150i Cooling & Lüfterkurven](#5-h150i-cooling--lüfterkurven)
6. [Smart Home & Raumlicht (Ausführliche Anleitung)](#6-smart-home--raumlicht-ausführliche-anleitung)
   - [6.1 Home Assistant (REST API)](#61-home-assistant-rest-api)
   - [6.2 Yeelight direkt im LAN (TCP)](#62-yeelight-direkt-im-lan-tcp)
   - [6.3 WLED über DDP (UDP Echtzeit)](#63-wled-über-ddp-udp-echtzeit)
   - [6.4 Nanoleaf Direktsteuerung (ohne Home Assistant)](#64-nanoleaf-direktsteuerung-ohne-home-assistant)
   - [6.5 Erweiterte Positionierung (`sample_pos` & `led_count`)](#65-erweiterte-positionierung-sample_pos--led_count)
7. [Automatisierung, Schutz & Lokale HTTP-API](#7-automatisierung-schutz--lokale-http-api)
8. [OpenRGB Bridge, Plugins (WASM / HID-JSON) & Custom-Build-Generator](#8-openrgb-bridge-plugins-wasm--hid-json--custom-build-generator)
9. [Konfigurationsdateien, Logs & Fehlerbehebung](#9-konfigurationsdateien-logs--fehlerbehebung)

---

## 1. Oberfläche & Grundbedienung

Lumen ist in drei Bereiche plus Kopf- und Fußzeile aufgebaut:

![Gesamtansicht: Geräteliste links, 2D-Canvas in der Mitte, Inspector rechts](screenshots/01-screenshot-main.png)

- **Kopfzeile (Topbar):**
  - **Profil-Auswahl & „Speichern als…“:** Schneller Wechsel zwischen gespeicherten Profilen (z. B. *Standard*, *Gaming*, *Arbeit / Warmweiß*, *Stealth / Aus*). Jedes Profil merkt sich, welche Geräte aktiv sind und wie die 2D-Ansicht angeordnet ist (inklusive Gehäuse, Monitor, Smart-Home-, Nanoleaf- und OpenRGB-Geräten).
  - **Profil-Menü (`•••`):** *Als Standardprofil festlegen* (dieses Profil wird bei jedem Programmstart geladen und in der Auswahl mit ★ markiert; ohne Standardprofil startet Lumen mit dem zuletzt aktiven), *Duplizieren*, *Umbenennen*, *JSON exportieren* (Text zum Kopieren/Teilen), *JSON importieren* und *Profil löschen*.
  - **Rückgängig / Wiederholen (`↩` / `↪`):** Alternativ über `Strg+Z` und `Strg+Y`.
  - **Zahnrad-Symbol (`⚙`):** Öffnet das Einstellungs-Fenster (Allgemein, Module, Automatisierung, Cooling, Smart Home, Nanoleaf, Plugins & Build-Generator). Dort lässt sich auch die Sprache (DE/EN) umschalten und nach Updates suchen (siehe [Automatische Updates](#automatische-updates)).
- **Linke Sidebar (Hardware & Zonen):**
  - **Global / Offline:** Wechselt im rechten Inspector zwischen den globalen Live-Einstellungen und der *Offline-Beleuchtung* (ohne laufende App).
  - **Zonen / Gruppen (`+ Gruppe`):** Beliebige Gruppen anlegen, umbenennen (`✎`) oder löschen (`✕`). Pro Gruppe lässt sich der **Audio-Visualizer ausklammern**.
  - **Geräte (`↻ Erkennen`):** Zeigt Status-Punkt (online/getrennt), aktiven An/Aus-Schalter, Helligkeitsregler und Zuweisung (*Global*, *Gruppe* oder *Eigener Effekt*; ein eigener Effekt lässt sich wieder entfernen). Mit `Shift`/`Strg` werden mehrere Geräte markiert und per Drag & Drop gemeinsam in eine Gruppe verschoben – das gilt auch für Smart-Home- und Nanoleaf-Geräte.
  - **Szenen:** 1-Klick-Szenen-Galerie für schnelle Looks.
- **Mitte (2D-Live-Canvas):**
  - **Verschieben:** Karten per Drag & Drop wie im eigenen PC-Gehäuse anordnen. Effekte (Wellen, Regenbogen, Audio, Ambilight) richten sich direkt nach diesen Positionen. Das PC-Gehäuse (Seitenansicht) verhält sich wie der Monitor: Es lässt sich frei verschieben und in Breite und Höhe ändern, die Geräte darin behalten ihre Größe. **Verankerung:** Jede Karte ist an einen Bereich gebunden (PC-Gehäuse, Monitor oder Raum) und wandert mit, wenn dieser Bereich verschoben oder skaliert wird. Beim Loslassen dockt eine Karte automatisch an den Bereich unter ihrem Mittelpunkt an (beim Ziehen leuchtet der Zielbereich auf, ein Hinweis „Dockt an: …“ erscheint). Manuell lässt sich der Anker per Rechtsklick → „Verankern an“ setzen, auch für mehrere markierte Karten. Smart-Home-Lampen (Home Assistant, Yeelight, WLED, Nanoleaf) verhalten sich genauso: Per Ziehen dockt die Lampe an, per Rechtsklick oder im Inspector („Verankert an“) lässt sich der Anker festlegen. Eine am Monitor verankerte Lampe samplet beim Ambilight automatisch die Bildschirmregion, über der sie liegt, und folgt dem Monitor. Bereits vorhandene Lampen bleiben zunächst am Raum verankert (unverändertes Verhalten).
  - **Raum:** Sobald Smart-Home-Lampen, Nanoleaf, Peripherie (Tastatur, Maus, Controller) oder ein Monitor vorhanden sind, erscheint um das Gehäuse ein Raum mit Platz für diese Geräte.
  - **Monitor-Zone (Screen-Sync):** Über den Monitor-Schalter erscheint ein verschieb- und skalierbarer Bildschirm mit Live-Vorschau. Beim Effekt *Screen-Sync (Ambilight)* färbt sich jede LED und Lampe nach dem Bildschirmbereich, der ihrer Position im Canvas entspricht – platziere Leuchten also dort, wo sie real zum Monitor stehen.
  - **Mehrfachauswahl & Kontextmenü:** Auswahlrechteck für mehrere Geräte, Rechtsklick öffnet ein Kontextmenü.
  - **LEDs auswählen:** Klick auf eine LED oder Ziehen eines Auswahlrechtecks (mit `Shift` oder `Strg` additiv; `Strg+A` wählt alle LEDs des aktiven Geräts, `Entf` setzt Einzelfarben zurück).
  - **Werkzeuge:** *Gehäuse* (PC-Kontur), *Snap* (Ausrichtung an anderen Karten), *Hover-Test* (lässt jede berührte LED kurz weiß aufblitzen, ideal zum Zuordnen unbekannter Strips/Header), *Zoom* (Mausrad, Mittelklick zum Verschieben, Button `100%` zum Zurücksetzen).
- **Fußzeile (Statusbar):**
  - Zeigt verbundene Controller (Klick öffnet **Hardware-Diagnose & Protokoll** inkl. Schreib-Latenzen und `Lumen.log`), aktiven Status (Regel / Audio / Stealth), Mini-Equalizer sowie Live-Sensoren (CPU, GPU, RAM, Wassertemperatur).
- **System-Tray:**
  - Schließen (`✕`) minimiert Lumen in den Tray (Fenstergröße & Position werden gemerkt).
  - Rechtsklick auf das Tray-Icon bietet *Öffnen*, *Auto-Audio* (Checkmark), *Alle LEDs aus (Stealth)*, Profil-Schnellwechsel und *Beenden*.

  Beispiel mit Raum, Gruppen (*Gehäuse*, *Monitor*) und Monitor-Zone für Screen-Sync:

  ![Raum mit PC-Gehäuse, Gruppen und Monitor-Zone für Screen-Sync](screenshots/05-screenshot-ambilight.png)

---

## 2. Effekte, Ebenen (Compositor) & Farbkalibrierung

### Prioritäts-Reihenfolge (Vererbung)
Jede LED ermittelt ihren Zustand in dieser Reihenfolge (höchste Priorität zuerst):
1. **System-Stealth / Schutz** (Windows-Sperre, Monitor-Standby, Temperaturwarnung, Benachrichtigungs-Puls)
2. **Auto-Audio** (sofern im Profil aktiv und der konfigurierte Player Ton ausgibt)
3. **Einzel-LED-Override** (per Klick/Rechteck gesetzte statische LED-Farbe)
  4. **Geräte-Override** (*Eigener Geräte-Effekt* im Geräte-Inspector)
5. **Gruppen-Effekt** (wenn das Gerät einer Zone/Gruppe zugeordnet ist)
6. **Globaler Profil-Effekt**

  Beispiel für einen Geräte-Override: *Tetris (RAM)* nur auf den RAM-Riegeln, inklusive Farbkalibrierung im Geräte-Inspector:

  ![Geräte-Inspector mit Override, Farbkalibrierung und Effekt-Auswahl](screenshots/04-screenshot-tetris-ram.png)
### Verfügbare Effekte
| Effekt | Beschreibung |
| :--- | :--- |
| **System** | Board/AIO = CPU-Last, GPU = GPU-Last, RAM = RAM-Pegel, Lüfter = Wassertemperatur (`28–45 °C`). |
| **Statisch / Atmen / Komet** | Einfarbig, sanft pulsierend oder wandernder Lichtpunkt mit frei wählbarer Farbe. |
| **Verlauf (Multi-Stop)** | Laufende Farbwelle mit **2 bis 6** frei konfigurierbaren Farb-Stopps (`+ Stopp`). |
| **Regenbogen / Feuer / Aurora** | Klassische Vollfarb-, Flammen- und Nordlicht-Animationen. |
| **Tetris (RAM / Lüfter)** | Eigenständige Tetris-KI-Bots auf den 4 RAM-Riegeln (`4×10`) oder den 3 Frontlüftern (`3×9`). |
| **Screen-Sync (Ambilight)** | Spiegelt die Bildschirmfarben räumlich auf alle Komponenten (Windows: DXGI, macOS: ScreenCaptureKit mit Berechtigung *Bildschirmaufnahme*). |
| **Eingabe-Puls (`reactive`)** | Lässt die Beleuchtung bei Tastatur- und Maus-Eingaben aufleuchten. |
| **CPU / GPU / RAM / Wassertemp** | Einzelne Telemetrie-Effekte (RAM zeigt Balken von unten nach oben). |
| **Audio Welle / Bass / VU** | Reagiert auf die System-Audioausgabe (16-Band-FFT): unter Windows per WASAPI-Loopback, unter macOS per ScreenCaptureKit. |
| **Aus** | Schaltet das Gerät bzw. Profil dunkel. |

Für jeden Effekt lassen sich **Geschwindigkeit**, **Richtung** (*Links → Rechts*, *Rechts → Links*, *Vertikal*), **Helligkeit** sowie bis zu 8 gemerkte **Farb-Swatches** (`+ Merken`) einstellen.

### Overlay-Ebene (Compositor)
Im Inspector (Global, Gruppe oder Geräte-Override) lässt sich unter **Overlay-Ebene (Compositor)** ein zweiter Effekt über den Basis-Effekt legen (z. B. weißer *Komet* über ruhigem *Verlauf*):
- **Additiv (Leuchten):** Addiert das Overlay-Licht auf den Untergrund.
- **Alpha-Überblendung / Normal:** Mischt anteilig je nach *Overlay-Deckkraft*.
- **Maskieren:** Nutzt das Overlay als Helligkeitsmaske.

### Farbkalibrierung pro Gerät
Wenn Weiß auf einem Gerät leicht bläulich oder grünlich wirkt, findest du im **Geräte-Inspector** unter **Farbkalibrierung**:
- **Gamma (`0.50 – 2.60`, Standard `1.00`):** Korrigiert Helligkeitsverlauf und Sättigung (Doppelklick auf Slider setzt zurück).
- **Weißabgleich (R / G / B):** Reduziert einzelne Farbkanäle (`80–255`), um Farbstiche exakt anzugleichen.

---

## 3. Hardware-Erkennung, Gerätetest & Offline-Beleuchtung

### Hardware erkennen & testen (`↻ Erkennen`)
Über **Geräte → ↻ Erkennen** (oder im Einstellungs-Menü) öffnet sich das Fenster **Hardware-Erkennung & Test**:
1. **Automatischer Scan:** Prüft USB-HID, SMBus (`0x58–0x5F` für RAM) und AMD ADL GPU-I2C (`0x62`).
2. **Unterstützte Controller:** Zeigt Produktname, Protokoll, Bus-Adresse und LED-Anzahl. Neu angeschlossene unterstützte Geräte werden **sofort aktiviert** (ohne App-Neustart).
3. **Testen (RGBW):** Lässt ein Gerät (oder alle gleichzeitig) nacheinander **Rot → Grün → Blau → Weiß** aufleuchten und verifiziert den Hardware-Schreibzugriff. Unter *Allgemein* lässt sich **Neue Hardware automatisch testen** ein-/ausschalten.
4. **Lüfter-LEDs (Node CORE / PRO):** Über das Dropdown direkt beim Lüfter-Controller wählst du das passende Preset (`24` ML Pro, `48` SP Pro, `72` HD, `96` LL, `204` QL).
5. **Weitere USB-RGB-Geräte ohne Treiber:** Listet alle übrigen angeschlossenen RGB-HID-Geräte bekannter Hersteller (`VID:PID`, Interface) zur Übersicht auf.
6. **Pro Maschine nur eigene Hardware:** In der Geräteliste erscheint nur, was auf diesem Rechner schon einmal verbunden war. *Gerät entfernen* (Rechtsklick) löscht ein Gerät endgültig aus der Liste; ist es angeschlossen, taucht es nach **↻ Erkennen** wieder auf. Auch das Fenster *Hardware-Erkennung & Test* zeigt nur bereits verbundene Controller; **Erneut scannen** entfernt nicht verbundene Geräte.

### Offline-Beleuchtung (ohne laufendes Programm)
Klicke links oben auf **Offline**, um festzulegen, was beim Booten oder nach dem Beenden von Lumen angezeigt wird:
- **Modi:** *Statisch*, *Pulsieren (Atmen)*, *Farbzyklus / Regenbogen* oder *Aus* (für AIO/DualSense nur *Statisch* / *Aus*).
- **Geräte-Ausnahmen:** Optional pro physischem Controller (`board`, `gpu`, `fans`, `ram`, `aio`, `pad`, `macropad`) aktivierbar.
- **Jetzt auf Hardware speichern:** Schreibt die Einstellungen sofort in die Hardware (Mainboard & GPU in den Flash-Speicher, Node CORE, RAM & VialRGB-EEPROM in den Controller).
- **Beim Beenden aktivieren:** Ist diese Option aktiv, schaltet Lumen beim *Beenden* über den Tray in diesen Offline-Modus statt alle LEDs hart auszuschalten.

---

## 4. Allgemeine Einstellungen & Module

Im Einstellungs-Fenster (`⚙` oben rechts) stehen je nach aktivierten Modulen verschiedene Tabs bereit:

### Tab „Allgemein“
![Einstellungen: Tab Allgemein](screenshots/02-screenshot-options-1.png)

- **Autostart:** Richtet unter Windows eine Aufgabenplanungs-Aufgabe (`RGB Daemon`) mit `--minimized` und höchsten Rechten ein (Adminrechte erforderlich; unter Linux eine `.desktop`-Datei unter `~/.config/autostart/`, unter macOS ein LaunchAgent).
- **Hardware-Beleuchtung beim Beenden:** Steuert das Exit-Verhalten (Offline-Beleuchtung vs. alles aus).
- **Neue Hardware automatisch testen:** Führt beim Scan für neu erkannte Geräte automatisch den RGBW-Test aus.
- **Auto-Audio (pro Profil):**
  - *Auto-Audio aktivieren:* Wechselt automatisch auf den Audio-Visualizer, sobald Ton erkannt wird. Der Audio-Pegel wird per Loopback-Capture ermittelt (Windows) bzw. per ScreenCaptureKit (macOS, benötigt die Berechtigung *Bildschirmaufnahme*) bzw. über die Monitor-Quelle des Standard-Ausgabegeräts (Linux, PulseAudio/PipeWire; benötigt `pactl` und `parec`). Wo keine Erfassung läuft (z. B. fehlende Berechtigung oder fehlende Tools), bleibt Auto-Audio wirkungslos und dein gewählter Effekt läuft weiter.
  - *Audio-Erkennung (Prozesse):* Einzelner Prozess (`Spotify.exe`), mehrere kommagetrennt (`Spotify.exe, vlc.exe, firefox.exe`) oder `*` für **alle** laufenden Audio-Sessions.
  - *Audio-Nachlauf (1–30 s):* Wartezeit bei Stille, bevor zum Ruhe-Effekt zurückgekehrt wird.
  - *Audio-Visualizer Modus:* `Spektrum-Welle`, `Bass-Pulse` oder `VU-Pegel`.
  - *Audio-Empfindlichkeit (`0.30× – 2.50×`):* Verstärkung für leise/laute Musik.
- **Werkzeuge:** *Canvas-Layout zurücksetzen*, *Alle Einzel-LEDs löschen*, *Benachrichtigungs-Puls testen*, *Hardware erkennen & testen* und *`hardware.json` exportieren* (erzeugt eine bearbeitbare Layout-Datei für eigene Karten/Offsets).

### Tab „Module“
![Einstellungen: Tab Module](screenshots/03-screenshot-options-2.png)

Hier lassen sich optionale Subsysteme komplett abschalten (deaktivierte Module starten keine Threads und blenden ihre Tabs aus):
- *Smart Home & Raumlicht*
- *H150i Cooling & Lüfterkurven*
- *Nanoleaf Direktsteuerung*
- *OpenRGB SDK Bridge*
- *Razer-Chroma-Emulator (REST-API, Port 54235, nicht das SDK; Standard: aus)*
- *SteelSeries-GameSense-Emulator (Port 51248, Standard: aus)*
- *CS2 Game State Integration (Port 27184, Standard: aus)*
- *WASM & HID-JSON Plugins*
- *Custom-Build-Generator*
- *Smartphone-Companion (Port 27183, siehe Abschnitt 7)*
- *Lokale HTTP-API (Port 27182)*

---

## 5. H150i Cooling & Lüfterkurven

*(Sichtbar im Lüfter-Fenster (Icon links neben dem Zahnrad), wenn das Modul **H150i Cooling & Lüfterkurven** aktiv ist; erfordert eine verbundene CoolIT/Platinum-AIO wie die Corsair H150i RGB PRO XT.)*

- **Live-Telemetrie:** Zeigt aktuelle Wassertemperatur (`°C`), Pumpendrehzahl (`RPM`) und die 3 Lüfterkanäle (`RPM`).
- **Pumpenmodus:** `Leise`, `Ausbalanciert` oder `Extrem`.
- **Radiator-Lüfter 1–3:** Pro Kanal wählbar zwischen:
  - **Temperatur-Kurve:** 7 Stützpunkte mit `[Temperatur °C, Leistung %]` (bezogen auf die Kühlmitteltemperatur).
  - **Feste Drehzahl (%):** Konstante PWM-Auslastung (`0–100 %`).
- **Auf H150i anwenden:** Sendet die eingestellte Kurve und Pumpenstufe an den AIO-Controller.
- **Beim Start automatisch anwenden:** Wendet die Cooling-Konfiguration beim Start von Lumen automatisch an.

---

## 6. Smart Home & Raumlicht (Ausführliche Anleitung)

*(Tab **Smart Home** bzw. **Nanoleaf** – synchronisiert Raumbeleuchtung live mit dem aktiven globalen Effekt bzw. Auto-Audio und berücksichtigt dabei auch Stealth-Sperren.)*

Die vier unterstützten Wege unterscheiden sich stark bei **Latenz / Framerate** und **Einrichtung**:

| System | Protokoll / Port | Geschwindigkeit | Ideal für |
| :--- | :--- | :--- | :--- |
| **WLED** | DDP (UDP `4048`) | ~25 FPS, pro LED | Schnelle Wellen, Audio-Visualizer, Ambilight |
| **Nanoleaf** | HTTP `16021` + UDP `60222` | ~22 FPS, pro Panel | Schnelle Animationen auf Wand-Panels ohne Hub |
| **Yeelight (LAN)** | TCP (`55443`) | ~1 Update/s | Direkte Steuerung ohne Home Assistant, weiche Farbwechsel |
| **Home Assistant** | HTTP REST (`8123`) | ~1–3 Updates/s (gedrosselt) | Alles, was bereits in HA hängt (Zigbee, Hue, Tuya, Yeelight usw.) |

---

### 6.1 Home Assistant (REST API)

**Voraussetzung in Home Assistant:**
1. Öffne Home Assistant im Browser → klicke unten links auf dein **Benutzerprofil** → Tab **Sicherheit** → ganz unten **Langlebige Zugriffstoken (Long-Lived Access Tokens)** → **Token erstellen**.
2. Kopiere den angezeigten Token sofort (er wird nur einmal angezeigt).
3. Stelle sicher, dass deine RGB-Lampen/Strips in Home Assistant als `light.*`-Entität vorhanden sind und `rgb_color` unterstützen.

**Einrichtung in Lumen (`⚙ → Smart Home`):**
1. **URL eintragen:** z. B. `http://homeassistant.local:8123` oder direkt per IP `http://192.168.178.10:8123` (zuverlässiger, falls mDNS im LAN zickt).
2. **Token einfügen:** Den kopierten Long-Lived Access Token in das Passwortfeld einfügen.
3. Klicke auf **Lichter aus HA laden**. Lumen fragt `/api/states` ab und listet alle `light.*`-Entitäten mit aktuellem Status auf.
4. Klicke bei den gewünschten Lampen auf **`+ Einbinden`** (über die Checkbox lassen sie sich später jederzeit pausieren, über `✕` entfernen).
5. **Sync-Intervall (`150 – 2000 ms`, Standard `300 ms`):**
   - Home Assistant arbeitet über HTTP REST. Zu kleine Intervalle überlasten Zigbee-Bridges oder WLAN-Lampen.
   - **Tipp:** Für ruhige Farben, `System` oder `Atmen` sind `300–600 ms` ideal. Lumen sendet ohnehin nur dann einen HTTP-Request, wenn sich die Zielfarbe merklich ändert (Differenzschwelle ≥ 12) oder ein Ein/Aus-Wechsel stattfindet.
   - Bei Farbe `(0,0,0)` (z. B. Profil *Stealth / Aus* oder Windows-Sperre) sendet Lumen automatisch `light/turn_off`.

**Bonus: PC-RGB aus Home Assistant heraus steuern (Rückrichtung):**
Falls die **Lokale HTTP-API** (`Port 27182`) aktiv ist, kann ein REST-Command in HA (`configuration.yaml`) z. B. beim „Kinoabend“-Skript das Profil auf deinem PC umschalten (siehe Abschnitt 7).

---

### 6.2 Yeelight direkt im LAN (TCP)

Yeelight-Strips und -Lampen lassen sich **ohne Umweg über Home Assistant** direkt über das lokale Netzwerk steuern – schneller und ohne Token.

**Voraussetzung (wichtig!):**
1. Öffne die **Yeelight-App** (oder Mi Home) auf dem Smartphone.
2. Wähle die gewünschte Lampe / den Lightstrip → Einstellungen → aktiviere **LAN-Steuerung** (*LAN Control*). Ohne diesen Schalter blockiert die Lampe Port `55443`!
3. Vergib im Router am besten eine feste IP für die Lampe (z. B. `192.168.178.50`).

**Einrichtung in Lumen (`⚙ → Smart Home`):**
1. Klicke im Bereich **Direkt im LAN** auf **`+ Yeelight IP`**.
2. Gib die IP-Adresse ein (Standardport ist `55443`; bei Bedarf `IP:Port` angeben).
3. Lumen hält eine direkte TCP-Verbindung offen und sendet je Farbänderung einen Befehl (`set_scene` mit weichem Übergang über 500 ms), je Lampe höchstens etwa einmal pro Sekunde.
   - **Hinweis:** Yeelight-Lampen nehmen nur rund 60 Befehle pro Minute an. Schnelle Effekte folgen deshalb in Stufen.

---

### 6.3 WLED über DDP (UDP Echtzeit)

**WLED** (ESP8266/ESP32-LED-Strips) ist die beste Option für echte Echtzeit-Raumeffekte (Wellen, Audio-Visualizer, Ambilight), da Lumen jedes einzelne Pixel per **DDP (Distributed Display Protocol)** über **UDP Port `4048`** mit ca. **25 FPS** streamt.

**Voraussetzung auf dem WLED-Controller:**
1. WLED im Browser öffnen → **Config → Sync Interfaces**:
   - Stelle sicher, dass **UDP / DDP** nicht deaktiviert ist (Standard: Port `4048` aktiv).
   - Empfehlung in WLED unter **LED Preferences**: *Automatic brightness limiter* passend zum Netzteil einstellen.
2. Falls die Windows-Firewall fragt, ausgehenden/eingehenden UDP-Verkehr für `Lumen.exe` im privaten Netzwerk zulassen.

**Einrichtung in Lumen (`⚙ → Smart Home`):**
1. Klicke im Bereich **Direkt im LAN** auf **`+ WLED (DDP)`**.
2. Gib IP-Adresse oder Hostname ein (z. B. `192.168.178.60` oder `wled-desk.local`; Standard-UDP-Port `4048`, optional `host:port`).
3. Standardmäßig werden **60 LEDs** angesteuert. Falls dein Strip mehr oder weniger LEDs hat (bis `300` unterstützt), kannst du `led_count` in `rgb_profiles.json` anpassen (siehe Abschnitt 6.5).

---

### 6.4 Nanoleaf Direktsteuerung (ohne Home Assistant)

Nanoleaf Shapes, Lines, Canvas oder Light Panels werden direkt über das WLAN gekoppelt und mit **UDP External Control v2** (Port `60222`) panelgenau angesteuert (~22 FPS).

**Schritt-für-Schritt-Kopplung (`⚙ → Nanoleaf`):**
1. Ermittle die IP-Adresse des Nanoleaf-Controllers im Router (z. B. `192.168.178.42`).
2. Halte am physischen Nanoleaf-Controller den **Power-Button 5–7 Sekunden gedrückt**, bis die Status-LEDs zu blinken/laufen beginnen (dadurch öffnet Nanoleaf das Pairing-Fenster für ~30 Sekunden).
3. Gib in Lumen die IP-Adresse ein und klicke innerhalb dieser 30 Sekunden auf **`Koppeln & Layout laden`**.
4. Lumen holt automatisch einen `auth_token` über `POST http://<IP>:16021/api/v1/new`, lädt anschließend die echten `(x, y)`-Koordinaten aller Panels (Steuer-Squares ohne LED werden automatisch herausgefiltert) und speichert alles dauerhaft in `rgb_profiles.json`.
5. Danach lässt sich das Gerät per Checkbox ein-/ausschalten und über den eigenen **Helligkeits-Slider** dimmen.
   - **Hinweis:** Lumen aktiviert und erneuert `extControl v2` automatisch alle 60 Sekunden. Falls die Panels in der Nanoleaf-App manuell umgeschaltet wurden, übernimmt Lumen spätestens nach 60s wieder.

---

### 6.5 Erweiterte Positionierung (`sample_pos` & `led_count`)

Alle Smart-Home-Ziele lesen ihre Farbe aus dem **virtuellen 2D-Raumkoordinatenfeld (`0.0 – 1.0`)**:
- `sample_pos: [x, y]` mit `x = 0.0` (links) bis `1.0` (rechts) und `y = 0.0` (oben) bis `1.0` (unten).
- Wenn du einen WLED-Strip hinter dem Schreibtisch hast (`sample_pos: [0.5, 0.2]`) und eine Yeelight-Lampe links im Raum (`sample_pos: [0.1, 0.5]`), wandert ein *Regenbogen*- oder *Komet*-Effekt räumlich korrekt durch den Raum!
- In `rgb_profiles.json` lassen sich diese Werte direkt unter `"smarthome"` und `"nanoleaf"` feinjustieren (z. B. `led_count` für WLED auf `144` erhöhen oder `sample_pos` pro Lampe anpassen).

---

## 7. Automatisierung, Schutz & Lokale HTTP-API

*(Tab **Automatisierung**)*

### System-Schutzfunktionen
- **Stealth bei Bildschirmsperre / Standby:** Schaltet alle internen Geräte sowie Smart-Home-/Nanoleaf-Lichter sofort dunkel, sobald Windows gesperrt wird (`Win+L`), der Monitor in Standby geht oder der PC in den Energiesparmodus wechselt. Beim Entsperren/Aufwachen werden Hardware-Verbindungen sauber neu initialisiert.
- **Wassertemp-Warnung (`0 – 60 °C`, `0 = Aus`):** Erreicht die AIO-Kühlmitteltemperatur diesen Schwellenwert, überlagern Lüfter und AIO die aktuelle Farbe mit einem pulsierenden roten Warnsignal.

### Spielprofile
Beim Speichern eines Profils (*Speichern unter*) gibt es das Feld **Automatisch starten bei**. Wähle dort das Spiel bzw. den Prozess (z. B. `cs2.exe`; laufende Prozesse werden vorgeschlagen). Sobald das Spiel startet, wechselt Lumen auf dieses Profil, nach dem Beenden kehrt es zum vorher gewählten Profil zurück. Leer lassen = kein Auto-Start.

### Lokale HTTP-API (`127.0.0.1:27182`)
Wenn das Modul **Lokale HTTP-API** und der Schalter **HTTP-API aktiv** eingeschaltet sind, lauscht Lumen auf `http://127.0.0.1:27182` (nur lokal erreichbar; Port über `automation.api_port` in `rgb_profiles.json` änderbar).

| Methode & Pfad | Parameter | Wirkung |
| :--- | :--- | :--- |
| `GET /status` | – | Liefert JSON mit `active_profile`, `fps`, `connected_count`, `audio_active`, `stealth_active`, `temp_warning`, `cpu`, `gpu`, `ram`, `liquid_temp_c`. |
| `POST /profile` | `?name=Gaming` oder JSON `{"name":"Gaming"}` | Wechselt das aktive Profil und speichert die Auswahl. |
| `POST /brightness` | `?value=120` oder JSON `{"value":120}` | Setzt die globale Helligkeit (`0–255`). |
| `POST /notify` | `?color=FF0055&ms=700` oder JSON `{"color":"FF0055"}` | Löst einen weich ausblendenden Benachrichtigungs-Farbpuls auf allen Geräten aus. |
| `POST /off` | – | Schaltet den globalen Effekt auf `off`. |

`/brightness` und `/off` ändern nur die globale Einstellung. Geräte in einer Gruppe oder mit eigenem Effekt behalten ihre eigenen Werte.

Änderungen sind nur per `POST` möglich (`GET` liefert `405`), damit kein Link oder Bild auf einer Webseite etwas umschalten kann. Anfragen von fremden Webseiten oder mit einem anderen `Host` als `127.0.0.1`, `localhost` bzw. `[::1]` werden abgelehnt.

**Beispiele (PowerShell / curl):**
```powershell
curl.exe "http://127.0.0.1:27182/status"
curl.exe -X POST "http://127.0.0.1:27182/profile?name=Gaming"
curl.exe -X POST "http://127.0.0.1:27182/notify?color=00E5FF&ms=800"
curl.exe -X POST "http://127.0.0.1:27182/brightness?value=160"
```
Ideal für **Elgato Stream Deck** (Website-/HTTP-Request-Plugin), Batch-Skripte oder lokale Automatisierungstools.

### Smartphone-Companion (Port `27183`)
Eine Webapp (PWA), die der PC selbst ausliefert und mit der du Lumen vom Smartphone im selben WLAN steuerst.

1. **Aktivieren:** *Einstellungen → Automatisierung → Smartphone-Companion* einschalten (standardmäßig aus).
2. **Koppeln:** **QR-Code anzeigen** und mit der Smartphone-Kamera scannen. Der Code ist 5 Minuten gültig, nur einmal verwendbar und nach 5 Fehlversuchen gesperrt. Optional im Browser **Zum Home-Bildschirm** hinzufügen.
3. **Steuern:** Profil wechseln, Effekt, Farbe, Helligkeit und Geschwindigkeit ändern, Home-Assistant-/Yeelight-/WLED-/Nanoleaf-Geräte ein- und ausschalten sowie CPU, GPU (nur Windows/Linux), RAM und Wassertemperatur ansehen.
4. **Entfernen:** Gekoppelte Geräte erscheinen in derselben Liste und lassen sich mit **Entfernen** sperren.

Sicherheit: Der Server akzeptiert nur Verbindungen aus privaten Netzen (Heimnetz, Link-Local), alle Steuer-Endpunkte erfordern ein Gerätetoken (nur als SHA-256-Hash in `rgb_profiles.json` gespeichert), und die Verbindung läuft unverschlüsselt über http – nutze ihn daher nur in vertrauenswürdigen Netzen. Der Port lässt sich über `remote.port` in `rgb_profiles.json` ändern. Unter Windows kann beim ersten Start eine Firewall-Freigabe nötig sein.

---

## 8. OpenRGB Bridge, Plugins (WASM / HID-JSON) & Custom-Build-Generator

*(Tab **Plugins & Bridge**)*

### OpenRGB SDK Bridge (Port `6742`)
1. Starte OpenRGB und aktiviere dort den **SDK Server** (Standard: `127.0.0.1:6742`).
2. Prüfe in Lumen unter **OpenRGB SDK Bridge** Host & Port und klicke auf **`SDK testen`**.
3. Alle gefundenen OpenRGB-Controller erscheinen in der Liste. Mit **`In 2D-Ansicht übernehmen`** wird ein Gerät wie eine Lampe im Raum positioniert und mit den Lumen-Effekten synchronisiert (Farbverlauf um seine Position). Nicht übernommene Geräte (z. B. RAM, GPU, Mainboard, die Lumen selbst steuert) werden nicht angefasst.

### Spiele-Integration (Module, Standard: aus)
- **CS2 Game State Integration:** Lumen schreibt `gamestate_integration_lumen.cfg` in den CS2-Ordner (CS2 danach neu starten). CT blau, T orange; Bombe gelegt: rot blinkend, entschärft: grün, explodiert: rot.
- **Razer-Chroma-Emulator:** Nur für Programme, die die REST-API nutzen, nicht für das native SDK.
- **SteelSeries-GameSense-Emulator:** Eine Farbe für alle Geräte, keine Zonen.

### Native Peripherie
Der DualSense, das Makropad und Logitech-Lightspeed-Mäuse (z. B. G305, 1 LED, HID++ 2.0, G HUB nicht gleichzeitig verwenden) werden beim Einstecken automatisch erkannt und erscheinen als eigene Karte in der 2D-Ansicht.

### WASM-Effekt- & HID-JSON-Plugins (`plugins/`)
Klicke auf **`Beispiel-Plugins anlegen`** und **`Plugin-Ordner öffnen`**, um Vorlagen im Ordner `plugins/` neben `rgb_profiles.json` zu erzeugen:
- **HID-JSON-Geräte (`.rgbplugin.json`):** Zum Aktivieren die Dateiendung `.disabled` entfernen (also `mein_geraet.rgbplugin.json`). Felder: `vid`, `pid`, `usage_page`, `usage`, `report_type` (`"output"` oder `"feature"`), `report_id`, `packet_len`, `led_count`, `r_offset`, `g_offset`, `b_offset`, `stride`, `header_hex`, `rate_hz`.
- **WASM-Effekte (`.wasm`):** Sandbox-Ausführung über `wasmi`. Das WASM-Modul exportiert `render(t_ms: i32, x_0_1000: i32, y_0_1000: i32) -> i32` (Rückgabe `0x00RRGGBB`). Aktiviert wird ein WASM-Effekt im Profil-JSON über `"effect": "wasm:<dateiname_ohne_endung>"` (für HID-JSON-Plugins).
- **Bestätigung:** Ein neues Plugin ist inaktiv, bis du es im UI per Checkbox aktivierst und bestätigst. Die Bestätigung gilt für genau diesen Dateiinhalt; wird die Datei geändert, muss sie neu bestätigt werden.
- **Grenzen:** WASM-Module dürfen höchstens 16 MiB Speicher belegen und je Aufruf nur begrenzt rechnen. HID-JSON-Plugins können beliebige Daten an ihr USB-Gerät senden, aktiviere also nur Dateien aus vertrauenswürdiger Quelle.

### Custom-Build-Generator (früher „Forge“)
Hilfswerkzeug, um eine maßgeschneiderte Lumen-Version für einen anderen PC bauen zu lassen. Im Dialog steht ein Erklärungstext; die Felder (z. B. Anzahl LEDs pro Lüfter) sind beschriftet:
- Analysiert entweder **diesen PC** oder ein eingefügtes JSON von `python scripts/discover_hardware.py --json`.
- Ermittelt passende Treiber, listet nicht direkt unterstützte USB-HID-Geräte auf (aktiviert ggf. automatisch die OpenRGB Bridge), erstellt ein passendes `hardware.json` + `forge_plan.json` und erzeugt den fertigen `gh workflow run forge.yml ...`-Befehl.

---

## 9. Konfigurationsdateien, Logs & Fehlerbehebung

### Wichtige Dateien
**Windows, installiert:** Lumen liegt unter `C:\Program Files\Lumen`, alle Dateien unten liegen in `%APPDATA%\Lumen`. Die Trennung ist Absicht: Lumen läuft mit Adminrechten und darf nicht aus einem Ordner starten, in den jedes Programm schreiben kann. Beim Update von 0.7.5 oder älter (`%LOCALAPPDATA%\Lumen`) übernimmt Lumen die Einstellungen beim ersten Start, stellt Autostart und Verknüpfungen um und entfernt die alte `.exe`; die alten Einstellungsdateien bleiben als Sicherung liegen.

**Windows, portabel:** Außerhalb von `C:\Program Files` sucht Lumen `rgb_config.json` ab dem Ordner der `.exe` aufwärts durch die übergeordneten Ordner; die übrigen Dateien liegen im selben Ordner.

**macOS / Linux:** Findet Lumen keine bestehende Konfiguration, legt es alle Dateien in einem beschreibbaren Nutzerordner an (macOS: `~/Library/Application Support/Lumen/`, Linux: `~/.config/Lumen/`), da App-Bundles, DMG und AppImage schreibgeschützt sind.

| Datei | Inhalt |
| :--- | :--- |
| `rgb_profiles.json` | Hauptspeicher: Profile, Gruppen, Geräte-Overrides, Kalibrierung, Offline-Beleuchtung, Automatisierung, Module, Smart Home, Cooling, Nanoleaf, Fensterposition. |
| `rgb_profiles.json.bak` | Vorheriger Stand. Ist die Hauptdatei beschädigt oder fehlt sie, stellt Lumen ihn wieder her, zeigt einen Hinweis und hebt die defekte Datei als `rgb_profiles.json.defekt-…` auf. Zum Zurücksetzen beide Dateien löschen. |
| *(Zugangs-Token)* | Home-Assistant- und Nanoleaf-Token stehen unter Windows verschlüsselt (DPAPI, an dein Benutzerkonto gebunden) in `rgb_profiles.json`. Auf einem anderen PC oder Konto musst du sie neu eingeben bzw. neu koppeln. |
| `rgb_config.json` | Kompatibilitätsdatei für CLI-Daemon / Python-Referenzskripte (`legacy-python/`) (wird beim Speichern automatisch synchronisiert). |
| `hardware.json` | Optionaler Export der Canvas-Karten und LED-Offsets (wird beim Start bevorzugt geladen, falls vorhanden). |
| `Lumen.log` | Rotierendes Diagnose-Protokoll (max. 512 KB + `.log.1`, auch im Diagnose-Modal einsehbar). |
| `lumen_fans.json` | Nur vorhanden, solange Lumen Mainboard-Lüfter steuert: Originalzustand der Kanäle, damit er nach einem Absturz beim nächsten Start wiederhergestellt wird (Windows). |
| `plugins/` | Ordner für `.rgbplugin.json`- und `.wasm`-Dateien. |

### Automatische Updates
Lumen prüft kurz nach dem Start gegen die GitHub Releases, ob eine neuere Version existiert (manuell: `⚙` → *Über* → *Nach Updates suchen*). Gibt es eine, erscheint oben das Badge **„Update vX.Y.Z“**:

1. Klick auf das Badge lädt das signierte Update herunter (Fortschritt in Prozent im Badge).
2. Die Signatur wird gegen den fest eingebauten öffentlichen Schlüssel geprüft; ungültige Pakete werden abgelehnt.
3. Das Update wird installiert (Windows: NSIS im stillen Modus), Einstellungen werden gespeichert und Lumen startet automatisch neu.

Schlägt das automatische Update fehl (z. B. kein Netz oder macOS-Gatekeeper), erscheint eine Meldung und die Release-Seite öffnet sich zum manuellen Download. Deine Konfigurationsdateien bleiben dabei erhalten.

**Für Entwickler (Release-Prozess):** Einmalig `cargo tauri signer generate -w lumen.key` ausführen, den öffentlichen Schlüssel in `rust/rgb-tauri/tauri.conf.json` unter `plugins.updater.pubkey` eintragen und den privaten Schlüssel als GitHub-Secret `TAURI_SIGNING_PRIVATE_KEY` (optional `TAURI_SIGNING_PRIVATE_KEY_PASSWORD`) hinterlegen. Beim Tag-Push (`v*`) baut `release.yml` signierte Pakete und erzeugt mit `scripts/make_latest_json.py` die `latest.json`, die der Updater abruft.

### Häufige Probleme & Lösungen
- **RAM wird nicht erkannt / Fehler bei `PawnIOLib.dll`:**
  - [PawnIO](https://pawnio.eu) installieren (`winget install namazso.PawnIO`), prüfen ob `pawnio\SmbusPIIX4.bin` (AMD) bzw. `SmbusI801.bin` (Intel) vorhanden ist, und `Lumen.exe` **als Administrator** starten.
- **Geräte flackern oder reagieren verzögert:**
  - Hersteller-Software (Corsair iCUE, Gigabyte RGB Fusion / GCC, ASUS Armoury Crate) beenden bzw. deren Hintergrunddienste stoppen, da sie gleichzeitig auf dieselben USB-HID-/SMBus-Endpunkte schreiben.
- **Home Assistant verbindet nicht:**
  - Prüfe URL (HTTP vs. HTTPS, IP statt `.local`) und ob der Long-Lived Access Token keine Leerzeichen enthält.
- **Yeelight im LAN reagiert nicht:**
  - *LAN-Steuerung* in der Yeelight-App aktivieren und Port `55443` im lokalen Netz nicht per Firewall blockieren.
- **WLED / Nanoleaf bleibt dunkel:**
  - Bei WLED UDP Port `4048` und LED-Anzahl prüfen; bei Nanoleaf zuerst über den 5–7s-Power-Button neu koppeln und UDP Port `60222` in der Windows-Firewall freigeben.
