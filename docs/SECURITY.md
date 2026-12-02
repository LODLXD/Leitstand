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
- **Freigaben für Claude Code (seit 02.12.2026):** Das Gerät gibt nur frei, was ausdrücklich als harmlos gilt. Alles andere ist kritisch und lässt sich am Gerät nur **ablehnen**. Freigeben geht dann nur am Mac im Dialog von Claude Code, bis der Sicherheitsschlüssel eingebunden ist. Das Display zeigt `! Mac / X`. Die Regeln stehen in `companion/core/src/approval.rs`:
  - **Lesen** (Read, Grep, Glob, LS) und **Dateien ändern** (Edit, Write, MultiEdit, NotebookEdit) nur innerhalb des Projektordners.
  - Nie am Gerät: Namen mit Punkt am Anfang (`.git`, `.github`, `.claude`, `.vscode`, `.env`, `.ssh` …), die Agent-Regeln (`AGENTS.md`, `CLAUDE.md`) und Dateien, die bestimmen, welcher Code beim Bauen und Testen läuft (`package.json`, `package-lock.json`, `Cargo.toml`, `Cargo.lock`, `build.rs`, `platformio.ini`, `Makefile`).
  - **Befehle** nur einzeln und aus einer festen Liste von Befehlen, die keinen Projektcode ausführen: `git status/diff/log/show/add/commit`, `ls`, `cat`, `head`, `tail`, `wc`, `pwd`. **Tests und Builds** (`npm test`, `cargo test`, `pio test` …) gehen an den Mac, weil sie Code ausführen, den der Agent gerade geändert haben kann. Zurück aufs Gerät kommen sie erst mit einer zweiten Bestätigung am Mac (Touch ID oder Sicherheitsschlüssel). Verkettungen (`;`, `&&`, `|`), Umleitungen (`>`), Ersetzungen (`$( )`, Backticks), Variablen, Pfade außerhalb des Projekts und Optionen, die andere Programme starten oder Dateien schreiben (z. B. `--output`, `--ext-diff`), gehen an den Mac.
  - Werkzeuge von MCP-Servern, Webzugriff (WebFetch, WebSearch) und alle unbekannten Werkzeuge gehen an den Mac.
  - Läuft eine Sitzung im Home-Ordner oder höher, gibt das Gerät gar nichts frei, weil dann „das Projekt“ der ganze Home-Ordner wäre.
  - Grenze: Geprüft wird nur der Text der Anfrage. Symbolische Links im Projekt werden nicht verfolgt.

## SSH-Freigabe-Fenster

Gibt der Mac per Stick ein zeitlich begrenztes Fenster frei (z. B. SSH auf den Pi), zeigt das Gerät das nur an: rechts im Footer Name und Restzeit (`window`). Die Zeit zählt der Mac, nicht die Firmware.

## Warum

Wer per USB am ESP hängt, kann beliebige Events schicken, und die serielle Verbindung ist nicht abgesichert. Darum darf kein Event vom Gerät für sich allein reichen, um etwas Kritisches freizugeben. Den Schlüssel muss man körperlich berühren, und geprüft wird er auf dem Mac.

## Offen

- Welcher Schlüssel (z. B. FIDO2) und wie der Mac die Berührung prüft
- Wie lange ein SSH-Freigabe-Fenster offen bleibt und wofür es sie gibt
- Wer die Liste der harmlosen Befehle in `approval.rs` pflegt. Neue Einträge nur, wenn sie nichts außerhalb des Projekts erreichen
- Was nach Ablehnen mit Abbrechen beim Agent passiert
