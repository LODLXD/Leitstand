# Changelog

Alle wichtigen Änderungen an der Firmware. Format nach [Keep a Changelog](https://keepachangelog.com/de/1.1.0/), Versionen nach [SemVer](https://semver.org/lang/de/). Die Version oben muss mit `FW_VERSION` in `firmware/src/version.h` übereinstimmen, sonst bricht die CI ab.

## [0.8.0] - 2026-12-02

### Hinzugefügt

- Kopplung mit dem Mac: `pair` zeigt einen sechsstelligen Code (Ansicht `pairing`), Bestätigen + Abbrechen 3 s gehalten übernimmt den Schlüssel, gespeichert im NVS. Danach meldet das Gerät `paired`
- Signierte Events: Nach `session` hängt ein gekoppeltes Gerät an jedes Event `ctr` und `sig` (HMAC-SHA256), eigene SHA-256-Implementierung mit Tests in `env:native`
- `hello` meldet `paired`

### Geändert

- Protokoll 3 (PROTOCOL.md). Ein gekoppeltes Gerät ohne `session` sendet keine Events

## [0.7.0] - 2026-11-30

### Hinzugefügt

- `fkeys` nimmt auch Farben pro Taste an (`{"confirm":"#00ff00","pause":…,"cancel":…,"model":…}`), damit sie sich in der Mac-App einstellen lassen. `"on"` zeigt weiter die festen Farben, Protokoll bleibt 2

## [0.6.0] - 2026-11-29

Kam zusammen mit 0.7.0 in einem PR nach `main` und hat darum keinen eigenen Tag und kein eigenes Release. Enthalten ist sie in [v0.7.0](https://github.com/LODLXD/Leitstand/releases/tag/v0.7.0).

### Geändert

- **LED-Reihenfolge wie verdrahtet:** Die Kette läuft in Schlangenlinie unter den Tasten (A1 A2 P1 P2 P3 P6 P5 P4 A4 A3, dann Bestätigen, Pausieren, Abbrechen, Modell). Eine Tabelle in `config.h` ordnet jede Taste ihrem Platz zu, der Ring kommt ans Ende (14 bis 25). Am Gerät mit allen 14 Tasten geprüft
- **Heller:** Obergrenze 70 % statt 20 %, am Gerät festgelegt. `leds` im Kommando `brightness` gilt jetzt relativ zu dieser Grenze, 100 % in der Mac-App sind 70 %. Die Strombremse von 400 mA bleibt
- Die vier unteren Tasten leuchten mit 70 % der Helligkeit statt 40 % und in satten LED-Farben (reines Grün, Gelb, Rot, Blau). Die Bildschirmfarben wirkten auf den LEDs falsch: Grün sah hellblau aus, Rot pink
- Farbkorrektur von FastLED (`TypicalLEDStrip`) für alle LEDs, damit auch die Farben vom Mac stimmen

## [0.5.0] - 2026-11-29

### Entfernt

- **Dock für den Sicherheitsschlüssel:** Der Stick steckt an einer eigenen Buchse am MacBook. Die beiden Dock-LEDs und das Feld `dock` im `state` fallen weg, ein noch gesendetes `dock` wird ignoriert. Grund in docs/DECISIONS.md (29.11.2026)

### Geändert

- 26 statt 28 LEDs: Die Agent-LEDs rücken auf die Plätze 22 bis 25 (vorher 24 bis 27). Verdrahtet war noch nichts

## [0.4.0] - 2026-11-25

### Hinzugefügt

- Geteilte Hauptansicht: links Projekt, laufende Uhr, Werte und Modell, rechts die 4 Agents des aktiven Projekts, unten Meldungen aus anderen Projekten
- Projektliste (`preview`) im selben Aufbau, das aktive Projekt läuft beim Blättern weiter
- Neue Felder `side` und `notice` im `state`
- Tasten, Drehrad und Drucktaster werden gelesen, entprellt und als Events gemeldet
- Lange Projektnamen brechen links in eine zweite Zeile um
- Werkzeug `tools/font/build_hzk.py`: baut aus einer TTF-Schrift die Schriftdatei fürs Display (JetBrains Mono)

### Geändert

- Drehrichtung des Rads umgedreht, am Gerät geprüft

## [0.3.0] - 2026-11-25

### Geändert

- **Neues Tastenlayout, Protokoll 2:** 14 Tasten (4 Agents, 6 belegbar, Bestätigen, Abbrechen, Pausieren, Modell) statt 10. Tasten-Events tragen Namen statt Nummern, z. B. `{"evt":"key","key":"agent","n":2,"press":"short"}`
- `slots` sind jetzt Einträge mit Farbe und Modus (`off`, `dim`, `on`, `pulse`, `blink`) statt fester Zustände, die Farbe bestimmt der Mac
- In `critical` wird nur noch Abbrechen gemeldet (vorher ✗)

### Hinzugefügt

- `agents`: 4 LEDs für die Agent-Tasten, am Ende der LED-Kette (28 statt 24 LEDs)
- Neuer LED-Modus `blink` für Fehler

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
