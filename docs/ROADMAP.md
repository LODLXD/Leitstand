# Roadmap

Ein Meilenstein nach dem anderen. Jeder endet mit einem Commit und einem Häkchen hier. Details und Abnahmekriterien in [FIRMWARE.md](FIRMWARE.md), Abschnitt 11.

## Firmware

- [x] **M0: Gerüst.** Repo-Standard, PlatformIO-Projekt, Pinbelegung in `config.h`, erste Logik-Tests ohne Hardware, CI
- [ ] **M1: Display lebt.** Handshake, quer, löschen, Text in drei Größen, Update. *Abnahme:* `boot`-Bildschirm erscheint, `hello` kommt über USB
- [ ] **M2: Eingaben.** 10 Tasten, Encoder, ENT mit Entprellung und kurz/lang. *Abnahme:* genau ein Event pro Taste und Rastung, im Uhrzeigersinn = +1
- [ ] **M3: LEDs und Piepser.** 24 LEDs, Helligkeitsgrenze, `pulse`/`flash`, drei Tonmuster. *Abnahme:* Testmuster läuft, Strom bei Weiß unter 0,4 A
- [ ] **M4: Protokoll und Ansichten.** `state` vollständig, alle Ansichten, nur Änderungen neu zeichnen, `offline` nach 5 s, `tools/sim.py`. *Abnahme:* alle Ansichten per `sim.py`, Timer pro Sekunde flackert nicht
- [ ] **M5: Härtung.** Ungültiges JSON, zu lange Zeilen, unbekannte Felder, Display ab, USB neu. *Abnahme:* kein Absturz, nach Wiedereinstecken `hello`

## Danach

- [ ] Companion in Hammerspoon (`companion/hammerspoon/`) nach FIRMWARE.md, Abschnitt 8
- [ ] Gehäuse und Verdrahtungsplan
