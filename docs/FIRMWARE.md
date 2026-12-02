# Firmware: Auftrag und Spezifikation

Dieses Dokument ist der Arbeitsauftrag für die Firmware des Leitstands. Es enthält alles, was man braucht, um sie ohne Rückfragen zu bauen: Hardware, Pinbelegung, Display-Protokoll, Aufbau des Codes, Bedienlogik und Meilensteine mit Abnahmekriterien.

Vorher lesen: `CLAUDE.md`, `docs/SPEC.md`, `docs/PROTOCOL.md`.

---

## 0. Getroffene Annahmen (änderbar)

Diese Punkte waren offen und sind hier vorläufig festgelegt. Wenn Aaron etwas anderes will, hier ändern und `docs/DECISIONS.md` ergänzen.

| Thema | Festlegung |
|---|---|
| Display-Ausrichtung | **quer, 480 × 272** |
| Piepser | an, mit drei Mustern, per Kommando abschaltbar |
| Drehrad lang drücken | **Übersicht** (Tag/Woche/Monat), kein Einstellungsmenü |
| Lizenz / Marlin-Code | **eigener DWIN-Treiber.** Marlin (GPL) nur als Referenz lesen, keinen Code kopieren |

---

## 1. Grundprinzip

**Das Gerät ist dumm.** Die Firmware

- meldet Tasten, Drehrad und Drucktaster als Events an den Mac,
- zeichnet auf dem Display, was der Mac im `state`-Kommando schickt,
- setzt die LEDs nach dem `state`,
- piept auf Kommando.

**Keine Projektlogik, keine Zeiten, keine Menüs im ESP.** Welche Ansicht gezeigt wird und was ein Drehen bedeutet, entscheidet der Mac (Mac-App, siehe COMPANION.md). Einzige Ausnahmen, die die Firmware selbst zeigt: Startbildschirm und "Nicht verbunden". Dazu kommt ein Schutz: In `critical` filtert sie Eingaben und piept beim Wechsel einmal (siehe 7.5).

Warum: Die Firmware soll man selten flashen müssen. Alles, was sich oft ändert, liegt auf dem Mac.

---

## 2. Hardware

| Teil | Details |
|---|---|
| Mikrocontroller | ESP32-S3-DevKitC-1 **N16R8** (Arceli), 16 MB Flash, 8 MB Octal-PSRAM |
| Display | **DWIN DMT48270C043_04WN** aus dem Ender 3 V2, 4,3", 480 × 272, eigener Prozessor (T5UIC1), Ansteuerung per UART |
| Drehrad | Encoder mit Drucktaster auf der Display-Platine (A, B, ENT), elektrisch direkt am ESP |
| Piepser | auf der Display-Platine, direkt am ESP |
| Tasten | 14 Titan-Switches (Roccat Vulcan), gegen GND: 4 Agents, 6 belegbar, 4 unten (seit 0.3.0, vorher 10) |
| LEDs | 26 × WS2812B in einer Kette, über Pegelwandler 74AHCT125 (seit 0.5.0 ohne Dock, 0.3.0 bis 0.4.0: 28, davor 24) |
| Verbindung zum Mac | **natives USB** des ESP32-S3 (USB-CDC), Buchse "USB", nicht "COM" |

---

## 3. Pinbelegung

**Nicht verwenden:** GPIO 19/20 (natives USB), **26 bis 37** (Flash und PSRAM beim N16R8, Benutzung führt zu Abstürzen), 0/3/45/46 (Boot-Pins), 43/44 (UART0, auf dem Board mit **TX/RX** beschriftet, hängt am COM-Chip und bekommt Boot-Meldungen; das Display gehört trotzdem an 8/9), 48 und evtl. 38 (Onboard-RGB-LED, je nach Board-Version).

| Funktion | GPIO | Hinweis |
|---|---|---|
| Encoder A | 4 | `INPUT_PULLUP` |
| Encoder B | 5 | `INPUT_PULLUP` |
| Encoder-Drucktaster (ENT) | 6 | `INPUT_PULLUP`, aktiv LOW |
| Piepser | 7 | Ausgang, erst `digitalWrite` testen; nur Klicken → passiver Piepser, dann `ledcWriteTone` |
| DWIN: ESP sendet (TX) → Display RX | 8 | UART1 |
| DWIN: ESP empfängt (RX) ← Display TX | 9 | UART1 |
| Slot 1 bis 6 | 13, 14, 15, 16, 17, 18 | `INPUT_PULLUP`, aktiv LOW |
| Bestätigen | 21 | `INPUT_PULLUP` |
| Abbrechen | 39 | `INPUT_PULLUP` (vorher ✗ Ablehnen) |
| Pausieren | 40 | `INPUT_PULLUP` (vorher ✎ Korrektur) |
| Modell | 41 | `INPUT_PULLUP` (vorher MODE) |
| Agent 1 bis 4 | 10, 11, 12, 42 | `INPUT_PULLUP`, aktiv LOW |
| LED-Daten | 47 | über 74AHCT125 und 330 Ω zur ersten LED |
| Reserve | 1, 2 | |

Die ersten 10 Tasten behalten ihre Pins aus dem alten Layout, die Agent-Tasten kommen aus der Reserve. Die Zuordnung steht nur in `config::KEYS` (`firmware/src/config.h`).

**Verdrahtung der Tasten** (am Gerät gebaut und geprüft, 26.11.2026). Anordnung von oben:

```
Agent 1  Agent 2 | Slot 1  Slot 2  Slot 3
Agent 3  Agent 4 | Slot 4  Slot 5  Slot 6
Bestätigen  Pausieren  Abbrechen  Modell
```

- Jede Taste hat einen eigenen Pin, keine Matrix. Das zweite Bein aller Tasten hängt an einer gemeinsamen Masse-Leitung, die an einen beliebigen G-Pin geht. Welches Bein an Masse kommt, ist egal; einheitlich das gleiche Bein hilft bei der Fehlersuche.
- Keine Dioden, keine Widerstände: Die Firmware schaltet den Pull-up im Chip ein.
- Prüfen: Mac-App beenden (sie belegt sonst die USB-Verbindung, und die Tasten wechseln Projekte und Fenster), dann `.venv/bin/pio device monitor` in `firmware/`. Jeder Druck ergibt genau eine Zeile, z. B. `{"evt":"key","key":"slot","n":1,"press":"short"}`, ab 0,5 s Halten `"press":"long"`.

Display-Stecker: VCC an **5 V**, GND an GND. Die UART-Pegel des Displays sind 3,3 V, also direkt verbinden, ohne Pegelwandler. TX und RX über Kreuz: Display-TX an ESP-RX (GPIO 9), Display-RX an ESP-TX (GPIO 8).

```cpp
// Serial1 for the DWIN display
Serial1.begin(115200, SERIAL_8N1, /*rx=*/9, /*tx=*/8);
```

---

## 4. Das DWIN-Display (T5UIC1-Befehlssatz)

### 4.1 Grundlagen

- UART **115200 Baud, 8N1**
- Jeder Befehl ist ein Rahmen:
  ```
  AA  <Befehl>  <Daten …>  CC 33 C3 3C
  ```
- 16-Bit-Werte (Koordinaten, Farben) werden **High-Byte zuerst** gesendet
- Farben sind **RGB565**: `((r & 0xF8) << 8) | ((g & 0xFC) << 3) | (b >> 3)`
- **Nach dem Zeichnen muss "Update" gesendet werden**, sonst erscheint nichts

### 4.2 Befehle

Quelle: DWIN-Doku "DGUS DWIN T5UIC1" (im Repo `mriscoc/Ender3V2S1` unter `docs/`) und Marlin `Marlin/src/lcd/e3v2/common/dwin_api.cpp`. **Marlin ist GPL: nur lesen, nicht kopieren.** Die Byte-Folgen beim ersten Test am echten Display prüfen.

| Funktion | Befehl | Daten |
|---|---|---|
| Handshake | `00` | keine. Antwort: `AA 00 4F 4B CC 33 C3 3C` ("OK") |
| Hintergrundlicht | `30` | 1 Byte Helligkeit, ca. `0x1F` bis `0xFF` |
| Ausrichtung | `34` | `5A A5` + 1 Byte: 0 = 0°, 1 = 90°, 2 = 180°, 3 = 270° |
| Update (anzeigen) | `3D` | keine |
| Bildschirm löschen | `01` | Farbe (2 Byte) |
| Linie | `03` | Farbe, xStart, yStart, xEnd, yEnd (je 2 Byte) |
| Rechteck | `05` | Modus (1 Byte: 0 = Rahmen, 1 = gefüllt, 2 = XOR), Farbe, xStart, yStart, xEnd, yEnd |
| Text | `11` | 1 Byte Flags+Größe, Textfarbe, Hintergrundfarbe, x, y, dann ASCII-Bytes |

**Text-Flags-Byte:** `(widthAdjust << 7) | (showBackground << 6) | size`

| `size` | Schrift (B × H in Pixeln) |
|---|---|
| 0x00 | 6 × 12 |
| 0x01 | 8 × 16 |
| 0x02 | 10 × 20 |
| 0x03 | 12 × 24 |
| 0x04 | 14 × 28 |
| 0x05 | 16 × 32 |
| 0x06 | 20 × 40 |
| 0x07 | 24 × 48 |
| 0x08 | 28 × 56 |
| 0x09 | 32 × 64 |

Mit `showBackground = 1` wird hinter dem Text die Hintergrundfarbe gemalt. **So lassen sich Werte überschreiben, ohne vorher ein Rechteck zu löschen.** Für sich ändernde Werte (Timer) immer so zeichnen.

**Beispiel:** "Hallo" in Weiß auf Schwarz, Schrift 8×16, an Position (10, 20):
```
AA 11 41 FF FF 00 00 00 0A 00 14 48 61 6C 6C 6F CC 33 C3 3C
```

### 4.3 Wichtige Eigenheiten

- **Schriften liegen im Display**, nicht im ESP. Nur ASCII, **keine Umlaute** in der Standard-Schrift. Darum `ä→ae`, `ö→oe`, `ü→ue`, `ß→ss` in der Firmware umwandeln, bevor der Text gesendet wird.
- **Tempo:** 115200 Baud ≈ 11 KB/s. Ein voller Neuaufbau mit vielen Elementen dauert sichtbar. Deshalb:
  - Beim Ansichtswechsel einmal komplett neu zeichnen
  - Danach **nur geänderte Elemente** neu zeichnen (vorher/nachher vergleichen)
  - Pro Durchlauf nur einmal `Update` senden
- **Ausrichtung:** Das Panel ist von Haus aus quer (480 × 272). Im Drucker hat Marlin es mit `1` hochkant gedreht (272 × 480). Für quer beim Start `34 5A A5 00` senden, `02` falls das Display umgekehrt eingebaut ist. Am Gerät geprüft am 24.11.2026: `0` passt.
- **Strom:** Mit voller Helligkeit 200 bis 300 mA. Standard-Helligkeit auf ca. 50 % setzen.
- **Display antwortet nicht:** Wenn der Handshake fehlschlägt, im Abstand von 1 s erneut versuchen. Tasten und LEDs laufen trotzdem weiter.

---

## 5. Aufbau des Codes

PlatformIO, Arduino-Framework. Code, Bezeichner und Kommentare auf **Englisch**.

```
firmware/
├── platformio.ini
└── src/
    ├── main.cpp       setup(), loop(): ruft die Module nacheinander auf, nichts blockiert
    ├── config.h       Pins, Konstanten (Entprellzeit, Langdruck-Schwelle, Helligkeiten)
    ├── protocol.*     JSON-Zeilen über USB-CDC lesen/schreiben (ArduinoJson)
    ├── dwin.*         Low-Level-Treiber: Rahmen bauen, Befehle aus Abschnitt 4.2
    ├── ui.*           Ansichten aus dem State zeichnen, nur Änderungen neu
    ├── input.*        10 Tasten + Encoder + ENT: Entprellung, kurz/lang, Rastungen
    ├── leds.*         WS2812B-Kette (FastLED oder Adafruit_NeoPixel), Animationen
    └── beeper.*       Tonmuster, nicht blockierend
```

`platformio.ini`:
```ini
[env:leitstand]
platform = espressif32
board = esp32-s3-devkitc-1
framework = arduino
board_build.arduino.memory_type = qio_opi
build_flags =
  -DARDUINO_USB_CDC_ON_BOOT=1
  -DARDUINO_USB_MODE=1
monitor_speed = 115200
lib_deps =
  bblanchon/ArduinoJson@^7
  fastled/FastLED@^3.7
```

**Regeln:**
- **Nichts blockiert.** Kein `delay()` in der Hauptschleife. Animationen (Pulsieren, Blinken) und Töne laufen über `millis()`.
- Encoder per Interrupt oder schneller Abfrage, **ein Event pro Rastung**
- Entprellung Tasten 20 ms. Kurz < 500 ms, lang ≥ 500 ms. Das Event wird beim **Loslassen** gesendet (kurz) bzw. **beim Erreichen von 500 ms** (lang, nur einmal).
- Ungültiges JSON verwerfen, nie abstürzen. Unbekannte Felder ignorieren.
- LED-Helligkeit **hart auf max. 70 %** begrenzen, unabhängig vom Kommando, dazu Strombremse 400 mA (Strombudget USB). Seit 0.6.0, vorher 20 %

---

## 6. Protokoll mit dem Mac

Vollständig in `docs/PROTOCOL.md`. Hier das Wichtigste und die Erweiterungen für das DWIN-Display.

**Gerät → Mac:**
```json
{"evt":"hello","fw":"0.3.0","proto":2,"display":"dwin480x272"}
{"evt":"key","key":"agent","n":2,"press":"short"}
{"evt":"key","key":"cancel","press":"short"}
{"evt":"knob","delta":1}
{"evt":"knob","press":"long"}
```
Tasten: `agent` 1 bis 4, `slot` 1 bis 6, `confirm`, `cancel`, `pause`, `model` (Tabelle in `docs/PROTOCOL.md`).

**Mac → Gerät:**
```json
{"cmd":"state",
 "view":"main",
 "header":{"title":"Kliqtape","color":"#22c55e","time":"1:42h"},
 "lines":[
   {"text":"Wochenbericht","right":"0:55h","style":"alert","note":"Agent 1 wartet"},
   {"text":"Gartenplaner","right":"0:20h","style":"normal","note":""}
 ],
 "footer":"Agent 1 wartet auf dich",
 "ring":{"color":"#22c55e","mode":"solid"},
 "agents":[{"color":"#3b82f6","mode":"pulse"},{"color":"#a855f7","mode":"on"}],
 "slots":[{"color":"#22c55e","mode":"on"},{"color":"#22c55e","mode":"dim"}],
 "fkeys":"on",
 "window":{"label":"SSH Pi","remaining":"12 min"}}
{"cmd":"beep","pattern":"click"}
{"cmd":"brightness","display":60,"leds":20}
{"cmd":"sound","on":false}
{"cmd":"ping"}
```

---

## 7. Ansichten (480 × 272, quer)

Alle Maße in Pixeln. Hintergrund überall `#0D1014`.

### 7.1 `main` und `preview`

Geteilte Ansicht (seit 0.4.0, Entwurf C vom 25.11.2026): links das Projekt, rechts vier Zeilen.

```
┌──────────────┬─────────────────────────────────────────┐ y=0
│▌Kliqtape     ║▌ Logo-Varianten                       1 │ Zeile 1  0..56
│▌Branding     ║▌ arbeitet  (in Agent-Farbe)             │
│▌1:42:07      ╠═════════════════════════════════════════╡ 2 px Trennung
│▌heute  4:15h ║██ Farbpalette pruefen                 2 █│ alert: ganz in Agent-Farbe
│▌Woche 18:40h ║██ braucht dich                          █│
│▌────────     ╠═════════════════════════════════════════╡
│▌Modell       ║▌ Styleguide als PDF                   3 │
│▌Opus 5.5     ║▌ fertig                                 │
│▌             ╠═════════════════════════════════════════╡
│▌             ║▌ frei                                 4 │
╞══════════════╩═════════════════════════════════════════╡ y=236, 2 px
│ ■ Hetzner Server braucht etwas             SSH 12 min  │ Footer 238..272 (8×16)
└────────────────────────────────────────────────────────┘ y=272
```

- **Links (152 px, Hintergrund `#161B21`):** Balken 6 px in `header.color`. `header.title` in 10×20, bricht bei mehr als 12 Zeichen an einem Leerzeichen in eine zweite Zeile um. `header.time` in 16×32 (laufende Uhr). Darunter `side[0]` und `side[1]` als Etikett links, Wert rechts (8×16), nach einer Linie `side[2]` als Etikett über dem Wert.
- **Rechts, 4 Zeilen à 57 px, getrennt durch 2 px `#3A424C`:** Balken 6 px in `lines[].color`, `text` in 8×16, `right` rechtsbündig, `note` darunter in der Zeilenfarbe. `alert` füllt die ganze Zeile mit der Zeilenfarbe und schreibt weiß. `active` (Auswahl in `preview`) hellt den Hintergrund auf `#1B2229` auf, mit weißer Linie oben und unten. `muted` schreibt grau.
- **Footer:** `notice` mit einem Quadrat in `notice.color` und dem Text, sonst `footer`. Rechts `window` in Türkis.
- **`main`:** rechts die 4 Agents des aktiven Projekts. **`preview`:** rechts die Projektliste, links die Werte des angewählten Projekts. Das aktive Projekt läuft dabei weiter.

### 7.2 `overview`

Header mit "Heute", "Woche" oder "Monat". Zeilen als Liste (Aufbau wie `insights`), zusätzlich ein Balken pro Zeile, Länge proportional zu `bar` (0 bis 100) aus den Zeilendaten: `{"text":"Kliqtape","right":"4:10h","bar":80,"color":"#22c55e"}`.

### 7.3 `insights`

Header = Agent-Name. Zeilen = letzte Aktionen, `right` = Uhrzeit. Footer = Laufzeit.

### 7.4 `mode`

Header "Modell wählen". Zeilen = Modelle, aktuell gewähltes als `active`. Footer "Rad: wählen · Drücken: übernehmen · Modell: abbrechen".

### 7.5 `critical`

- Rahmen 6 px in Lila `#7F77DD` rundum
- Header: "Kritische Freigabe" in Lila
- Zeile 1: Projekt und Agent (10×20)
- Zeile 2 und 3: die Aktion in **großer Schrift** (16×32), z.B. `git push` / `origin main`
- Footer: "Stick beruehren · Abbrechen zum Ablehnen"
- **Beim Wechsel in `critical` piept die Firmware selbst einmal `long`**, ohne `beep`-Kommando. Nur beim Wechsel, nicht bei jedem weiteren `state` mit `critical`.
- **Schutz in der Firmware:** Solange `critical` angezeigt wird, sendet die Firmware **keine** Events für Drehrad, ENT und Bestätigen und auch keine für die übrigen Tasten. **Nur Abbrechen (`cancel`) wird gesendet**, damit man ablehnen kann. Das sichert zusätzlich zum Companion ab, der diese Events ebenfalls ignoriert.

### 7.6 Lokale Ansichten der Firmware

- **`boot`:** beim Start: "LEITSTAND" groß in der Mitte, darunter Firmware-Version. Bis zum ersten `state`.
- **`offline`:** wenn 5 s kein Kommando kam: "Nicht verbunden" in der Mitte, LED-Ring dimmt auf 5 % Weiß. Beim nächsten Kommando sofort zurück.

---

## 8. Bedienlogik des Drehrads

Die Firmware meldet nur `knob`-Events. **Was sie bewirken, entscheidet der Mac.** Diese Tabelle ist die Vorgabe für die Mac-App (`companion/`) und zum Verständnis hier dokumentiert.

| Situation | Drehen | Kurz drücken | Lang drücken |
|---|---|---|---|
| **main** | Projektliste öffnen (`preview`) | Timer des aktiven Projekts stoppen oder starten | zum Projekt aus der Notiz unten wechseln |
| **preview** | weiter blättern; nach 3 s ohne Bewegung zurück zu `main`. Das aktive Projekt läuft weiter | zum angewählten Projekt wechseln, Piepser `click` | abbrechen |
| **insights** | durch Aktionen scrollen | zurück | zurück |
| **mode** | Modell wählen | übernehmen, Piepser `click` | abbrechen |
| **critical** | **nicht gesendet** | **nicht gesendet** | **nicht gesendet** |

Übersichten und Auswertungen (Heute, Woche, Monat) gehören in die Desktop-Version am Mac, nicht aufs Rad. `overview` bleibt in der Firmware, falls der Mac sie zeigen will. Am Gerät geprüft am 25.11.2026: Drehrichtung musste umgedreht werden (`ENC_REVERSE`).

**Kritische Freigaben gehen ausschließlich über den Sicherheitsschlüssel**, nie über Rad oder Tasten (außer Abbrechen zum Ablehnen). In `critical` sendet die Firmware darum nur `cancel`, siehe 7.5. Siehe `docs/SECURITY.md`.

---

## 9. LEDs

| Index | LEDs | Gesteuert über |
|---|---|---|
| 0, 1 | A1, A2 | `agents[]`: Farbe und Modus vom Mac |
| 2, 3, 4 | P1, P2, P3 | `slots[]`: Farbe und Modus vom Mac |
| 5, 6, 7 | P6, P5, P4 (Rückweg der Schlange) | `slots[]` |
| 8, 9 | A4, A3 | `agents[]` |
| 10 bis 13 | Bestätigen, Pausieren, Abbrechen, Modell (von links) | `fkeys`: `on` = feste, satte LED-Farben Grün/Gelb/Rot/Blau (`#00FF00`, `#FFA000`, `#FF0000`, `#0000FF`), oder Farben pro Taste vom Mac (seit 0.7.0), immer mit 70 % der Helligkeit; `off` |
| 14 bis 25 | Ring ums Drehrad (noch nicht angeschlossen) | `ring.color`, `ring.mode` (`solid`, `pulse`, `flash`, `off`) |

So ist die Kette seit 29.11.2026 verdrahtet und am Gerät geprüft: in Schlangenlinie unter den Tasten, Daten an GPIO 47 über 220 Ω, ohne Pegelwandler. Die Zuordnung steht nur in `config.h` (`LED_AGENT`, `LED_SLOT`, `LED_FKEY`, `LED_RING_FIRST`), ein Test prüft, dass jeder Platz genau einmal vergeben ist. Bis 0.5.0 lagen die LEDs in festen Blöcken (Ring, Slots, untere Tasten, Agents). Modi für `agents` und `slots`: `off`, `dim` (40 %), `on`, `pulse`, `blink` (0,5 s an/aus). Jeder Agent hat eine feste Farbe, sein Zustand steckt im Modus (Vorgabe in `docs/PROTOCOL.md`).

`pulse` = Sinus, Periode 1,5 s. `flash` = einmal kurz aufleuchten (300 ms), dann zurück.

---

## 10. Piepser

| Muster | Ton |
|---|---|
| `click` | 1 × 15 ms |
| `double` | 2 × 60 ms, 80 ms Pause (Agent wartet) |
| `long` | 1 × 400 ms (kritische Freigabe, kommt beim Wechsel in `critical` automatisch) |

`{"cmd":"sound","on":false}` schaltet alle Töne ab, bis zum nächsten `on:true` oder Neustart.

---

## 11. Meilensteine mit Abnahme

Immer ein Meilenstein nach dem anderen. Jeder endet mit einem Commit (Conventional Commits, Englisch) und einem Häkchen in `docs/ROADMAP.md`.

**M1: Display lebt**
- Handshake, Ausrichtung quer, Bildschirm löschen, Text in drei Größen, Update
- Abnahme: Beim Start erscheint der `boot`-Bildschirm. Über USB-Serial kommt `hello`.

**M2: Eingaben**
- 14 Tasten, Encoder, ENT mit Entprellung und kurz/lang
- Abnahme: Jede Taste und jede Rastung erzeugt genau ein Event im Serial-Monitor. Drehrichtung stimmt (im Uhrzeigersinn = +1).

**M3: LEDs und Piepser**
- Kette mit 26 LEDs (14 an den Tasten verdrahtet und geprüft, Ring offen), Helligkeitsgrenze, `pulse`/`flash`, drei Tonmuster
- Abnahme: Testmuster läuft durch alle LEDs. Strom bei Weiß unter 0,4 A.

**M4: Protokoll und Ansichten**
- `state` vollständig parsen, alle Ansichten aus Abschnitt 7, nur Änderungen neu zeichnen
- `offline` nach 5 s
- Abnahme: Mit `tools/sim.py` (siehe unten) lassen sich alle Ansichten durchschalten. Ein Timer-Update pro Sekunde flackert nicht.

**M5: Härtung**
- Ungültiges JSON, zu lange Zeilen, unbekannte Felder, Display abgesteckt, USB neu eingesteckt
- Abnahme: Nichts davon bringt das Gerät zum Absturz. Nach Wiedereinstecken kommt `hello`.

### Testwerkzeug

Zusätzlich `tools/sim.py` (Python, `pyserial`) anlegen: verbindet sich mit `/dev/cu.usbmodem*`, zeigt eingehende Events, und schickt per Tastendruck Beispiel-States für jede Ansicht. Damit lässt sich die Firmware ohne Mac-App testen.

---

## 12. Was nicht in die Firmware gehört

- Projektnamen, Zeiten, Timer-Logik
- Entscheidung, was Drehen bedeutet
- Wissen über Agents, Apps, Fenster
- Netzwerk (WLAN/Bluetooth bleiben aus)
- Speichern von Daten im Flash (außer evtl. Helligkeit)
- **Erkennen des Sicherheitsschlüssels.** Der Stick steckt an einer eigenen Buchse am MacBook, nicht am Gerät. Ob er steckt, weiß nur der Mac. Einziges Geheimnis im Flash ist der Kopplungsschlüssel (SECURITY.md).
