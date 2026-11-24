# Entscheidungen

Kurz und datiert. Neue Einträge oben. Wer eine Entscheidung ändert, schreibt einen neuen Eintrag und verweist auf den alten.

## 2026-11-24: Sicherheitsschlüssel, Schutz in `critical`

- In `critical` sendet die Firmware **nur** ✗ (Taste 8). Drehrad, ENT, ✓ und die übrigen Tasten erzeugen dort kein Event. Das ersetzt die frühere Regel aus "Das Gerät ist dumm", nach der nur der Mac filtert: Kritische Freigaben gehen ausschließlich über den Stick, und doppelt hält besser.
- Beim Wechsel in `critical` piept die Firmware selbst einmal `long`.
- Neuer Dock-Zustand `window` (türkis `#14B8A6`, dauerhaft) und optionales Feld `window` im `state` für ein offenes SSH-Freigabe-Fenster.
- Die Firmware erkennt den Stick nicht und speichert keine Schlüssel oder Geheimnisse.

## 2026-11-24: Versionen fest, PlatformIO von Hand aktualisieren

`platformio.ini` nennt Plattform und Bibliotheken mit **exakter Version** (z. B. `platformio/espressif32@8.0.0`), nicht wie in FIRMWARE.md mit `^7` bzw. ohne Version. Grund: Jeder Build, lokal und in der CI, nutzt dieselbe Toolchain. Ein stilles Update kann sonst das Display-Timing oder den USB-Treiber ändern. **Renovate kennt PlatformIO nicht**, darum werden diese Versionen von Hand aktualisiert. Renovate hält nur GitHub Actions und PlatformIO selbst (`requirements-ci.txt`) aktuell.

## 2026-11-24: Sprache

Code (Firmware, Skripte), Bezeichner, Kommentare und Commit-Nachrichten auf **Englisch** (wie in FIRMWARE.md vorgegeben), auch in Workflows, Job- und Schrittnamen und `renovate.json`. README, `docs/`, CHANGELOG, Issue- und PR-Vorlagen und SECURITY.md auf **Deutsch** mit kurzem englischem Absatz im README.

## 2026-11-24: Lizenz MIT (Aaron und Noah)

Der Leitstand ist ein Werkzeug für uns selbst. MIT hält Weitergabe einfach. Voraussetzung: kein fremder GPL-Code im Repo (siehe DWIN-Treiber).

## 2026-11-24: Annahmen aus FIRMWARE.md, Abschnitt 0

Vorläufig festgelegt, änderbar:

- **Display quer, 480 × 272.**
- **Piepser an**, drei Muster (`click`, `double`, `long`), per `sound` abschaltbar.
- **Drehrad lang drücken = Übersicht** (Tag/Woche/Monat), kein Einstellungsmenü.
- **Eigener DWIN-Treiber.** Marlin (GPL) nur als Referenz lesen, keinen Code kopieren.

## 2026-11-24: Das Gerät ist dumm

Keine Projektlogik, Zeiten oder Menüs im ESP, alles entscheidet der Mac. Ausnahmen: Ansichten `boot` und `offline`. Grund: Die Firmware soll man selten flashen müssen.

## 2026-11-24: Natives USB statt UART-Brücke

Verbindung zum Mac über das native USB des ESP32-S3 (Buchse "USB"). UART0 (GPIO 43/44, Buchse "COM") bleibt frei, weil dort Boot-Meldungen landen, die das JSON-Protokoll stören würden.
