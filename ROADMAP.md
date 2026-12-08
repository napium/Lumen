# Ideen & nächste Schritte

Gesammelte Ideen, die noch nicht umgesetzt sind.

## Geplant

1. Unterstützung von spezifischen Features für Spiele z.b CS2 - unterschiedliche Beleuchtung je nach dem ob man CT oder T ist. Rot blinken wenn die Bombe im Spiel gelegt wurde. Vorher eine Liste erstellen mit Spielen die soetwas unterstützen würden. Technische Basis für CS2/Dota 2: offizielle Game State Integration (lokaler HTTP-Empfänger, `.cfg` wird automatisch in den Spielordner geschrieben).

   Hersteller-SDK-Emulation (Razer Chroma, SteelSeries GameSense, Corsair iCUE, Logitech, MSI Mystic Light) bringt für Spiele wenig: Die meisten Programme laden die native SDK-DLL des Herstellers und prüfen teils deren Signatur. Ohne installierte Hersteller-Software lässt sich Lumen dort nicht einhängen, und „dazwischenhängen“ (Proxy-DLL, Hooking) widerspricht dem Grundsatz unten. Deshalb ist der Fokus auf offiziellen Spielschnittstellen (CS2/Dota 2 per Game State Integration).

   **Bereits umgesetzt (optionale Module, standardmäßig aus):**
   - CS2 Game State Integration (Port 27184): Lumen schreibt `gamestate_integration_lumen.cfg` in den CS2-Ordner (Steam-Bibliotheken werden automatisch gesucht, Datei wird beim Deaktivieren/Beenden entfernt; CS2 danach neu starten). Team-Farbe: CT blau, T orange; Bombe gelegt: rot blinkend, entschärft: grün, explodiert: rot. Zuschauer/Menü: keine Überlagerung. Per Skript mit simulierten Payloads getestet, **Test mit echtem CS2 offen** (auf dem Entwicklungs-PC nicht installiert).
   - SteelSeries-GameSense-Emulator (Port 51248, legt `coreProps.json` an): Test mit Apex Legends offen, unklar ob Apex GameSense nutzt. Es gibt nur eine Farbe für alle Geräte, keine Zonen, kein Blinken.
   - Razer-Chroma-REST-Emulator (Port 54235): nur für Programme, die die REST-API nutzen. Wallpaper Engine nutzt sie nicht (lädt `RzChromaSDK64.dll` mit Signaturprüfung, für iCUE `CUESDK.x64_2017.dll`).

   **Nicht weiterverfolgt:** Corsair iCUE, Logitech LED SDK, MSI Mystic Light/ASUS Aura (native DLLs, kaum Spiele-Integration bekannt), Wallpaper Engine als Testprogramm.

   **Grundsatz:** Es werden nur offizielle Schnittstellen genutzt (Game State Integration, RGB-SDKs der Hersteller). Kein Auslesen von Spielspeicher, keine Manipulation von Spielprozessen oder -dateien, keine Bildschirm- oder Log-Auswertung als Ersatz. Spiele ohne offizielle Schnittstelle oder mit empfindlichem Anti-Cheat (z. B. Valorant) sind ausgeschlossen.

   Für die Game State Integration wird CS2 genutzt.

2. Falls möglich im Spiel nur die Tastaturtasten beleuchten die auch ein Keybind haben. Brauche dazu noch ein Testkeyboard.

   **Machbarkeit (Stand: Konzept, kein Code):** Technisch machbar, aber nur für CS2 und mit mehreren Bausteinen. Zahlen/Pfade sind aus dem Gedächtnis und vor der Umsetzung zu prüfen.
   - **Keybinds lesen:** Die Game State Integration liefert keine Tastenbelegung. CS2 legt die Belegung als KeyValues-Datei im Steam-Benutzerordner ab (vermutlich `Steam\userdata\<SteamID3>\730\local\cfg\cs2_user_keys_0_slot0.vcfg`, Zeilen wie `"W" "+forward"`). Lumen müsste die Datei nur lesen, nicht verändern. Das ist neu gegenüber dem Grundsatz (bisher nur GSI) und müsste dort ausdrücklich erlaubt werden. Nicht eingetragene Tasten gelten als Standardbelegung, die Lumen fest mitbringen müsste.
   - **Taste → LED zuordnen:** Über VialRGB kennt Lumen je LED nur Position (x, y) und Flags (`vialrgb.rs`), keine Tastennamen. Über die OpenRGB-Anbindung gibt es dagegen Tastennamen: Die Roccat Vulcan 120 Aimo (`1E7D:3098`) wird von OpenRGB erkannt und liefert 106 benannte LEDs (`Key: Escape`, `Key: Tab`, `Key: 1` …). Damit entfällt der Zuordnungsassistent für OpenRGB-Geräte; Lumen muss nur die Namen aus dem Controller-Datensatz auslesen (`openrgb.rs` verwirft sie bisher) und auf die CS2-Tastennamen abbilden. Für reine VialRGB-Keyboards bliebe ein Assistent (LED leuchtet, Taste drücken) oder ein Layout-Import.
   - **Anzeige:** Die OpenRGB-Bridge steuert nur Geräte an, die in die 2D-Ansicht übernommen wurden (je Gerät ein Farbverlauf um die Position im Raum, Verbindung mit 10 Geräten getestet). Für das Feature braucht es eine Pro-LED-Maske (Tasten mit Keybind an, Rest gedimmt/aus), aktiv nur, solange die GSI ein laufendes Spiel meldet. Die Engine kennt bisher nur eine Farbe pro externer Quelle und pro übernommenem OpenRGB-Gerät.
   - **Testgeräte:** Roccat Vulcan (über OpenRGB) ist angeschlossen; die Corsair-60 %-Tastatur kann später gegengeprüft werden. Mehrere Belegungs-Slots und Mausbelegung bleiben außen vor.

3. Kann man die App auch als Webapp gestalten die dann zumindest die USB Geräte unterstützt und Hardware Settings setzen kann? Vermutlich soll daraus ein eigenes Projekt werden. Hierzu brauche ich eine Einschätzung ob und wie das gemacht werden könnte.

   **Machbarkeit (Stand: Einschätzung, kein Code):** Gut machbar als eigenes Projekt auf Basis von **WebHID** (nicht WebUSB, da OS-HID-Treiber sonst blockieren), sinnvoll zugeschnitten als **Geräte-Konfigurator für USB-Hardware & Onboard-Speicher** (wie Vial/Wootility) – nicht als 1:1-Ersatz für die Desktop-App.
   - **Was im Browser funktioniert:**
     - **QMK / VialRGB** (`vialrgb.rs`): sehr gut über VIA Raw HID (`0xFF60:0x0061`), inkl. EEPROM-Save (`0x09`).
     - **Corsair Lighting Node CORE/PRO** (`nodecore.rs`): Vendor-HID (`0x1B1C`), Hardware-Modi und Helligkeit.
     - **Corsair AIO (H150i etc.)** (`h150i.rs`): CoolIT HID mit CRC-8, Kühlmitteltemp/RPM lesen, Pumpenmodus, Lüfterkurven und Pumpen-LEDs setzen.
     - **Gigabyte ITE Mainboard** (`board.rs`) & **Logitech Lightspeed** (`logitech.rs`): wahrscheinlich über Vendor-Usages (`0xFF89/0xCC` bzw. `0xFF00/0x0002`), vorher im Browser gegen OS-/Treiber-Locking testen. **DualSense** (`dualsense.rs`) je nach OS eingeschränkt.
   - **Was im Browser grundsätzlich nicht geht:** RAM über SMBus/`PawnIO` (`ram.rs`), GPU über I2C/`AMD ADL` (`gpu.rs`), Mainboard-Lüfter über LPC/`PawnIO` (`superio.rs`), OpenRGB-TCP (`openrgb.rs`), LAN-HTTP-Geräte (CORS/Mixed Content) sowie geschützte Standard-Tastatur-/Maus-HID-Interfaces ohne eigenes Vendor-Interface.
   - **Grenzen:** WebHID läuft nur in Chromium-Desktop-Browsern (Chrome/Edge/Brave/Opera; kein Firefox/Safari/iOS), braucht eine einmalige manuelle Gerätefreigabe durch den Nutzer (`requestDevice`), unter Linux Udev-Regeln und darf nicht parallel zur laufenden Desktop-App/Hersteller-Software auf dasselbe Gerät schreiben. Keine Hintergrund-Effekt-Engine bei geschlossenem/gedrosseltem Tab – Fokus klar auf Hardware-Einstellungen („Offline“-Modus).
   - **Repo & Code-Übernahme:** Eigenes Repository ist sinnvoll (eigenes Hosting z. B. via GitHub Pages/PWA, anderer Funktionsumfang).
     - **Empfehlung für den Start:** Statische Webapp / PWA in TypeScript + WebHID. Die 4–5 HID-Protokolle aus `rgb-core` (je ~100–250 Zeilen) über ein gemeinsames `HidTransport`-Interface nach TS portieren; Styling (`styles.css`), Farbwähler und AIO-Kurven-UI lassen sich aus `rust/rgb-tauri/ui/` übernehmen, wenn dort ein kleiner Transport-Adapter statt direkter `invoke(...)`-Aufrufe verwendet wird.
     - **Spätere Option bei vielen Treibern:** Paketbau/Parsing in ein OS-freies Rust-Crate (`rgb-proto` ohne `hidapi`/sync-`read_timeout`) auslagern und per `wasm-bindgen` im Web-Repo mit WebHID verheiraten.
   - **Nächster Schritt (Spike):** Kleine HTML/JS-Testseite über `localhost`, um mit `navigator.hid.requestDevice` an den realen USB-Geräten (besonders Mainboard `0xFF89/0xCC` und Logitech `0xFF00/0x0002`) Lese-/Schreibzugriff unter Windows/Chrome zu verifizieren.

4. Unterstützung von mehr Hardware. Akutell wird nur mein Setup unterstützt (neu nativ: Logitech-Lightspeed-Mäuse wie die G305). Vielleicht ein automatischer Scanner, der dann die Hardwareünterstützung hinzufügen kann ohne KI einschalten zu müssen.

   **Nächste Kandidaten für native Treiber** (damit OpenRGB nur noch als Quelle für das Layout dient): Roccat Vulcan, Corsair-60-%-Tastatur. OpenRGB steht unter GPL-2.0, Treiber entstehen daher nach Protokollwissen, nicht durch Code-Übernahme.

5. Unterstützung von Loxone als Smarthome System

# Probleme

1. Das Macropad 1337 ist an einem USB Hub angeschlossen. Genau wie die Tastatur und der USB Slipstream für das Headset. Wenn das Macropad 1337 mit im Audio Visualisierer ist, dann knackt der Sound. Prüfen ob sich das beheben lässt und falls es geht, dann fix bauen.

2. **Issue #1:** Unterstützung für Displays von Wasserkühlungen/Grafikkarten (z. B. Corsair Elite LCD, Protokoll siehe HydroScreen) als Spike.
