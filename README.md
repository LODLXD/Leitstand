# Leitstand

[![CI](https://github.com/LODLXD/Leitstand/actions/workflows/ci.yml/badge.svg)](https://github.com/LODLXD/Leitstand/actions/workflows/ci.yml)
![Lizenz MIT](https://img.shields.io/badge/Lizenz-MIT-22C55E)
![ESP32-S3](https://img.shields.io/badge/ESP32--S3-PlatformIO-22C55E)
![Arduino](https://img.shields.io/badge/Framework-Arduino-22C55E)
![Display](https://img.shields.io/badge/Display-DWIN_480%C3%97272-22C55E)
![Mac-App](https://img.shields.io/badge/Mac--App-Tauri_%C2%B7_Rust_%C2%B7_React-22C55E)
![Tests](https://img.shields.io/badge/Tests-91_Firmware_%C2%B7_103_Mac--App-22C55E)

> **In short (English):** A desk control panel for the Mac: an ESP32-S3 with a 4.3" DWIN display, a rotary knob, 14 mechanical keys and 26 LEDs. It shows the current project, its time and the state of up to four AI agents, and sends every key press to the Mac over USB, signed with a key shared at pairing. All logic lives in a small menu bar app (Tauri, Rust core, React UI) that tracks time per project, runs the project keys, shows Claude Code permission requests on the device and keeps everything local. Documentation is in German.

Der Leitstand ist ein Bedienpult für den Schreibtisch, gebaut von Aaron und Noah für uns selbst. Er zeigt, woran gerade gearbeitet wird, wie lange schon und welcher KI-Agent auf eine Antwort wartet. Mit echten Tasten und einem Drehrad wechselt man Projekte, wählt Modelle und gibt Agents frei, ohne das Fenster zu wechseln. Das Gerät ist bewusst dumm: Die Firmware meldet nur Eingaben und zeigt an, was der Mac schickt. Kein WLAN, kein Bluetooth, keine Cloud, nur USB. Auf dem Mac läuft dazu eine kleine App in der Menüleiste: Sie erfasst die Zeit pro Projekt, führt die Projekttasten aus und speichert alles lokal.

![Hauptansicht: links Projekt Kliqtape Branding mit laufender Uhr 1:42:07, heute und Woche, Modell; rechts vier Agents, Agent 2 lila hinterlegt, weil er etwas braucht; unten Hetzner Server braucht etwas und SSH 12 min](docs/screenshots/ansicht-main.png)

| Vorschau | Übersicht | Kritische Freigabe |
|---|---|---|
| ![Projektliste: SQL Datenbank angewählt, Kliqtape Branding läuft weiter](docs/screenshots/ansicht-preview.png) | ![Wochenübersicht mit Balken pro Projekt](docs/screenshots/ansicht-overview.png) | ![Kritische Freigabe mit lila Rahmen: git push origin main](docs/screenshots/ansicht-critical.png) |

<sub>Vorschau aus der Firmware mit erfundenen Beispieldaten (`tools/preview.sh`), Schrift angenähert. Firmware 0.8.0, Mac-App 0.7.0.</sub>

> [!NOTE]
> **Stand Dezember 2026 (Firmware 0.8.0, Mac-App 0.7.0):** Display, Drehrad, alle 14 Tasten und ihre LEDs laufen am echten Gerät. Die Mac-App erfasst Zeiten, steuert Projekte und Agents, zeigt Anfragen von Claude Code am Gerät an und ist mit ihm gekoppelt. Noch nicht angeschlossen sind der LED-Ring und der Piepser, ein Gehäuse fehlt. Siehe [Roadmap](docs/ROADMAP.md).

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

<sub>Screenshots mit erfundenen Demo-Daten (`companion/scripts/screenshots.sh`). Mac-App 0.7.0, gebaut wird sie lokal, eine fertige App zum Herunterladen gibt es noch nicht.</sub>

- **Zeiterfassung wie mit einem Buzzer:** Drehrad wählt das Projekt, Drücken startet und stoppt. Gerät, Fenster und Menüleiste zeigen dieselbe Zeit.
- **Kalender** mit Monatsübersicht und Zeitstrahl von 0 bis 24 Uhr, Einträge nachtragen und korrigieren.
- **Statistik** für Woche, Monat, Jahr, gesamt oder einen eigenen Zeitraum: Anteile pro Projekt als Ring und Rangliste, Verlauf pro Tag oder Monat. Archivierte Projekte zählen mit.
- **Projekttasten P1 bis P6:** ein Druck wechselt das Projekt und holt seine Fenster nach vorn, egal aus welcher App. Lang drücken macht das vordere Fenster zum Projekt oder beendet es, auf Wunsch samt Programmen.
- **Agents A1 bis A4 je Projekt:** lang drücken gibt einem Agent das vordere Fenster, etwa eine Claude-Sitzung in VS Code (auch einen Tab), kurz drücken holt es zurück. A4 startet eine Prüfung des Branches mit Gemini. Die Modell-Taste öffnet kurz einen neuen Chat mit Claude, lang ein leeres VS-Code-Fenster.
- **VS-Code-Erweiterung** ([vscode/](vscode/)): wählt Tabs von Claude und Gemini, Bestätigen und Abbrechen wirken im Fenster. Hooks für Claude Code melden, ob ein Agent arbeitet, etwas braucht oder fertig ist.
- **Freigaben am Gerät:** Fragt Claude Code nach einer Erlaubnis, zeigt das Gerät sie an. Abbrechen lehnt immer ab. Bestätigen erlaubt nur Alltägliches im Projekt und nur, wenn das Gerät gekoppelt ist. Push, Merges, `sudo`, `ssh` und alles außerhalb des Projekts bleiben am Mac.
- **Kopplung:** Gerät und Mac teilen einen Schlüssel, das Gerät signiert jeden Tastendruck. Gekoppelt wird nur nach Bestätigung am Gerät.
- **SSH-Freigabe:** lang Bestätigen öffnet für 15 oder 30 Minuten den Weg zu GitHub oder zum Pi. Ohne Berührung am YubiKey öffnet sich nichts, die Restzeit steht am Display.
- **Farben für alle Tasten** in der App einstellbar, die LEDs leuchten nur, wo etwas belegt ist.
- **Ehrliche Zeiten:** Schläft der Mac, stoppt der Timer beim Einschlafen und fragt danach. Ein Tag zählt bis 4 Uhr früh. Nach einem Absturz fehlen höchstens 5 Sekunden.
- **Lokal:** eine SQLite-Datei auf dem Mac, kein Konto, keine Cloud, keine Schrift oder Daten aus dem Netz.
- **Zugänglich:** alle Bedienelemente mit Namen für VoiceOver, heller und dunkler Modus.
- **Versionen** in den Einstellungen: installierte App, Firmware des Geräts und der Verlauf beider ([companion/CHANGELOG.md](companion/CHANGELOG.md)).

Aufbau, Bauen und Signieren: [docs/COMPANION.md](docs/COMPANION.md).

## Hardware

| Teil | Details |
|---|---|
| Mikrocontroller | ESP32-S3-DevKitC-1 N16R8 (16 MB Flash, 8 MB PSRAM) |
| Display | DWIN DMT48270C043_04WN aus dem Ender 3 V2, 4,3", 480 × 272, per UART |
| Eingaben | Drehrad mit Drucktaster, 4 Agent-Tasten, 6 Projekttasten, Bestätigen, Abbrechen, Pausieren, Modell |
| LEDs | 26 × WS2812B: 14 unter den Tasten (verdrahtet), 12 im Ring ums Drehrad (noch nicht angeschlossen). Max. 70 % Helligkeit, Strombremse 400 mA |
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
| `main.cpp` | einzige Stelle mit Hardware: USB, UART1, LED-Kette, Piepser, NVS | fertig; USB, Display, Drehrad, Tasten und Tasten-LEDs am Gerät geprüft |
| `device` | was das Gerät selbst entscheidet: `boot`/`offline`, Piepser bei `critical`, Eingabefilter, Kopplung | fertig, getestet |
| `pairing`, `sha256` | Kopplungsschlüssel, HMAC-SHA256 über jedes Event | fertig, mit denselben Testwerten wie die Mac-App |
| `protocol`, `line_reader`, `state` | JSON-Zeilen lesen und schreiben, zu lange Zeilen verwerfen | fertig, getestet |
| `ui` | Ansichten aus Abschnitt 7, nur Änderungen neu zeichnen | fertig, getestet |
| `dwin`, `canvas` | eigener Treiber für den T5UIC1-Befehlssatz | fertig, Byte-Folgen getestet |
| `leds`, `beeper` | LED-Farben und Animationen, Tonmuster | fertig, getestet |
| `color_util`, `text`, `config.h` | RGB565, Umlaute, Pins und Konstanten | fertig, getestet |
| `input` | Tasten, Encoder, Entprellung, kurz/lang | fertig, getestet, Rad und Tasten am Gerät geprüft |

Auf dem Mac entscheidet `engine` (ohne Ein- und Ausgabe, wie die Firmware testbar), was das Gerät zeigt; `controller` verbindet sie mit der Datenbank und den Tasten, prüft die Signaturen und entscheidet über Freigaben (`approval`). Die App selbst schiebt nur Bytes, spricht mit VS Code über einen lokalen Socket und startet Prozesse.

Alles außer `main.cpp` kommt ohne `Arduino.h` aus und läuft in den Tests auf dem Rechner. Die Hauptschleife blockiert nie: Animationen und Töne laufen über `millis()`, und Zeichenbefehle gehen in einen 4-KB-Puffer.

## Sicherheit

- **Gekoppelt:** Gerät und Mac teilen einen Schlüssel. Das Gerät signiert jeden Tastendruck (HMAC-SHA256 mit Zufallszahl pro Verbindung und Zähler), der Mac nimmt dann nichts Unsigniertes mehr an. Der Schlüssel liegt auf dem Mac im Schlüsselbund und im Gerät im NVS, er ist das einzige Geheimnis der Firmware.
- **Freigaben am Gerät** gibt es nur gekoppelt und nur für Alltägliches im Projekt. Kritisches (`git push`, Merges, `sudo`, `ssh`, alles außerhalb des Projekts) geht nur am Mac. In der Ansicht `critical` sendet die Firmware nur Abbrechen zum Ablehnen.
- **SSH** öffnet sich nur mit Berührung am YubiKey, der an einer eigenen Buchse am MacBook steckt, nie über Drehrad oder Tasten allein.

Details und Grenzen in [docs/SECURITY.md](docs/SECURITY.md), Meldeweg für Lücken in [SECURITY.md](SECURITY.md).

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
cargo test -p leitstand-core --locked # Tests für den Kern
npx tauri build --bundles app    # Leitstand.app bauen
scripts/install-local.sh         # bauen, nach /Applications legen, VS-Code-Erweiterung dazu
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

**Firmware:** Die Version steht in `firmware/src/version.h` und oben in [CHANGELOG.md](CHANGELOG.md), beide gleich (die CI prüft das). Nach einem Merge auf `main` und grüner CI legt [release.yml](.github/workflows/release.yml) Tag und GitHub Release an, nie von Hand. Jeder CI-Lauf legt die fertige `firmware.bin` 14 Tage als Artefakt ab.

**Mac-App:** eigene Version (`companion/`, derzeit 0.7.0) mit eigenem [Changelog](companion/CHANGELOG.md). Sie bekommt noch keine Tags und Releases.

| Firmware | Datum | Inhalt |
|---|---|---|
| 0.8.0 | 02.12.2026 | Kopplung mit dem Mac, signierte Events, Protokoll 3 |
| 0.7.0 | 30.11.2026 | Farben der unteren Tasten vom Mac |
| 0.6.0 | 29.11.2026 | LED-Reihenfolge wie verdrahtet, Helligkeit bis 70 % |
| 0.5.0 | 29.11.2026 | Dock für den Sicherheitsschlüssel entfällt, 26 statt 28 LEDs |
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
│   ├── COMPANION.md    Mac-App: Aufbau, Tasten am Mac, VS Code, Bauen
│   ├── SECURITY.md     Kopplung, Freigaben, SSH
│   ├── DECISIONS.md    Entscheidungen
│   ├── ROADMAP.md      Meilensteine
│   ├── DISPLAY-FONT.md eigene Schrift aufs Display bringen
│   └── screenshots/    Vorschau der Ansichten
├── companion/          Mac-App (Tauri), eigener CHANGELOG.md
│   ├── core/           Rust: engine, store, controller, Freigaben, Kopplung, Zeiten (getestet)
│   ├── src-tauri/      Rust: Menüleiste, USB, Schlüsselbund, Brücke zu VS Code
│   ├── src/            React: Heute, Kalender, Statistik, Projekte, Tasten, Einstellungen
│   └── scripts/        Installieren und Screenshots mit Demo-Daten
├── vscode/             VS-Code-Erweiterung: Tabs, Bestätigen und Abbrechen im Fenster
├── firmware/
│   ├── platformio.ini
│   ├── requirements-ci.txt   PlatformIO mit Hashes
│   ├── src/            main.cpp, config.h, version.h, Module
│   └── test/           Unity-Tests für env:native, Vorschau als SVG
├── hardware/
│   └── keycaps/        Tastenkappen: OpenSCAD-Quelle, STL und Druckprojekt (Bambu P1S)
├── tools/
│   ├── preview.sh      Vorschau als PNG (headless Chrome)
│   └── font/           Schriftdatei fürs Display aus einer TTF (JetBrains Mono, OFL)
├── AGENTS.md           Regeln für KI-Agents (Claude Code, Gemini), Rollen A1 bis A4
├── CHANGELOG.md
├── CLAUDE.md           verweist auf AGENTS.md
├── leitstand.code-workspace  VS Code mit je einem Ordner pro Werkzeugkette
├── SECURITY.md
└── LICENSE
```

## Grenzen und Ideen

- Am Gerät getestet sind Display (alle Ansichten), Drehrad, Drucktaster, die 14 Tasten und ihre LEDs. Der LED-Ring und der Piepser sind noch nicht angeschlossen, offen ist u. a., ob der Piepser aktiv oder passiv ist.
- Ein Gehäuse gibt es noch nicht. Ein früher Entwurf passte zu einer älteren Hardware (2"-Display, 10 Tasten) und wird für das 4,3"-Display neu gezeichnet.
- Die Vorschau nähert die Display-Schrift nur an. Die echten Schriften liegen im Display.
- Die Mac-App ist nur lokal signiert. Zum Weitergeben braucht sie eine Developer ID und Notarisierung ([COMPANION.md](docs/COMPANION.md)). Ohne Team-ID von Apple fragt macOS nach jedem Update einmal nach dem Schlüsselbund, die App verbindet trotzdem sofort ([DECISIONS.md](docs/DECISIONS.md), 05.12.2026).
- Leerlauf ohne Ruhezustand erkennt die App noch nicht. Verlauf der Agents und Export als CSV fehlen noch.
- Schwere Aktionen (`git push`, Merges) sollen später mit Gerät **und** YubiKey freigebbar werden.
- Die Display-Schrift kann nur ASCII. Umlaute werden zu `ae`, `oe`, `ue`, `ss`.
- Offene Punkte stehen in [docs/PROTOCOL.md](docs/PROTOCOL.md), [docs/SPEC.md](docs/SPEC.md) und [docs/SECURITY.md](docs/SECURITY.md).

## Entstehung

Entwickelt mit KI-Unterstützung (Claude). Idee, Architektur, Anforderungen, Tests und Betrieb liegen bei uns; jede Änderung ist geprüft und versioniert. Wie wir mit den Agents arbeiten (eigener Branch, Rollen zum Bauen, Erklären und Prüfen, nur ein Mensch merged nach `main`), steht in [AGENTS.md](AGENTS.md).

## Lizenz

[MIT](LICENSE), © 2026 Aaron Penalver Höfler und Noah Penalver Höfler.
