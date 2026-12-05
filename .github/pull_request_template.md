## Was und warum

<!-- Kurz: was ändert sich, und welches Problem löst es? -->

Schließt #

## Checkliste

Nur die Abschnitte abhaken, die der PR berührt, die anderen löschen.

**Firmware** (`firmware/`)

- [ ] `pio test -e native` und `pio run -e leitstand` laufen durch
- [ ] Kein `delay()` in `loop()`, nichts blockiert
- [ ] Pins nur aus `config.h`, keine verbotenen GPIOs (26 bis 37, 19/20, 43/44, 0/3/45/46)
- [ ] Kein Code aus Marlin oder anderen GPL-Quellen kopiert
- [ ] Neue Version: `firmware/src/version.h` und `CHANGELOG.md` gleich

**Mac-App** (`companion/`)

- [ ] `cargo test -p leitstand-core --locked`, `cargo clippy --workspace --all-targets --locked -- -D warnings` und `npm run build` laufen durch
- [ ] Entscheidungen in `companion/core` mit Tests, `src-tauri` führt nur aus
- [ ] Änderung oben unter „Unveröffentlicht“ in `companion/CHANGELOG.md`
- [ ] Ansicht geändert: `scripts/screenshots.sh` gelaufen, Bilder in `docs/screenshots/` dabei

**VS-Code-Erweiterung** (`vscode/`)

- [ ] `npm run build` läuft durch, neue Aktionen in `vscode/README.md`

**Alle**

- [ ] Protokolländerung: `docs/PROTOCOL.md` angepasst, bei Inkompatibilität `PROTO_VERSION` erhöht
- [ ] Sicherheit berührt (Kopplung, Freigaben, SSH): `docs/SECURITY.md` angepasst
- [ ] Meilenstein fertig: Häkchen in `docs/ROADMAP.md`, Entscheidungen in `docs/DECISIONS.md`
- [ ] Nur erfundene Demo-Daten in Screenshots, Tests und Doku

## Prüfung

<!-- Hat A4 den Branch geprüft? Funde und was daraus wurde. -->

## Am Gerät getestet?

<!-- Ja/Nein. Was genau (Display, Tasten, LEDs, Strom, Verbindung zum Mac)? -->

## Bilder

<!-- Bei sichtbaren Änderungen am Display oder in der App: vorher und nachher, mit Beispieldaten. -->
