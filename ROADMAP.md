# Ideen & nächste Schritte

Gesammelte Ideen, die noch nicht umgesetzt sind.

## Geplant

1. **Einstellungen: Lüfterkurven erweitern**
   - Auch andere Lüfterkurven (nicht nur die drei Radiator-Lüfter der H150i) anpassbar machen, z. B. eigene Presets und frei wählbare Stützpunkte.
   - Erledigt: Der Kühlungs-Reiter hat einen eigenen Platz und erscheint nur, wenn eine H150i verbunden ist oder war.
   - Erledigt: Reiter „Mainboard-Lüfter“ (ITE-Super-I/O, getestet mit IT8688E auf Gigabyte B550) mit Live-Drehzahlen, fester Drehzahl oder Kurve pro Kanal, Mindest-Duty 20 % und BIOS-Rückfall beim Beenden. Nur Windows mit PawnIO; auf Linux ungetestet.
2. **Fenster und Dialoge immer im Vordergrund**
   - Erledigt für Update- und Rückfrage-Dialoge (liegen über den Einstellungen). Neue Dialoge müssen dieselbe Ebene nutzen (`#modal`, `#update-modal` in `styles.css`).
3. ***Startanimation verbessern*
   - es gibt einen grafischen Bug im Schriftzug der Startanimation. Der muss behoben werden

## Probleme
1. Das Macropad 1337 ist an einem USB Hub angeschlossen. Genau wie die Tastatur und der USB Slipstream für das Headset. Wenn das Macropad 1337 mit im Audio Visualisierer ist, dann knackt der Sound. Prüfen ob sich das beheben lässt und falls es geht, dann fix bauen.
2. Die installierte exe hat glaube ich keinen Zugriff auf den RAM. Zumindest wird er mir damit nicht angezeigt, das muss geprüft und behoben werden.

## Offen

- **Linux:** Audio-Visualizer (Monitor-Quelle unter Pulse/PipeWire) und Screen-Sync (X11 einfach, Wayland per Portal/PipeWire).
- **Interface:** Die aktive Farbe wird beim Einzel-LED-Setzen nicht als ausgewählt angezeigt.
- **Issue #1:** Unterstützung für Displays von Wasserkühlungen/Grafikkarten (z. B. Corsair Elite LCD, Protokoll siehe HydroScreen) als Spike.
