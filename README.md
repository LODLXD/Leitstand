# Leitstand

[![CI](https://github.com/LODLXD/Leitstand/actions/workflows/ci.yml/badge.svg)](https://github.com/LODLXD/Leitstand/actions/workflows/ci.yml)
![Lizenz MIT](https://img.shields.io/badge/Lizenz-MIT-22C55E)
![ESP32-S3](https://img.shields.io/badge/ESP32--S3-PlatformIO-22C55E)
![Arduino](https://img.shields.io/badge/Framework-Arduino-22C55E)
![Display](https://img.shields.io/badge/Display-DWIN_480%C3%97272-22C55E)
![Tests](https://img.shields.io/badge/Tests-9-22C55E)

> **In short (English):** A desk control panel for the Mac: an ESP32-S3 with a 4.3" DWIN display, a rotary knob, ten mechanical keys and 24 LEDs. It shows the current project, its time and the state of up to six AI agents, and sends every key press to the Mac over USB. All logic lives on the Mac; the firmware only reports input and draws what it is told. Documentation is in German.

Der Leitstand ist ein Bedienpult für den Schreibtisch, gebaut von Aaron und Noah für uns selbst. Er zeigt, woran gerade gearbeitet wird, wie lange schon und welcher KI-Agent auf eine Antwort wartet. Mit echten Tasten und einem Drehrad wechselt man Projekte, wählt Modelle und gibt Agents frei, ohne das Fenster zu wechseln. Das Gerät ist bewusst dumm: Die Firmware meldet nur Eingaben und zeigt an, was der Mac schickt. Kein WLAN, kein Bluetooth, keine Cloud, nur USB.

> [!NOTE]
> **Stand: Meilenstein 0 (Gerüst).** Die Firmware meldet sich per USB, Display, Tasten und LEDs folgen. Siehe [Roadmap](docs/ROADMAP.md).

## Inhalt

- [So funktioniert's](#so-funktionierts)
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
  participant M as Mac (Hammerspoon)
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

## Hardware

| Teil | Details |
|---|---|
| Mikrocontroller | ESP32-S3-DevKitC-1 N16R8 (16 MB Flash, 8 MB PSRAM) |
| Display | DWIN DMT48270C043_04WN aus dem Ender 3 V2, 4,3", 480 × 272, per UART |
| Eingaben | Drehrad mit Drucktaster, 6 Slot-Tasten, ✓ ✗ ✎ MODE |
| LEDs | 24 × WS2812B (Ring, Slots, Funktionstasten, Dock), max. 20 % Helligkeit |
| Ton | Piepser auf der Display-Platine |
| Verbindung | natives USB des S3 (Buchse "USB") |

Pinbelegung und Display-Befehle: [docs/FIRMWARE.md](docs/FIRMWARE.md), Abschnitte 3 und 4.

## Architektur

```mermaid
flowchart LR
  USB[USB-CDC] <--> P[protocol]
  P --> UI[ui] --> D[dwin] --> LCD[DWIN-Display]
  P --> L[leds] --> WS[WS2812B]
  P --> B[beeper]
  IN[input] --> P
```

| Modul | Aufgabe | Stand |
|---|---|---|
| `config.h` | Pins und Konstanten | fertig |
| `color`, `text` | RGB565, `#rrggbb` lesen, Umlaute für die ASCII-Schrift | fertig, getestet |
| `dwin` | eigener Treiber für den T5UIC1-Befehlssatz | M1 |
| `input` | Tasten, Encoder, Entprellung, kurz/lang | M2 |
| `leds`, `beeper` | LED-Kette, Animationen, Tonmuster | M3 |
| `protocol`, `ui` | JSON-Zeilen, Ansichten, nur Änderungen neu zeichnen | M4 |

Alles läuft in einer nicht blockierenden Hauptschleife über `millis()`, ohne `delay()`.

## Sicherheit

Kritische Freigaben eines Agents (z. B. `git push origin main`) gehen **nur über einen Sicherheitsschlüssel** am Dock, nie über Drehrad oder Tasten. Die USB-Verbindung ist nicht abgesichert, darum darf kein Event vom Gerät allein reichen. In der Ansicht `critical` sendet die Firmware zusätzlich nur noch ✗ zum Ablehnen. Den Stick erkennt nur der Mac, das Gerät speichert keine Geheimnisse. Details in [docs/SECURITY.md](docs/SECURITY.md), Meldeweg für Lücken in [SECURITY.md](SECURITY.md).

## Entwicklung

Voraussetzung: Python 3.11 oder neuer. PlatformIO kommt in eine lokale `.venv`, installiert nur mit passenden Hashes.

```sh
cd firmware
python3 -m venv .venv
.venv/bin/pip install --require-hashes -r requirements-ci.txt

.venv/bin/pio test -e native     # Logik-Tests auf dem Rechner, ohne Hardware
.venv/bin/pio run -e leitstand   # Firmware bauen (erster Lauf lädt die Toolchain)
.venv/bin/pio run -e leitstand -t upload
.venv/bin/pio device monitor     # Events ansehen
```

Hochladen über die Buchse **USB**, nicht **COM**.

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
│   └── ROADMAP.md      Meilensteine
├── firmware/
│   ├── platformio.ini
│   ├── requirements-ci.txt   PlatformIO mit Hashes
│   ├── src/            main.cpp, config.h, version.h, Module
│   └── test/           Unity-Tests für env:native
├── CHANGELOG.md
├── CLAUDE.md
├── SECURITY.md
└── LICENSE
```

Später dazu: `tools/sim.py` (M4) und `companion/hammerspoon/`.

## Grenzen und Ideen

- Noch nicht auf der Hardware getestet. Die Byte-Folgen für das Display werden in M1 am echten Gerät geprüft.
- Die Display-Schrift kann nur ASCII. Umlaute werden zu `ae`, `oe`, `ue`, `ss`.
- Offene Punkte stehen in [docs/PROTOCOL.md](docs/PROTOCOL.md), [docs/SPEC.md](docs/SPEC.md) und [docs/SECURITY.md](docs/SECURITY.md).

## Entstehung

Entwickelt mit KI-Unterstützung (Claude). Idee, Architektur, Anforderungen, Tests und Betrieb liegen bei uns; jede Änderung ist geprüft und versioniert.

## Lizenz

[MIT](LICENSE), © 2026 Aaron Penalver Höfler und Noah.
