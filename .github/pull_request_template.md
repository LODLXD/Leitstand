## Was und warum

<!-- Kurz: was ändert sich, und welches Problem löst es? -->

Schließt #

## Checkliste

- [ ] `pio test -e native` und `pio run -e leitstand` in `firmware/` laufen durch
- [ ] Kein `delay()` in `loop()`, nichts blockiert
- [ ] Pins nur aus `config.h`, keine verbotenen GPIOs (26 bis 37, 19/20, 43/44, 0/3/45/46)
- [ ] Kein Code aus Marlin oder anderen GPL-Quellen kopiert
- [ ] Protokolländerung: `docs/PROTOCOL.md` angepasst, bei Inkompatibilität `PROTO_VERSION` erhöht
- [ ] Neue Version: `firmware/src/version.h` und `CHANGELOG.md` gleich
- [ ] Meilenstein fertig: Häkchen in `docs/ROADMAP.md`, Entscheidungen in `docs/DECISIONS.md`

## Am Gerät getestet?

<!-- Ja/Nein. Was genau (Display, Tasten, LEDs, Strom)? -->

## Fotos

<!-- Bei sichtbaren Änderungen am Display: vorher und nachher, mit Beispiel-States. -->
