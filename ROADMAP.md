# Ideen & nächste Schritte

Nur offene Punkte. Was umgesetzt ist, steht im [CHANGELOG](CHANGELOG.md).

## Geplant

1. **Spiele-Integration mit echten Spielen testen.** CS2 Game State Integration (bisher nur mit simulierten Daten, CS2 ist auf dem Entwicklungs-PC nicht installiert) und SteelSeries GameSense mit Apex Legends (unklar, ob Apex GameSense nutzt).

   **Grundsatz:** Es werden nur offizielle Schnittstellen genutzt (Game State Integration, RGB-SDKs der Hersteller). Kein Auslesen von Spielspeicher, keine Manipulation von Spielprozessen oder -dateien, keine Bildschirm- oder Log-Auswertung als Ersatz. Spiele ohne offizielle Schnittstelle oder mit empfindlichem Anti-Cheat (z. B. Valorant) sind ausgeschlossen. Native Hersteller-SDKs (iCUE, Logitech, Mystic Light, Aura) werden nicht weiterverfolgt.

2. **Falls möglich im Spiel nur die Tastaturtasten beleuchten, die auch ein Keybind haben.** Braucht noch ein Testkeyboard.

   **Machbarkeit (Konzept, kein Code):** Technisch machbar, aber nur für CS2. Zahlen und Pfade sind aus dem Gedächtnis und vor der Umsetzung zu prüfen.
   - **Keybinds lesen:** Die Game State Integration liefert keine Tastenbelegung. CS2 legt sie als KeyValues-Datei im Steam-Benutzerordner ab (vermutlich `Steam\userdata\<SteamID3>\730\local\cfg\cs2_user_keys_0_slot0.vcfg`, Zeilen wie `"W" "+forward"`). Lumen müsste die Datei nur lesen. Das müsste im Grundsatz oben ausdrücklich erlaubt werden. Nicht eingetragene Tasten gelten als Standardbelegung, die Lumen mitbringen müsste.
   - **Taste → LED zuordnen:** Über VialRGB kennt Lumen je LED nur Position und Flags, keine Tastennamen. OpenRGB liefert Namen (Roccat Vulcan 120 Aimo: 106 benannte LEDs wie `Key: Escape`). `openrgb.rs` verwirft sie bisher. Reine VialRGB-Tastaturen bräuchten einen Assistenten oder Layout-Import.
   - **Anzeige:** Braucht eine Pro-LED-Maske (belegte Tasten an, Rest gedimmt), aktiv nur während eines Spiels. Die Engine kennt bisher nur eine Farbe pro externem Gerät.
   - **Testgeräte:** Roccat Vulcan (über OpenRGB), später die Corsair-60-%-Tastatur.

3. **Unterstützung von mehr Hardware.** Aktuell wird nur das eigene Setup unterstützt. Vielleicht ein automatischer Scanner, der Hardware ohne KI hinzufügen kann.

4. **Loxone als Smart-Home-System.**

## Probleme

1. Das Macropad 1337 hängt wie Tastatur und Headset-Slipstream an einem USB-Hub. Ist es im Audio-Visualizer, knackt der Ton. Prüfen, ob sich das beheben lässt.

2. **Issue #1:** Unterstützung für Displays von Wasserkühlungen und Grafikkarten (z. B. Corsair Elite LCD, Protokoll siehe HydroScreen) als Spike.
