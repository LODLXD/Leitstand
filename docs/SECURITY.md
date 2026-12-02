# Sicherheitskonzept: kritische Freigaben

Hier steht, wie der Leitstand mit **kritischen Freigaben** umgeht, also mit Aktionen eines Agents, die man nicht versehentlich bestätigen darf (z. B. `git push origin main`). Sicherheitslücken meldest du über die [SECURITY.md im Hauptordner](../SECURITY.md).

## Festgelegt

- **Eine kritische Freigabe geht nur über den Sicherheitsschlüssel** (Stick an einer eigenen Buchse am MacBook), nie über Drehrad oder Tasten.
- In der Ansicht `critical` haben Drehen, Kurz- und Langdruck am Rad **keine Wirkung**. Einzige Taste mit Wirkung ist **Abbrechen (`cancel`) zum Ablehnen**.
- **Doppelt abgesichert:** Die Firmware sendet in `critical` nur Events für Abbrechen, keine für Drehrad, ENT, Bestätigen oder andere Tasten. Der Companion ignoriert sie zusätzlich. Fällt eine Seite durch einen Fehler aus, hält die andere.
- Beim Wechsel in `critical` piept die Firmware selbst einmal `long`, damit die Freigabe nicht unbemerkt wartet.
- Die Firmware kann eine Freigabe weder auslösen noch bestätigen. Sie zeigt nur an (Ansicht `critical`, Ton `long`).
- Der Sicherheitsschlüssel ist **nicht** mit dem ESP verbunden. Er steckt direkt am MacBook, ein Dock am Gerät gibt es nicht (DECISIONS.md, 29.11.2026). **Ob der Stick steckt, weiß nur der Mac.**
- Die Firmware speichert **keine Schlüssel und keine Geheimnisse**.
- **Freigaben für Claude Code (seit 02.12.2026):** Bestätigen am Gerät gibt nur unkritische Anfragen frei. Kritische Befehle (Liste `CRITICAL_COMMANDS` in `companion/core/src/assist.rs`, z. B. `git push`, `rm -r`, `sudo`, `ssh`) und alle Werkzeuge von MCP-Servern lassen sich am Gerät nur **ablehnen**. Freigeben geht nur am Mac im Dialog von Claude Code, bis der Sicherheitsschlüssel eingebunden ist. Das Display zeigt dann `! Mac / X`.

## SSH-Freigabe-Fenster

Gibt der Mac per Stick ein zeitlich begrenztes Fenster frei (z. B. SSH auf den Pi), zeigt das Gerät das nur an: rechts im Footer Name und Restzeit (`window`). Die Zeit zählt der Mac, nicht die Firmware.

## Warum

Wer per USB am ESP hängt, kann beliebige Events schicken, und die serielle Verbindung ist nicht abgesichert. Darum darf kein Event vom Gerät für sich allein reichen, um etwas Kritisches freizugeben. Den Schlüssel muss man körperlich berühren, und geprüft wird er auf dem Mac.

## Offen

- Welcher Schlüssel (z. B. FIDO2) und wie der Mac die Berührung prüft
- Wie lange ein SSH-Freigabe-Fenster offen bleibt und wofür es sie gibt
- Welche Aktionen als kritisch gelten: erste Liste in `CRITICAL_COMMANDS`, im Zweifel ergänzen. Wer sie pflegt, ist noch offen
- Was nach Ablehnen mit Abbrechen beim Agent passiert
