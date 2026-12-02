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
- **Freigaben für Claude Code (seit 02.12.2026):** Fragt Claude Code nach einer Erlaubnis, zeigt das Gerät sie an (`! Mac / X`) und piept. **Abbrechen lehnt ab, Bestätigen gibt nichts frei.** Erlauben geht nur im Dialog von Claude Code am Mac. Grund: Tastendrücke kommen unsigniert über USB und lassen sich fälschen. Jede Regel, welche Anfragen „harmlos genug“ fürs Gerät wären, hatte Lücken (Code in Tests und Commit-Hooks, Git-Einstellungen, symbolische Links).
  - **Geplant:** Gerät und Mac werden gekoppelt, das Gerät signiert jeden Tastendruck (Schlüssel im ESP32-S3, Zähler gegen Wiederholung). Dann gibt das Gerät Ändern, Committen, Tests und Builds im Projekt frei. Die schweren Aktionen (`git push`, Merges, `sudo`, `ssh`, Dateien außerhalb des Projekts) brauchen zusätzlich den YubiKey, Werkzeuge von MCP-Servern und unbekannte Werkzeuge bleiben am Mac.

## SSH-Freigabe-Fenster

Gibt der Mac per Stick ein zeitlich begrenztes Fenster frei (z. B. SSH auf den Pi), zeigt das Gerät das nur an: rechts im Footer Name und Restzeit (`window`). Die Zeit zählt der Mac, nicht die Firmware.

## Warum

Wer per USB am ESP hängt, kann beliebige Events schicken, und die serielle Verbindung ist nicht abgesichert. Darum darf kein Event vom Gerät für sich allein reichen, um etwas Kritisches freizugeben. Den Schlüssel muss man körperlich berühren, und geprüft wird er auf dem Mac.

## Offen

- Welcher Schlüssel (z. B. FIDO2) und wie der Mac die Berührung prüft
- Wie lange ein SSH-Freigabe-Fenster offen bleibt und wofür es sie gibt
- Kopplung von Gerät und Mac: Bisher speichert die Firmware keine Schlüssel. Mit der Kopplung ändert sich das, die Entscheidung kommt nach DECISIONS.md
- Was nach Ablehnen mit Abbrechen beim Agent passiert
