# Leitstand: Anweisungen für KI-Agents

Bedienpult für den Mac: ESP32-S3 mit DWIN-Display, Drehrad, 14 Tasten, 26 LEDs, Piepser, dazu eine Mac-App (`companion/`) und eine VS-Code-Erweiterung (`vscode/`). Repo gehört Noah (LODLXD), entwickelt von Aaron und Noah.

Diese Datei gilt für alle Agents (Claude Code, Gemini in Antigravity und andere). `CLAUDE.md` verweist nur hierher.

## Vorher lesen

1. [docs/FIRMWARE.md](docs/FIRMWARE.md): Auftrag, Hardware, Pinbelegung, Display-Befehle, Meilensteine
2. [docs/PROTOCOL.md](docs/PROTOCOL.md): JSON-Zeilen zwischen Gerät und Mac
3. [docs/COMPANION.md](docs/COMPANION.md): Mac-App, Tasten am Mac, VS Code
4. [docs/SPEC.md](docs/SPEC.md), [docs/SECURITY.md](docs/SECURITY.md), [docs/DECISIONS.md](docs/DECISIONS.md), [docs/ROADMAP.md](docs/ROADMAP.md)

## So arbeiten wir mit Agents

- **Nur auf einem Branch.** Nie direkt auf `main`. Nach `main` kommt nur, was ein Mensch im Diff gesehen und verstanden hat, per PR.
- **Erst erklären, dann ändern.** Betrifft eine Aufgabe drei oder mehr Dateien: zuerst den Plan in wenigen Sätzen beschreiben und auf Zustimmung warten.
- **Kleine Schritte.** Lieber mehrere kleine Änderungen, die man einzeln versteht, als eine große.
- **Committen, pushen und PRs nur auf ausdrücklichen Wunsch.** Sonst legt der Agent die Änderung an, und der Mensch committet selbst.
- **Erklären, nicht nur machen.** Zu jeder Änderung kurz sagen, was sie tut und warum. Fachbegriffe beim ersten Mal erklären.
- **Nichts raten.** Bei Unklarheit fragen. Hardware-Fragen gehören in die passende Datei unter `docs/`.

## Rollen der Agent-Tasten

Jedes Projekt hat am Leitstand die Tasten A1 bis A4. Die Rollen helfen, den Überblick zu behalten:

| Taste | Rolle | Darf ändern? |
|---|---|---|
| A1 | **Bauen:** die eigentliche Aufgabe, auf einem eigenen Branch | ja |
| A2 | **Verstehen:** Fragen zum Code und zum Diff beantworten | nein, nur lesen und erklären |
| A3 | **Nebenbei:** Tests, Doku, Kleinkram, damit A1 bei seiner Aufgabe bleibt | ja, nur in seinem Auftrag |
| A4 | **Prüfen:** Gemini in Antigravity prüft den Branch gegen `main` | nein, nur Funde melden |

Wer als A2 oder A4 arbeitet, ändert keine Dateien. Prüfer melden nur echte Probleme (Fehler, Sicherheit, fehlende Tests, Verstöße gegen diese Datei) mit Datei und Zeile, keine Stilfragen.

## Regeln für den Code

- **Das Gerät ist dumm.** Keine Projektlogik, Zeiten oder Menüs in der Firmware. Im Zweifel gehört es auf den Mac.
- **Nichts blockiert.** Kein `delay()` in `loop()`. Animationen, Töne und Wiederholversuche laufen über `millis()`.
- **Pins nur aus `firmware/src/config.h`.** GPIO 26 bis 37 (Flash/PSRAM beim N16R8), 19/20 (USB), 43/44 (UART0), 0/3/45/46 (Boot) nie benutzen.
- **Marlin ist GPL:** nur lesen, nie Code kopieren. Der DWIN-Treiber ist eigener Code.
- Alles außer `main.cpp` ist hardwareunabhängig (ohne `Arduino.h`) und läuft in `env:native`. Hardwarezugriffe nur in `main.cpp`. Entscheidungen des Geräts gehören in `Device` (`device.h`).
- Dateinamen in `src/` dürfen nicht wie Header von Bibliotheken heißen (FastLED hat z. B. `color.h`).
- Mac-App: Entscheidungen in `companion/core` (testbar, ohne Fenster und Gerät), `src-tauri` führt nur aus.
- Nach Änderungen an Ansichten: `tools/preview.sh` laufen lassen und die Bilder in `docs/screenshots/` mit committen.
- Ein Meilenstein nach dem anderen. Am Ende Häkchen in `docs/ROADMAP.md`.

## Sprache

- Code, Bezeichner, Kommentare: **Englisch**. Kommentare erklären das *Warum*.
- Commits: Conventional Commits auf **Englisch** (`feat: …`, `fix: …`, `docs: …`).
- README, `docs/`, Vorlagen, SECURITY.md, diese Datei: **Deutsch**, ohne Gedankenstriche.

## Befehle

Firmware (in `firmware/`):

```sh
python3 -m venv .venv && .venv/bin/pip install --require-hashes -r requirements-ci.txt
.venv/bin/pio test -e native     # Logik-Tests auf dem Rechner, ohne Hardware
../tools/preview.sh              # Vorschau aller Ansichten nach docs/screenshots/
.venv/bin/pio run -e leitstand   # Firmware bauen
.venv/bin/pio run -e leitstand -t upload && .venv/bin/pio device monitor
```

Hochladen über die Buchse **USB** (nicht COM). **Unser Board** hat einen Flash-Chip, den der Standard-Bootloader ablehnt: dafür `-e leitstand-xmc-a` statt `-e leitstand` (docs/DECISIONS.md, 24.11.2026). Display an GPIO 8/9, nicht an die mit TX/RX beschrifteten Pins.

Mac-App (in `companion/`), so prüft auch die CI:

```sh
cargo test -p leitstand-core --locked
cargo clippy --workspace --all-targets --locked -- -D warnings
npm ci && npm run build
./scripts/install-local.sh       # bauen und nach /Applications installieren
```

VS-Code-Erweiterung (in `vscode/`): `npm ci && npm run build`. Der Rust-Code ist bewusst breiter formatiert, als `cargo fmt` es will. Nicht umformatieren, die CI prüft das nicht.

## Versionen und Releases

- Firmware-Version an zwei Stellen gleich: `firmware/src/version.h` (`FW_VERSION`) und oberster Eintrag in `CHANGELOG.md`.
- Nach grüner CI auf `main` legt `.github/workflows/release.yml` Tag und Release an. Nie von Hand taggen.
- Plattform und Bibliotheken in `platformio.ini` sind exakt gepinnt und werden von Hand aktualisiert (Renovate kennt PlatformIO nicht).

## Git

- Identität im Repo: `Guppy997` / `193275228+Guppy997@users.noreply.github.com`. Nie Klarname oder private Mail.
- Änderungen per Branch und PR, nie direkt auf `main`, nie force-pushen. Sichtbarkeit nie selbst ändern.
