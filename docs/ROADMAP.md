# Roadmap

Ein Meilenstein nach dem anderen. Jeder endet mit einem Commit und einem Häkchen hier. Details und Abnahmekriterien in [FIRMWARE.md](FIRMWARE.md), Abschnitt 11.

## Firmware

- [x] **M0: Gerüst.** Repo-Standard, PlatformIO-Projekt, Pinbelegung in `config.h`, erste Logik-Tests ohne Hardware, CI
- [ ] **M1: Display lebt.** Handshake, quer, löschen, Text in drei Größen, Update. *Abnahme:* `boot`-Bildschirm erscheint, `hello` kommt über USB
  - Code fertig (0.2.0). Am Gerät geprüft (24.11.): Handshake, quer mit Ausrichtung `0`, alle Ansichten werden gezeichnet, `hello` kommt. **Offen:** Boot-Bildschirm beim Einstecken bestätigen, Flackern beim Timer prüfen
- [x] **M2: Eingaben.** 14 Tasten, Encoder, ENT mit Entprellung und kurz/lang. *Abnahme:* genau ein Event pro Taste und Rastung, im Uhrzeigersinn = +1
  - Tasten, Drehrad und ENT werden gelesen, entprellt und gemeldet (0.4.0). Am Gerät abgenommen: Drehrad am 25.11., alle 14 Tasten am 26.11. (je einmal kurz und lang, jeweils genau ein Event)
- [ ] **M3: LEDs und Piepser.** 26 LEDs, Helligkeitsgrenze, `pulse`/`flash`, drei Tonmuster. 14 Tasten-LEDs am 29.11. verdrahtet, Zuordnung geprüft, Helligkeit 70 % festgelegt; offen: Ring, Piepser. *Abnahme:* Testmuster läuft, Strom bei Weiß unter 0,4 A
  - Farben, Animationen und Tonmuster fertig und getestet (0.2.0). **Offen:** Testmuster, Strommessung, Piepser aktiv oder passiv
- [ ] **M4: Protokoll und Ansichten.** `state` vollständig, alle Ansichten, nur Änderungen neu zeichnen, `offline` nach 5 s, `tools/sim.py`. *Abnahme:* alle Ansichten per `sim.py`, Timer pro Sekunde flackert nicht
  - Protokoll, alle Ansichten, Neuzeichnen und `offline` fertig und getestet, Vorschau per `tools/preview.sh` (0.2.0). **Offen:** `tools/sim.py`, Abnahme am Gerät
- [ ] **M5: Härtung.** Ungültiges JSON, zu lange Zeilen, unbekannte Felder, Display ab, USB neu. *Abnahme:* kein Absturz, nach Wiedereinstecken `hello`

## Danach

- [ ] Mac-App mit Tauri (`companion/`), Plan und Meilensteine C1 bis C7 in [COMPANION.md](COMPANION.md)
  - C1 und C2 fertig (26.11.): Timer am Rad, Projekte, Tasten, Kalender, Ruhezustand. Seitdem große Teile von C4 (Agents, VS Code) und C7 (Kopplung, SSH-Freigabe), Stand in COMPANION.md. **Offen:** Leerlauf (C3), Verlauf der Agents, Export, OpenProject, schwere Freigaben mit YubiKey
- [x] Kopplung mit dem Mac und signierte Tastendrücke: Firmware 0.8.0, Protokoll 3, Mac-App 0.4.0 (02.12.). **Offen:** YubiKey für die schweren Freigaben, Schlüssel in die eFuse
- [x] Neues Tastenlayout (4 Agents, 6 belegbar, 4 unten): Protokoll 2 und Firmware 0.3.0. Am Gerät verdrahtet und geprüft (26.11.)
- [ ] Gehäuse und Verdrahtungsplan
  - Tasten verdrahtet, Plan in [FIRMWARE.md](FIRMWARE.md), Abschnitt 3. **Offen:** LEDs, Gehäuse für das 4,3"-Display
