# Sicherheitskonzept: kritische Freigaben

Hier steht, wie der Leitstand mit **kritischen Freigaben** umgeht, also mit Aktionen eines Agents, die man nicht versehentlich bestätigen darf (z. B. `git push origin main`). Sicherheitslücken meldest du über die [SECURITY.md im Hauptordner](../SECURITY.md).

## Festgelegt

- **Eine kritische Freigabe geht nur über den Sicherheitsschlüssel** (Stick am Dock), nie über Drehrad oder Tasten.
- In der Ansicht `critical` haben Drehen, Kurz- und Langdruck am Rad **keine Wirkung**. Einzige Taste mit Wirkung ist **Abbrechen (`cancel`) zum Ablehnen**.
- **Doppelt abgesichert:** Die Firmware sendet in `critical` nur Events für Abbrechen, keine für Drehrad, ENT, Bestätigen oder andere Tasten. Der Companion ignoriert sie zusätzlich. Fällt eine Seite durch einen Fehler aus, hält die andere.
- Beim Wechsel in `critical` piept die Firmware selbst einmal `long`, damit die Freigabe nicht unbemerkt wartet.
- Die Firmware kann eine Freigabe weder auslösen noch bestätigen. Sie zeigt nur an (Ansicht `critical`, Dock-LEDs `touch` = lila pulsierend, Ton `long`).
- Der Sicherheitsschlüssel ist **nicht** mit dem ESP verbunden. Er steckt im Dock, die Firmware steuert dort nur die beiden LEDs. **Ob der Stick steckt, weiß nur der Mac**, er schickt es über `dock`.
- Die Firmware speichert **keine Schlüssel und keine Geheimnisse**.

## SSH-Freigabe-Fenster

Gibt der Mac per Stick ein zeitlich begrenztes Fenster frei (z. B. SSH auf den Pi), zeigt das Gerät das nur an: Dock-LEDs türkis (`dock:"window"`) und rechts im Footer Name und Restzeit (`window`). Die Zeit zählt der Mac, nicht die Firmware.

## Warum

Wer per USB am ESP hängt, kann beliebige Events schicken, und die serielle Verbindung ist nicht abgesichert. Darum darf kein Event vom Gerät für sich allein reichen, um etwas Kritisches freizugeben. Den Schlüssel muss man körperlich berühren, und geprüft wird er auf dem Mac.

## Offen

- Welcher Schlüssel (z. B. FIDO2) und wie der Mac die Berührung prüft
- Wie lange ein SSH-Freigabe-Fenster offen bleibt und wofür es sie gibt
- Welche Aktionen als kritisch gelten und wer diese Liste pflegt
- Was nach Ablehnen mit Abbrechen beim Agent passiert
