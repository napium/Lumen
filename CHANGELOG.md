# Changelog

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
