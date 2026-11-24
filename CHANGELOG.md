# Changelog

Alle wichtigen Änderungen an der Firmware. Format nach [Keep a Changelog](https://keepachangelog.com/de/1.1.0/), Versionen nach [SemVer](https://semver.org/lang/de/). Die Version oben muss mit `FW_VERSION` in `firmware/src/version.h` übereinstimmen, sonst bricht die CI ab.

## [0.2.0] - 2026-11-24

### Hinzugefügt

- Eigener Treiber für das DWIN-Display: Handshake mit Wiederholung, Ausrichtung, Helligkeit, Rechtecke, Text, Update
- Alle Ansichten: `main`, `preview`, `overview`, `insights`, `mode`, `critical`, dazu `boot` und `offline` nach 5 s ohne Kommando
- Nur Änderungen werden neu gezeichnet: ein Timer-Update ist ein einziger Textbefehl, ohne Flackern
- Protokoll: `state`, `beep`, `brightness`, `sound`, `ping`; ungültige und zu lange Zeilen werden verworfen
- SSH-Freigabe-Fenster: Name und Restzeit rechts im Footer in Türkis, Dock-LEDs türkis
- Schutz in `critical`: nur ✗ wird gemeldet, beim Wechsel piept das Gerät einmal lang
- LED-Farben und Animationen (Ring, Slots, Funktionstasten, Dock), hart auf 20 % begrenzt
- Tonmuster `click`, `double`, `long` ohne Blockieren, abschaltbar
- Vorschau aller Ansichten ohne Hardware (`tools/preview.sh`)
- Build-Umgebung `leitstand-xmc-a` für Boards mit Flash-Chip XMC XM25QH128A, die sonst endlos neu starten

### Geändert

- Display-Ausrichtung `0` (quer), am Gerät geprüft. Mit `1` stand das Bild hochkant

### Behoben

- Große States kamen über USB teils unvollständig an, das Gerät zeigte dann „Nicht verbunden“: Empfangspuffer von 256 auf 4096 Byte vergrößert

## [0.1.0] - 2026-11-24

### Hinzugefügt

- Gerüst: PlatformIO-Projekt für den ESP32-S3 N16R8, Pinbelegung, CI und Releases
- Gerät meldet sich nach dem Start mit `hello` über USB
- Farbumrechnung für das Display (RGB565) und Umlaut-Umwandlung für die ASCII-Schrift, mit Tests ohne Hardware
