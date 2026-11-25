# Roadmap

Ein Meilenstein nach dem anderen. Jeder endet mit einem Commit und einem Häkchen hier. Details und Abnahmekriterien in [FIRMWARE.md](FIRMWARE.md), Abschnitt 11.

## Firmware

- [x] **M0: Gerüst.** Repo-Standard, PlatformIO-Projekt, Pinbelegung in `config.h`, erste Logik-Tests ohne Hardware, CI
- [ ] **M1: Display lebt.** Handshake, quer, löschen, Text in drei Größen, Update. *Abnahme:* `boot`-Bildschirm erscheint, `hello` kommt über USB
  - Code fertig (0.2.0). Am Gerät geprüft (24.11.): Handshake, quer mit Ausrichtung `0`, alle Ansichten werden gezeichnet, `hello` kommt. **Offen:** Boot-Bildschirm beim Einstecken bestätigen, Flackern beim Timer prüfen
- [ ] **M2: Eingaben.** 14 Tasten, Encoder, ENT mit Entprellung und kurz/lang. *Abnahme:* genau ein Event pro Taste und Rastung, im Uhrzeigersinn = +1
  - Tasten, Drehrad und ENT werden gelesen, entprellt und gemeldet (0.4.0). Drehrad am Gerät geprüft (25.11.). **Offen:** die 14 Tasten sind noch nicht verdrahtet und getestet (`Device::eventAllowed`), die Tasten müssen ihn nur benutzen
- [ ] **M3: LEDs und Piepser.** 28 LEDs, Helligkeitsgrenze, `pulse`/`flash`, drei Tonmuster. *Abnahme:* Testmuster läuft, Strom bei Weiß unter 0,4 A
  - Farben, Animationen und Tonmuster fertig und getestet (0.2.0). **Offen:** Testmuster, Strommessung, Piepser aktiv oder passiv
- [ ] **M4: Protokoll und Ansichten.** `state` vollständig, alle Ansichten, nur Änderungen neu zeichnen, `offline` nach 5 s, `tools/sim.py`. *Abnahme:* alle Ansichten per `sim.py`, Timer pro Sekunde flackert nicht
  - Protokoll, alle Ansichten, Neuzeichnen und `offline` fertig und getestet, Vorschau per `tools/preview.sh` (0.2.0). **Offen:** `tools/sim.py`, Abnahme am Gerät
- [ ] **M5: Härtung.** Ungültiges JSON, zu lange Zeilen, unbekannte Felder, Display ab, USB neu. *Abnahme:* kein Absturz, nach Wiedereinstecken `hello`

## Danach

- [ ] Mac-App mit Tauri (`companion/`), Plan und Meilensteine C1 bis C7 in [COMPANION.md](COMPANION.md)
  - C1 und C2 fertig (26.11.): Timer am Rad, Projekte, Tasten, Kalender, Ruhezustand. **Offen:** C3 bis C7, vor allem die Agents (C4)
- [x] Neues Tastenlayout (4 Agents, 6 belegbar, 4 unten): Protokoll 2 und Firmware 0.3.0. Am Gerät noch nicht verdrahtet
- [ ] Gehäuse und Verdrahtungsplan
