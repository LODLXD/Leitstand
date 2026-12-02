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
- **Freigaben für Claude Code (seit 02.12.2026):** Solange das Gerät seine Tasten nicht signiert, gibt es allein nur frei, was **nichts ändert und nichts ausführt**. Alles andere ist kritisch und lässt sich am Gerät nur **ablehnen**. Freigeben geht dann nur am Mac im Dialog von Claude Code. Das Display zeigt `! Mac / X`. Die Regeln stehen in `companion/core/src/approval.rs`:
  - **Lesen** (Read, Grep, Glob, LS) nur innerhalb des Projektordners und ohne Namen mit Punkt am Anfang (`.git`, `.env`, `.ssh`, `.claude` …).
  - **Befehle** nur einzeln und aus einer festen Liste von Befehlen, die nur lesen: `git status/diff/log/show`, `ls`, `cat`, `head`, `tail`, `wc`, `pwd`. Verkettungen (`;`, `&&`, `|`), Umleitungen (`>`), Ersetzungen (`$( )`, Backticks), Variablen, Pfade außerhalb des Projekts und Optionen, die andere Programme starten oder Dateien schreiben (z. B. `--output`, `--ext-diff`), gehen an den Mac.
  - **Dateien ändern, `git add/commit`, Tests und Builds** gehen an den Mac. Eine Änderung läuft später als Code, in einem Test oder einem Commit-Hook, ohne dass sie jemand am Mac bestätigt hätte.
  - Werkzeuge von MCP-Servern, Webzugriff (WebFetch, WebSearch) und alle unbekannten Werkzeuge gehen an den Mac.
  - Läuft eine Sitzung im Home-Ordner oder höher, gibt das Gerät gar nichts frei, weil dann „das Projekt“ der ganze Home-Ordner wäre.
  - Grenze: Geprüft wird nur der Text der Anfrage. Symbolische Links im Projekt werden nicht verfolgt.
  - **Geplant:** Gerät und Mac werden gekoppelt, das Gerät signiert jeden Tastendruck (Schlüssel im ESP32-S3, Zähler gegen Wiederholung). Dann gibt das Gerät auch Ändern, Committen, Tests und Builds frei. Die schweren Aktionen (`git push`, Merges, `sudo`, `ssh`, Dateien außerhalb des Projekts) brauchen zusätzlich den YubiKey.

## SSH-Freigabe-Fenster

Gibt der Mac per Stick ein zeitlich begrenztes Fenster frei (z. B. SSH auf den Pi), zeigt das Gerät das nur an: rechts im Footer Name und Restzeit (`window`). Die Zeit zählt der Mac, nicht die Firmware.

## Warum

Wer per USB am ESP hängt, kann beliebige Events schicken, und die serielle Verbindung ist nicht abgesichert. Darum darf kein Event vom Gerät für sich allein reichen, um etwas Kritisches freizugeben. Den Schlüssel muss man körperlich berühren, und geprüft wird er auf dem Mac.

## Offen

- Welcher Schlüssel (z. B. FIDO2) und wie der Mac die Berührung prüft
- Wie lange ein SSH-Freigabe-Fenster offen bleibt und wofür es sie gibt
- Wer die Liste der harmlosen Befehle in `approval.rs` pflegt. Neue Einträge nur, wenn sie nur lesen
- Kopplung von Gerät und Mac: Bisher speichert die Firmware keine Schlüssel. Mit der Kopplung ändert sich das, die Entscheidung kommt nach DECISIONS.md
- Was nach Ablehnen mit Abbrechen beim Agent passiert
