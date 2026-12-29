# Changelog

## Unveröffentlicht

### Performance
- Im Tray oder minimiert zeichnet die Oberfläche nicht mehr weiter (Windows).

## 0.8.0

### Performance
- Änderungen an den Einstellungen werden gesammelt und kurz darauf im Hintergrund gespeichert.
- Einstellungen und Layouts werden nur nach Änderungen neu aufbereitet statt für jedes Bild.
- Unveränderte Farben werden an Controller, WLED, OpenRGB und Nanoleaf nur noch einmal pro Sekunde gesendet.
- Controller, Maus und Makropad laufen über denselben Ablauf; der Overlay-Effekt wirkt jetzt auch dort.
- GPU-Last wird direkt von Windows gelesen, ohne dauerhaft laufende PowerShell.
- Kleineres Programm durch optimierten Release-Build.

### Stabilität
- Stürzt ein Teil von Lumen ab, blockiert er die anderen nicht mehr; Abstürze stehen im Log.
- Beenden wartet höchstens 8 Sekunden auf Geräte, die Lüfter werden zuerst zurückgesetzt.
- Ein doppelter Start während des Hochfahrens öffnet keine zweite Instanz mehr.
- Nanoleaf-Livesteuerung nutzt die richtige Adresse.
- Home Assistant und Yeelight laufen getrennt, mit wachsender Wartezeit nach Fehlern. Bei abgelehntem Token stoppt Lumen die Befehle und meldet es.
- Yeelight: nur ein Befehl je Änderung und höchstens rund einer pro Sekunde (Grenze der Lampen).
- Deaktivierte Yeelight-, Home-Assistant- und Nanoleaf-Leuchten werden ausgeschaltet.
- Ambilight richtet sich jetzt auch bei Lüftern, RAM, GPU, AIO und Mainboard nach der Position.
- Gamma und Weißabgleich wirken auch bei Maus und Controller.
- Der Audio-Visualizer folgt einem Wechsel des Ausgabegeräts.
- Verlassene Razer-Chroma-Sitzungen laufen ab.
- Umlaute und geteilte Anfragen in der lokalen API; Tray-Menü folgt Profilwechseln; Log mit Datum und ohne Dauerwiederholungen.
- Eine nicht antwortende AIO liefert keine 0 °C mehr als Messwert.

### Geändert
- Neu gestaltete Oberfläche.
- **Installation nach `C:\Program Files\Lumen`**, Einstellungen und Log unter `%APPDATA%\Lumen`; die bisherigen Daten werden beim ersten Start übernommen.
- **Lokale HTTP-API:** Änderungen (`/profile`, `/brightness`, `/notify`, `/off`) nur noch per `POST`. Skripte oder Stream-Deck-Tasten mit `GET` müssen angepasst werden.
- **Plugins** sind erst nach Bestätigung aktiv, auch bereits vorhandene. Eine geänderte Datei muss neu bestätigt werden.

### Sicherheit
- Home-Assistant- und Nanoleaf-Token werden verschlüsselt gespeichert (Windows DPAPI).
- Strengere Prüfung von `Origin` und `Host` bei allen lokalen Schnittstellen.
- Content Security Policy für die Oberfläche, zusätzliche Schutz-Header und Warnhinweis bei der Smartphone-Steuerung.
- Links werden ohne `cmd` und ohne Adminrechte geöffnet, nur zur Projektseite.
- Speicherlimit für WASM-Plugins.
- `serde_json` aktualisiert; Build-Abläufe auf feste Versionen gesetzt.

### Behoben
- Lüfterkurven nach CPU- oder GPU-Last reagieren jetzt.
- Lüfter gehen nach Update oder Absturz wieder an das BIOS zurück.
- Zugriffe auf RAM und Lüfterchip laufen nur noch mit Sperre.
- Eine beschädigte Profildatei wird aus der Sicherung wiederhergestellt statt überschrieben.
- Das Beispiel-WASM-Plugin war fehlerhaft und ließ sich nicht laden.

## 0.7.5

### Neu
- Ein Profil lässt sich als Standardprofil festlegen (`•••`-Menü). Es wird bei jedem Programmstart geladen.

## 0.7.4

### Geändert
- Profile speichern jetzt auch die Anordnung der 2D-Ansicht (Gehäuse, Monitor) sowie für Smart-Home-, Nanoleaf- und OpenRGB-Geräte, ob sie aktiv sind, wo sie liegen, ihre Helligkeit und Gruppe.
- Profile, die noch keine eigene Anordnung haben, übernehmen beim ersten Wechsel die bisherige.

## 0.7.3

### Neu
- **Logitech-Lightspeed-Mäuse nativ** (getestet: G305): Steuerung per HID++ 2.0 ohne G HUB oder OpenRGB. Die Maus ist wie DualSense und Makropad immer aktiv, erscheint mit genau einer LED in der 2D-Ansicht und folgt den Effekten.
- **OpenRGB-Geräte übernehmen:** Geräte aus OpenRGB lassen sich in die 2D-Ansicht übernehmen, positionieren, gruppieren und mit Helligkeit versehen.
- **CS2 Game State Integration** (Modul, Standard: aus): Teamfarbe, Bombe gelegt/entschärft/explodiert. Bisher nur mit simulierten Payloads getestet.
- **Razer-Chroma-REST-Emulator** und **SteelSeries-GameSense-Emulator** (Module, Standard: aus).
- Smartphone-Kopplung: gekoppelte Geräte sind optisch zusammengefasst.

### Geändert
- PC-Statuswerte werden alle 0,5 s abgefragt, die Balken animieren weich. Die Wassertemperatur wird nur alle 5 s gelesen.
- Module Plugins, Forge und lokale API sind standardmäßig aus.

### Behoben
- RAM blinkte weiß (z. B. bei Tetris), wenn OpenRGB lief: Die Bridge sendet nur noch an übernommene Geräte und schaltet den Custom-Modus nur für diese.
- ROADMAP und Dokumentation aufgeräumt.
