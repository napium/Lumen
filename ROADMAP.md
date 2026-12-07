# Ideen & nächste Schritte

Gesammelte Ideen, die noch nicht umgesetzt sind.

## Geplant

1. Unterstützung von spezifischen Features für Spiele z.b CS2 - unterschiedliche Beleuchtung je nach dem ob man CT oder T ist. Rot blinken wenn die Bombe im Spiel gelegt wurde. Vorher eine Liste erstellen mit Spielen die soetwas unterstützen würden. Technische Basis für CS2/Dota 2: offizielle Game State Integration (lokaler HTTP-Empfänger, `.cfg` wird automatisch in den Spielordner geschrieben).

   Zusätzlich prüfen: Lumen als Emulator für RGB-SDKs anderer Hersteller (z. B. Razer Chroma REST-API, SteelSeries GameSense, ggf. Logitech/Corsair/MSI Mystic Light), damit Spiele mit eingebauter RGB-Unterstützung Lumen direkt ansteuern, ohne dass die Hersteller-Software installiert ist.

   **Testspiele aus der eigenen Steam-Bibliothek** (Einschätzung aus dem Gedächtnis, nicht verifiziert – in den Spieloptionen nach einer Lichtoption suchen und hier eintragen, was tatsächlich vorhanden ist):

   | System | Testspiel | Status |
   |---|---|---|
   | Razer Chroma | Wallpaper Engine | gesetzt |
   | SteelSeries GameSense | Apex Legends (Alternative: PUBG) | zu prüfen |
   | Corsair iCUE | Battlefield 6, Gears 5, DiRT Rally 2.0 | zu prüfen |
   | Logitech LED SDK | PUBG, Destiny 2 | zu prüfen |
   | ASUS Aura / MSI Mystic Light | kein Kandidat bekannt | offen |

   **Grundsatz:** Es werden nur offizielle Schnittstellen genutzt (Game State Integration, RGB-SDKs der Hersteller). Kein Auslesen von Spielspeicher, keine Manipulation von Spielprozessen oder -dateien, keine Bildschirm- oder Log-Auswertung als Ersatz. Spiele ohne offizielle Schnittstelle oder mit empfindlichem Anti-Cheat (z. B. Valorant) sind ausgeschlossen.

   Für die Game State Integration wird CS2 genutzt.

   **Vorgehen Wallpaper Engine (Test am Windows-PC):** Wallpaper Engine kann Licht an mehrere Hersteller-Systeme abgeben, daher eignet es sich als Testprogramm für mehrere SDKs auf einmal (welche genau, ist noch zu prüfen).
   1. In Wallpaper Engine unter *Einstellungen → Allgemein* bzw. *Plugins* nachsehen, welche Lichtsysteme auswählbar sind (Razer Chroma, Corsair iCUE, Logitech usw.), und hier eintragen.
   2. Die Hersteller-Software nicht installieren. Das Lumen-Emulationsmodul muss dann die Schnittstelle bereitstellen (Razer Chroma: lokale REST-API `localhost:54235`).
   3. Wallpaper-Engine-Lichtoption aktivieren, ein Wallpaper mit deutlichen Farbwechseln wählen und prüfen, ob die Farben bei Lumen ankommen.
   4. Pro SDK Ergebnis notieren: erkannt ja/nein, Farben korrekt, Latenz, Verhalten beim Beenden.
   5. Danach die Spiele aus der Tabelle gegen die jeweiligen SDKs prüfen.

2. Falls möglich im Spiel nur die Tastaturtasten beleuchten die auch ein Keybind haben. Brauche dazu noch ein Testkeyboard.

3. Kann man die App auch als Webapp gestalten die dann zumindest die USB Geräte unterstützt und Hardware Settings setzen kann? Vermutlich soll daraus ein eigenes Projekt werden. Hierzu brauche ich eine Einschätzung ob und wie das gemacht werden könnte.

4. Unterstützung von mehr Hardware. Akutell wird nur mein Setup unterstützt. Vielleicht ein automatischer Scanner, der dann die Hardwareünterstützung hinzufügen kann ohne KI einschalten zu müssen.

5. Unterstützung von Loxone als Smarthome System

# Probleme

1. Das Macropad 1337 ist an einem USB Hub angeschlossen. Genau wie die Tastatur und der USB Slipstream für das Headset. Wenn das Macropad 1337 mit im Audio Visualisierer ist, dann knackt der Sound. Prüfen ob sich das beheben lässt und falls es geht, dann fix bauen.

2. **Interface:** Die aktive Farbe wird beim Einzel-LED-Setzen nicht als ausgewählt angezeigt.

3. **Issue #1:** Unterstützung für Displays von Wasserkühlungen/Grafikkarten (z. B. Corsair Elite LCD, Protokoll siehe HydroScreen) als Spike.
