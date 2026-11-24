# Leitstand: Arbeitsanweisungen

Bedienpult für den Mac: ESP32-S3 mit DWIN-Display, Drehrad, 10 Tasten, 24 LEDs, Piepser. Repo gehört Noah (LODLXD), entwickelt von Aaron und Noah.

## Vorher lesen

1. [docs/FIRMWARE.md](docs/FIRMWARE.md): Auftrag, Hardware, Pinbelegung, Display-Befehle, Meilensteine
2. [docs/PROTOCOL.md](docs/PROTOCOL.md): JSON-Zeilen zwischen Gerät und Mac
3. [docs/SPEC.md](docs/SPEC.md), [docs/SECURITY.md](docs/SECURITY.md), [docs/DECISIONS.md](docs/DECISIONS.md), [docs/ROADMAP.md](docs/ROADMAP.md)

## Regeln

- **Das Gerät ist dumm.** Keine Projektlogik, Zeiten oder Menüs in der Firmware. Im Zweifel gehört es auf den Mac.
- **Nichts blockiert.** Kein `delay()` in `loop()`. Animationen, Töne und Wiederholversuche laufen über `millis()`.
- **Pins nur aus `firmware/src/config.h`.** GPIO 26 bis 37 (Flash/PSRAM beim N16R8), 19/20 (USB), 43/44 (UART0), 0/3/45/46 (Boot) nie benutzen.
- **Marlin ist GPL:** nur lesen, nie Code kopieren. Der DWIN-Treiber ist eigener Code.
- Alles außer `main.cpp` ist hardwareunabhängig (ohne `Arduino.h`) und läuft in `env:native`. Hardwarezugriffe nur in `main.cpp`. Entscheidungen des Geräts gehören in `Device` (`device.h`).
- Dateinamen in `src/` dürfen nicht wie Header von Bibliotheken heißen (FastLED hat z. B. `color.h`).
- Nach Änderungen an Ansichten: `tools/preview.sh` laufen lassen und die Bilder in `docs/screenshots/` mit committen.
- Hardware-Fragen nicht raten. Offenes in die passende Datei unter `docs/` schreiben und nachfragen.
- Ein Meilenstein nach dem anderen. Am Ende Häkchen in `docs/ROADMAP.md`.

## Sprache

- Code, Bezeichner, Kommentare: **Englisch**. Kommentare erklären das *Warum*.
- Commits: Conventional Commits auf **Englisch** (`feat: …`, `fix: …`, `docs: …`).
- README, `docs/`, Vorlagen, SECURITY.md: **Deutsch**, ohne Gedankenstriche.

## Befehle (in `firmware/`)

```sh
python3 -m venv .venv && .venv/bin/pip install --require-hashes -r requirements-ci.txt
.venv/bin/pio test -e native     # Logik-Tests auf dem Rechner, ohne Hardware
../tools/preview.sh              # Vorschau aller Ansichten nach docs/screenshots/
.venv/bin/pio run -e leitstand   # Firmware bauen
.venv/bin/pio run -e leitstand -t upload && .venv/bin/pio device monitor
```

Hochladen über die Buchse **USB** (nicht COM). **Unser Board** hat einen Flash-Chip, den der Standard-Bootloader ablehnt: dafür `-e leitstand-xmc-a` statt `-e leitstand` (docs/DECISIONS.md, 24.11.2026). Display an GPIO 8/9, nicht an die mit TX/RX beschrifteten Pins.

## Versionen und Releases

- Version an zwei Stellen gleich: `firmware/src/version.h` (`FW_VERSION`) und oberster Eintrag in `CHANGELOG.md`.
- Nach grüner CI auf `main` legt `.github/workflows/release.yml` Tag und Release an. Nie von Hand taggen.
- Plattform und Bibliotheken in `platformio.ini` sind exakt gepinnt und werden von Hand aktualisiert (Renovate kennt PlatformIO nicht).

## Git

- Identität im Repo: `Guppy997` / `193275228+Guppy997@users.noreply.github.com`. Nie Klarname oder private Mail.
- Änderungen per Branch und PR, nie direkt auf `main`, nie force-pushen. Sichtbarkeit nie selbst ändern.
