# Sicherheitskonzept: kritische Freigaben

Hier steht, wie der Leitstand mit **kritischen Freigaben** umgeht, also mit Aktionen eines Agents, die man nicht versehentlich bestätigen darf (z. B. `git push origin main`). Sicherheitslücken meldest du über die [SECURITY.md im Hauptordner](../SECURITY.md).

## Festgelegt

- **Eine kritische Freigabe geht nur über den Sicherheitsschlüssel** (Stick an einer eigenen Buchse am MacBook), nie über Drehrad oder Tasten.
- In der Ansicht `critical` haben Drehen, Kurz- und Langdruck am Rad **keine Wirkung**. Einzige Taste mit Wirkung ist **Abbrechen (`cancel`) zum Ablehnen**.
- **Doppelt abgesichert:** Die Firmware sendet in `critical` nur Events für Abbrechen, keine für Drehrad, ENT, Bestätigen oder andere Tasten. Der Companion ignoriert sie zusätzlich. Fällt eine Seite durch einen Fehler aus, hält die andere.
- Beim Wechsel in `critical` piept die Firmware selbst einmal `long`, damit die Freigabe nicht unbemerkt wartet.
- Die Firmware kann eine Freigabe weder auslösen noch bestätigen. Sie zeigt nur an (Ansicht `critical`, Ton `long`).
- Der Sicherheitsschlüssel ist **nicht** mit dem ESP verbunden. Er steckt direkt am MacBook, ein Dock am Gerät gibt es nicht (DECISIONS.md, 29.11.2026). **Ob der Stick steckt, weiß nur der Mac.**
- Die Firmware speichert **genau ein Geheimnis: den Kopplungsschlüssel** (seit Firmware 0.8.0, DECISIONS.md vom 02.12.2026). Sonst keine Schlüssel und keine Daten.

## Kopplung und signierte Tastendrücke (seit 02.12.2026)

Tastendrücke kommen über USB, und jedes Gerät an der Leitung könnte sich als Leitstand ausgeben. Darum werden Gerät und Mac gekoppelt, und das Gerät signiert jeden Tastendruck.

- **Koppeln:** In der Mac-App unter Einstellungen „Leitstand koppeln“. Der Mac erzeugt einen zufälligen Schlüssel (32 Byte) und schickt ihn ans Gerät (`pair`). Das Gerät übernimmt ihn **nur, wenn Bestätigen und Abbrechen 3 Sekunden gleichzeitig gehalten werden**. Beide zeigen dabei denselben sechsstelligen Code zum Vergleichen. Ohne Bestätigung verfällt die Anfrage nach einer Minute. Das Gerät bestätigt mit einem `paired`, das schon mit dem neuen Schlüssel signiert ist.
- **Ablage:** Auf dem Mac im **Schlüsselbund** (Dienst `io.github.lodlxd.leitstand`), nie in Datenbank, Log oder Einstellungen. Auf dem ESP32-S3 im NVS (überschreibbar). Neu koppeln ersetzt den Schlüssel auf beiden Seiten. Später soll er in die eFuse des ESP32-S3 (nicht auslesbar, aber endgültig), erst nach ausdrücklicher Entscheidung.
- **Signieren:** Bei jeder Verbindung schickt der Mac eine neue Zufallszahl (`session`, 16 Byte). Das Gerät hängt an jedes Event einen Zähler und eine Signatur: HMAC-SHA256 mit dem Schlüssel über die Zufallszahl und die Zeile bis zum Zähler, gekürzt auf 16 Byte (PROTOCOL.md).
- **Prüfen:** Hat der Mac einen Schlüssel, nimmt er **nur noch gültig signierte Events** an, mit steigendem Zähler. Unsignierte, falsch signierte und wiederholte Events (auch Drehrad und Projekttasten) ignoriert er und zeigt „Ungueltige Taste ignoriert“. Eine aufgezeichnete Zeile ist mit der nächsten Verbindung wertlos.
- **Ohne Kopplung** werden Events ungeprüft angenommen wie bisher, aber das Gerät gibt **nichts** frei.
- **Beim Start der App** gilt das auch, bis der Schlüssel aus dem Schlüsselbund gelesen ist. Nach einem Update fragt macOS dafür erst nach dem Mac-Passwort, die App wartet darauf nicht (DECISIONS.md, 2026-12-05).
- **Grenzen:** Ein fremdes Gerät kann die Verbindung stören (eigenes `hello`, dann sind die Tasten des echten Geräts ungültig), aber nichts auslösen. Wer den Schlüssel aus dem Flash des ESP ausliest (Gerät in der Hand) oder Schadsoftware auf dem Mac hat, kann signieren. Gegen Letzteres hilft auch der Dialog von VS Code nicht.

## Freigaben für Claude Code

Fragt Claude Code nach einer Erlaubnis, zeigt das Gerät sie an und piept. **Abbrechen lehnt immer ab.** Bestätigen erlaubt nur, wenn das Gerät gekoppelt ist und die Anfrage zum Alltag im Projekt gehört (`OK? / X` am Display). Alles andere ist kritisch (`! Mac / X`): Bestätigen zeigt dann „Freigeben nur am Mac“, erlauben geht nur im Dialog von Claude Code. Die Regeln stehen in `companion/core/src/approval.rs`:

- **Am Gerät (gekoppelt):** Dateien lesen und ändern (Read, Grep, Glob, LS, Edit, Write, MultiEdit, NotebookEdit) innerhalb des Projektordners. Befehle einzeln aus einer festen Liste: `git status/diff/log/show/add/commit`, `npm test`, `npm run build/lint/test`, `cargo test/build/check/clippy`, `pio test/run`, `tools/preview.sh`, `ls`, `cat`, `head`, `tail`, `wc`, `pwd`.
- **Nur am Mac:** alles außerhalb des Projekts, Namen mit Punkt am Anfang (`.git`, `.github`, `.claude`, `.vscode`, `.env`, `.ssh` …), die Agent-Regeln (`AGENTS.md`, `CLAUDE.md`), alle anderen Befehle (`git push`, `gh pr merge`, `rm`, `sudo`, `ssh`, `curl` …), Verkettungen (`;`, `&&`, `|`), Umleitungen (`>`), Ersetzungen (`$( )`, Backticks), Variablen und Optionen, die andere Programme starten oder Dateien schreiben (z. B. `--config`, `--output`, `--script-shell`). Dazu Werkzeuge von MCP-Servern, Webzugriff und unbekannte Werkzeuge.
- Läuft eine Sitzung im Home-Ordner oder höher, gibt das Gerät gar nichts frei.
- Geprüft wird nur der Text der Anfrage, symbolische Links im Projekt werden nicht verfolgt. Wer am Gerät bestätigt, sieht nur eine Zeile: Was man nicht versteht, gibt man am Mac frei.
- **Als Nächstes:** Die schweren Aktionen (`git push`, Merges, `sudo`, `ssh`) sollen mit Gerät **und** YubiKey freigebbar werden.

## SSH-Freigabe-Fenster (seit App 0.5.0)

SSH-Schlüssel auf einem YubiKey verlangen für jede Verbindung eine Berührung. Ein Freigabe-Fenster spart das für 15 oder 30 Minuten: Pro Ziel (GitHub, Pi) wird einmal berührt, danach laufen alle Verbindungen dorthin ohne Berührung durch eine offene Verbindung (OpenSSH `ControlMaster`).

- **Öffnen:** Bestätigen lang drücken, mit dem Rad Dauer und Ziel wählen, Bestätigen kurz. Die App ruft dann das Skript `freigabe` auf dem Mac auf. **Ohne Berührung am Stick öffnet sich nichts.** Ein Tastendruck am Gerät reicht also nie, auch kein gefälschter über USB.
- **Schließen:** X in dieser Ansicht schließt sofort alle Fenster. Sonst schließen sie sich nach Ablauf und sobald der Mac aus dem Ruhezustand aufwacht.
- **Anzeige:** Solange ein Fenster offen ist, steht rechts im Footer Ziel und Restzeit in Türkis (`window`). Die Zeit zählt der Mac, nicht die Firmware. Die App liest sie jede Sekunde aus `~/.config/stick/freigabe.json`, so erscheint auch ein Fenster, das im Terminal geöffnet wurde.
- **Grenze:** Während ein Fenster offen ist, kann jedes Programm unter dem eigenen Benutzer die offene Verbindung ohne Berührung mitbenutzen. Darum nur kurz und nur für die Ziele, die man gerade braucht.
- Das Skript `freigabe` gehört nicht zu diesem Repo, sondern zum YubiKey-Setup auf dem Mac. Fehlt es, meldet das Gerät „freigabe fehlt“.

## Warum

Wer per USB am ESP hängt, kann beliebige Events schicken, und die serielle Verbindung ist nicht abgesichert. Darum darf kein Event vom Gerät für sich allein reichen, um etwas Kritisches freizugeben. Den Schlüssel muss man körperlich berühren, und geprüft wird er auf dem Mac.

## Offen

- Ob die grüne Taste pulsiert, solange ein Freigabe-Fenster offen ist (braucht Firmware)
- Wann der Kopplungsschlüssel in die eFuse kommt (endgültig, sechs Plätze)
- Was nach Ablehnen mit Abbrechen beim Agent passiert
