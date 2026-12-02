# Leitstand

[![CI](https://github.com/LODLXD/Leitstand/actions/workflows/ci.yml/badge.svg)](https://github.com/LODLXD/Leitstand/actions/workflows/ci.yml)
![Lizenz MIT](https://img.shields.io/badge/Lizenz-MIT-22C55E)
![ESP32-S3](https://img.shields.io/badge/ESP32--S3-PlatformIO-22C55E)
![Arduino](https://img.shields.io/badge/Framework-Arduino-22C55E)
![Display](https://img.shields.io/badge/Display-DWIN_480%C3%97272-22C55E)
![Mac-App](https://img.shields.io/badge/Mac--App-Tauri_%C2%B7_Rust_%C2%B7_React-22C55E)
![Tests](https://img.shields.io/badge/Tests-80_Firmware_%C2%B7_57_Mac--App-22C55E)

> **In short (English):** A desk control panel for the Mac: an ESP32-S3 with a 4.3" DWIN display, a rotary knob, 14 mechanical keys and 26 LEDs. It shows the current project, its time and the state of up to four AI agents, and sends every key press to the Mac over USB. All logic lives in a small menu bar app (Tauri, Rust core, React UI) that tracks time per project, runs the project keys and keeps everything local. Documentation is in German.

Der Leitstand ist ein Bedienpult für den Schreibtisch, gebaut von Aaron und Noah für uns selbst. Er zeigt, woran gerade gearbeitet wird, wie lange schon und welcher KI-Agent auf eine Antwort wartet. Mit echten Tasten und einem Drehrad wechselt man Projekte, wählt Modelle und gibt Agents frei, ohne das Fenster zu wechseln. Das Gerät ist bewusst dumm: Die Firmware meldet nur Eingaben und zeigt an, was der Mac schickt. Kein WLAN, kein Bluetooth, keine Cloud, nur USB. Auf dem Mac läuft dazu eine kleine App in der Menüleiste: Sie erfasst die Zeit pro Projekt, führt die Projekttasten aus und speichert alles lokal.

![Hauptansicht: links Projekt Kliqtape Branding mit laufender Uhr 1:42:07, heute und Woche, Modell; rechts vier Agents, Agent 2 lila hinterlegt, weil er etwas braucht; unten Hetzner Server braucht etwas und SSH 12 min](docs/screenshots/ansicht-main.png)

| Vorschau | Übersicht | Kritische Freigabe |
|---|---|---|
| ![Projektliste: SQL Datenbank angewählt, Kliqtape Branding läuft weiter](docs/screenshots/ansicht-preview.png) | ![Wochenübersicht mit Balken pro Projekt](docs/screenshots/ansicht-overview.png) | ![Kritische Freigabe mit lila Rahmen: git push origin main](docs/screenshots/ansicht-critical.png) |

<sub>Vorschau aus der Firmware mit erfundenen Beispieldaten (`tools/preview.sh`), Schrift angenähert. Aktuelle Version: 0.4.0.</sub>

> [!NOTE]
> **Stand 0.4.0:** Display, Drehrad und Drucktaster laufen am echten Gerät, mit geteilter Hauptansicht. Die Mac-App erfasst Zeiten und steuert das Gerät im Alltag. Alle 14 Tasten sind verdrahtet und am Gerät geprüft. LEDs und Piepser sind fertig und getestet, aber noch nicht angeschlossen, die Agents folgen. Siehe [Roadmap](docs/ROADMAP.md).

## Inhalt

- [So funktioniert's](#so-funktionierts)
- [Mac-App](#mac-app)
- [Hardware](#hardware)
- [Architektur](#architektur)
- [Sicherheit](#sicherheit)
- [Entwicklung](#entwicklung)
- [Releases und Versionen](#releases-und-versionen)
- [Projektstruktur](#projektstruktur)
- [Grenzen und Ideen](#grenzen-und-ideen)
- [Entstehung](#entstehung)
- [Lizenz](#lizenz)

## So funktioniert's

```mermaid
sequenceDiagram
  participant G as Leitstand (ESP32-S3)
  participant M as Mac (Mac-App)
  G->>M: {"evt":"hello", ...}
  M->>G: {"cmd":"state","view":"main", ...}
  Note over G: zeichnet Ansicht, setzt LEDs
  G->>M: {"evt":"knob","delta":1}
  Note over M: entscheidet: Vorschau aufs nächste Projekt
  M->>G: {"cmd":"state","view":"preview", ...}
```

1. Der Leitstand meldet sich nach dem Einstecken mit `hello`.
2. Der Mac schickt per `state`, was das Display zeigt und wie die LEDs leuchten.
3. Jede Taste und jede Rastung am Drehrad geht als Event an den Mac. Der entscheidet, was passiert, und schickt den nächsten `state`.

Das ganze Protokoll steht in [docs/PROTOCOL.md](docs/PROTOCOL.md).

## Mac-App

![Mac-App, Ansicht Heute: laufendes Projekt mit großer Uhr, Zeitstrahl des Tages und Liste der Projekte](docs/screenshots/app-heute.png)

| Kalender | Statistik | Tasten |
|---|---|---|
| ![Monat mit Stunden pro Tag, darunter der Tag als Zeitstrahl](docs/screenshots/app-kalender.png) | ![Anteile der Projekte als Ring und Rangliste, darunter der Verlauf pro Tag](docs/screenshots/app-statistik.png) | ![Die 14 Tasten wie am Gerät: Agents mit ihren Fenstern, Projekte auf P1 bis P6, Farben der unteren Tasten](docs/screenshots/app-tasten.png) |

<sub>Screenshots mit erfundenen Demo-Daten. Version 0.2.0, noch nicht veröffentlicht.</sub>

- **Zeiterfassung wie mit einem Buzzer:** Drehrad wählt das Projekt, Drücken startet und stoppt. Gerät, Fenster und Menüleiste zeigen dieselbe Zeit.
- **Kalender** mit Monatsübersicht und Zeitstrahl von 0 bis 24 Uhr, Einträge nachtragen und korrigieren.
- **Statistik** für Woche, Monat, Jahr, gesamt oder einen eigenen Zeitraum: Anteile pro Projekt als Ring und Rangliste, Verlauf pro Tag oder Monat. Archivierte Projekte zählen mit.
- **Projekttasten P1 bis P6:** ein Druck wechselt das Projekt und holt seine Fenster nach vorn, egal aus welcher App. Lang drücken macht das vordere Fenster zum Projekt oder beendet es, auf Wunsch samt Programmen.
- **Agents A1 bis A4 je Projekt:** lang drücken gibt einem Agent das vordere Fenster, etwa eine Claude-Sitzung in VS Code (auch einen Tab), kurz drücken holt es zurück. Die Modell-Taste öffnet ein neues VS-Code-Fenster im Projektordner.
- **Farben für alle Tasten** in der App einstellbar, die LEDs leuchten nur, wo etwas belegt ist.
- **Ehrliche Zeiten:** Schläft der Mac, stoppt der Timer beim Einschlafen und fragt danach. Ein Tag zählt bis 4 Uhr früh. Nach einem Absturz fehlen höchstens 5 Sekunden.
- **Lokal:** eine SQLite-Datei auf dem Mac, kein Konto, keine Cloud, keine Schrift oder Daten aus dem Netz.
- **Zugänglich:** alle Bedienelemente mit Namen für VoiceOver, heller und dunkler Modus.

Aufbau, Bauen und Signieren: [docs/COMPANION.md](docs/COMPANION.md).

## Hardware

| Teil | Details |
|---|---|
| Mikrocontroller | ESP32-S3-DevKitC-1 N16R8 (16 MB Flash, 8 MB PSRAM) |
| Display | DWIN DMT48270C043_04WN aus dem Ender 3 V2, 4,3", 480 × 272, per UART |
| Eingaben | Drehrad mit Drucktaster, 4 Agent-Tasten, 6 Projekttasten, Bestätigen, Abbrechen, Pausieren, Modell |
| LEDs | 26 × WS2812B (Ring, Slots, Funktionstasten, Agent-Tasten), max. 70 % Helligkeit, Strombremse 400 mA |
| Ton | Piepser auf der Display-Platine |
| Verbindung | natives USB des S3 (Buchse "USB") |

Pinbelegung und Display-Befehle: [docs/FIRMWARE.md](docs/FIRMWARE.md), Abschnitte 3 und 4.

## Architektur

```mermaid
flowchart LR
  subgraph Mac[Mac-App]
    UIW[Fenster und Menüleiste<br/>React] <--> C[controller<br/>Rust]
    C <--> E[engine]
    C <--> S[(SQLite)]
  end
  C <-- JSON-Zeilen über USB --> USB
  USB[USB-CDC] <--> P[protocol]
  P --> UI[ui] --> D[dwin] --> LCD[DWIN-Display]
  P --> L[leds] --> WS[WS2812B]
  P --> B[beeper]
  IN[input] --> P
```

| Modul | Aufgabe | Stand |
|---|---|---|
| `main.cpp` | einzige Stelle mit Hardware: USB, UART1, LED-Kette, Piepser | fertig; USB, Display und Drehrad am Gerät geprüft |
| `device` | was das Gerät selbst entscheidet: `boot`/`offline`, Piepser bei `critical`, Eingabefilter | fertig, getestet |
| `protocol`, `line_reader`, `state` | JSON-Zeilen lesen und schreiben, zu lange Zeilen verwerfen | fertig, getestet |
| `ui` | Ansichten aus Abschnitt 7, nur Änderungen neu zeichnen | fertig, getestet |
| `dwin`, `canvas` | eigener Treiber für den T5UIC1-Befehlssatz | fertig, Byte-Folgen getestet |
| `leds`, `beeper` | LED-Farben und Animationen, Tonmuster | fertig, getestet |
| `color_util`, `text`, `config.h` | RGB565, Umlaute, Pins und Konstanten | fertig, getestet |
| `input` | Tasten, Encoder, Entprellung, kurz/lang | fertig, getestet, Rad und Tasten am Gerät geprüft |

Auf dem Mac entscheidet `engine` (ohne Ein- und Ausgabe, wie die Firmware testbar), was das Gerät zeigt; `controller` verbindet sie mit der Datenbank und den Tasten, die App selbst schiebt nur Bytes und startet Prozesse.

Alles außer `main.cpp` kommt ohne `Arduino.h` aus und läuft in den Tests auf dem Rechner. Die Hauptschleife blockiert nie: Animationen und Töne laufen über `millis()`, und Zeichenbefehle gehen in einen 4-KB-Puffer.

## Sicherheit

Kritische Freigaben eines Agents (z. B. `git push origin main`) gehen **nur über einen Sicherheitsschlüssel** an einer eigenen Buchse am MacBook, nie über Drehrad oder Tasten. Die USB-Verbindung ist nicht abgesichert, darum darf kein Event vom Gerät allein reichen. In der Ansicht `critical` sendet die Firmware zusätzlich nur noch Abbrechen zum Ablehnen. Den Stick erkennt nur der Mac. Gerät und Mac sind gekoppelt: Das Gerät signiert jeden Tastendruck, sein einziges Geheimnis ist dieser Kopplungsschlüssel. Details in [docs/SECURITY.md](docs/SECURITY.md), Meldeweg für Lücken in [SECURITY.md](SECURITY.md).

## Entwicklung

Voraussetzung: Python 3.11 oder neuer. PlatformIO kommt in eine lokale `.venv`, installiert nur mit passenden Hashes.

```sh
cd firmware
python3 -m venv .venv
.venv/bin/pip install --require-hashes -r requirements-ci.txt

.venv/bin/pio test -e native     # Logik-Tests auf dem Rechner, ohne Hardware
../tools/preview.sh              # Bilder aller Ansichten nach docs/screenshots/
.venv/bin/pio run -e leitstand   # Firmware bauen (erster Lauf lädt die Toolchain)
.venv/bin/pio run -e leitstand -t upload
.venv/bin/pio device monitor     # Events ansehen
```

Hochladen über die Buchse **USB**, nicht **COM**.

**Mac-App** (Rust über `rustup`, Node 22 oder neuer):

```sh
cd companion
npm ci
npx tauri dev                    # Entwicklung
cargo test --workspace           # Tests für den Kern
npx tauri build --bundles app    # Leitstand.app bauen
scripts/screenshots.sh           # Screenshots mit Demo-Daten
```

> [!IMPORTANT]
> Manche ESP32-S3-Boards (Nachbauten, verkauft als N16R8) haben einen Flash-Chip XMC XM25QH128A, den der Standard-Bootloader ablehnt: Der ESP startet dann endlos neu, im Log steht `XMC flash startup fail`. Für diese Boards `-e leitstand-xmc-a` statt `-e leitstand` nutzen, mit gepatchtem Bootloader ([Hintergrund](docs/DECISIONS.md)).

**Konventionen im Code:**

- Code, Bezeichner und Kommentare auf Englisch, Doku auf Deutsch
- Conventional Commits auf Englisch (`feat: …`, `fix: …`)
- Kein `delay()` in `loop()`, Pins nur aus `config.h`
- Hardwareunabhängige Logik in eigene Module ohne `Arduino.h`, getestet in `env:native`
- Kein Code aus Marlin (GPL), nur als Referenz lesen
- Plattform und Bibliotheken exakt gepinnt. Renovate hält GitHub Actions und PlatformIO selbst aktuell, `platformio.ini` wird von Hand gepflegt

## Releases und Versionen

Die Version steht in `firmware/src/version.h` und oben in [CHANGELOG.md](CHANGELOG.md), beide gleich (die CI prüft das). Nach einem Merge auf `main` und grüner CI legt [release.yml](.github/workflows/release.yml) Tag und GitHub Release an. Jeder CI-Lauf legt die fertige `firmware.bin` 14 Tage als Artefakt ab.

| Version | Datum | Inhalt |
|---|---|---|
| 0.4.0 | 25.11.2026 | Geteilte Hauptansicht, Drehrad und Tasten, Schriftwerkzeug |
| 0.3.0 | 25.11.2026 | Neues Tastenlayout, Protokoll 2 |
| 0.2.0 | 24.11.2026 | Display-Treiber, alle Ansichten, Protokoll, LEDs, Piepser, Schutz in `critical` |
| 0.1.0 | 24.11.2026 | Gerüst, `hello` über USB |

## Projektstruktur

```
.
├── .github/            CI, Release, Issue- und PR-Vorlagen
├── docs/
│   ├── FIRMWARE.md     Auftrag und Spezifikation der Firmware
│   ├── PROTOCOL.md     JSON-Zeilen Gerät ↔ Mac
│   ├── SPEC.md         Produkt
│   ├── SECURITY.md     kritische Freigaben
│   ├── DECISIONS.md    Entscheidungen
│   ├── ROADMAP.md      Meilensteine
│   ├── DISPLAY-FONT.md eigene Schrift aufs Display bringen
│   └── screenshots/    Vorschau der Ansichten
├── companion/          Mac-App (Tauri)
│   ├── core/           Rust: engine, store, controller, Tasten, Zeiten (getestet)
│   ├── src-tauri/      Rust: Menüleiste, USB, Prozesse für die Tasten
│   ├── src/            React: Heute, Kalender, Statistik, Projekte, Einstellungen
│   └── scripts/        Screenshots mit Demo-Daten
├── firmware/
│   ├── platformio.ini
│   ├── requirements-ci.txt   PlatformIO mit Hashes
│   ├── src/            main.cpp, config.h, version.h, Module
│   └── test/           Unity-Tests für env:native, Vorschau als SVG
├── tools/
│   ├── preview.sh      Vorschau als PNG (headless Chrome)
│   └── font/           Schriftdatei fürs Display aus einer TTF (JetBrains Mono, OFL)
├── CHANGELOG.md
├── CLAUDE.md
├── SECURITY.md
└── LICENSE
```

## Grenzen und Ideen

- Am Gerät getestet sind Display (alle Ansichten), Drehrad, Drucktaster und die 14 Tasten. LEDs und Piepser sind noch nicht angeschlossen, offen ist u. a., ob der Piepser aktiv oder passiv ist.
- Ein Gehäuse gibt es noch nicht. Ein früher Entwurf passte zu einer älteren Hardware (2"-Display, 10 Tasten) und wird für das 4,3"-Display neu gezeichnet.
- Die Vorschau nähert die Display-Schrift nur an. Die echten Schriften liegen im Display.
- Die Mac-App ist nur ad-hoc signiert. Zum Weitergeben braucht sie eine Developer ID und Notarisierung ([COMPANION.md](docs/COMPANION.md)).
- Leerlauf ohne Ruhezustand erkennt die App noch nicht. Die Agents (Claude-Code-Hooks) fehlen noch.
- Die Display-Schrift kann nur ASCII. Umlaute werden zu `ae`, `oe`, `ue`, `ss`.
- Offene Punkte stehen in [docs/PROTOCOL.md](docs/PROTOCOL.md), [docs/SPEC.md](docs/SPEC.md) und [docs/SECURITY.md](docs/SECURITY.md).

## Entstehung

Entwickelt mit KI-Unterstützung (Claude). Idee, Architektur, Anforderungen, Tests und Betrieb liegen bei uns; jede Änderung ist geprüft und versioniert.

## Lizenz

[MIT](LICENSE), © 2026 Aaron Penalver Höfler und Noah Penalver Höfler.
