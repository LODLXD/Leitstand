# Changelog

Alle wichtigen Änderungen an der Mac-App. Format nach [Keep a Changelog](https://keepachangelog.com/de/1.1.0/), Versionen nach [SemVer](https://semver.org/lang/de/). Die Änderungen an der Firmware stehen in [../CHANGELOG.md](../CHANGELOG.md). Die App zeigt beide unter Einstellungen, Versionen.

## [0.7.0] - 2026-12-27

### Geändert

- **VS Code nur noch über die Erweiterung:** Die App tippt nie mehr in VS Code. Bisher öffnete sie, wenn ein Tab nicht sofort gefunden wurde oder ein Projekt mit seinen Programmen endete, in jedem Fenster die Schnellsuche (Cmd+P) und tippte den Tab-Namen. Das ließ die Fenster springen. Jetzt wählt und schließt die Leitstand-Erweiterung (0.3.0) Tabs und Fenster selbst, die App holt nur noch das Fenster nach vorn
- **A lang fragt die Erweiterung**, welcher Tab vorne ist, statt den Fenstertitel zu lesen. Der Titel enthielt je nach Einstellung Profil und App-Namen, Claude kürzt lange Namen mit „…“, dadurch fand die Taste den Tab später nicht. Gekürzte Namen findet die Erweiterung auch, wenn sie inzwischen länger sind
- **P kurz** holt jedes Fenster des Projekts nur noch einmal nach vorn, A1 landet oben
- **Projektfarben aus dem VS-Code-Profil:** Verbindet sich ein Fenster, übernimmt das Projekt zu seinem Ordner die Farbe des Profils (Statusleiste), für die LEDs aufgehellt. Taste, App und VS Code zeigen damit dieselbe Farbe. Die Farben der Projekt-Manager-Tags sind dieselben

## [0.6.0] - 2026-12-05

### Hinzugefügt

- Versionsverlauf in den Einstellungen: installierte App-Version, Firmware des angeschlossenen Geräts und die Changelogs von App und Firmware
- Das Log `leitstand.log` hält fest, wann das Gerät verbunden und getrennt wird, mit Grund

### Geändert

- Die App wartet beim Start nicht mehr auf den Schlüsselbund. Nach einem Update fragt macOS nach dem Mac-Passwort, bis dahin verband sich die App nicht mit dem Gerät. Jetzt verbindet sie sofort, das Gerät gilt bis zur Freigabe als ungekoppelt und gibt nichts frei. Display und Einstellungen sagen, was zu tun ist

### Behoben

- Nach dem Ruhezustand verbindet sich die App neu mit dem Gerät. Vorher blieb die Verbindung manchmal offen, aber stumm, und die Tasten taten nichts bis zum Neustart der App. Die App öffnet die Verbindung jetzt auch neu, wenn das Gerät nach 3 s nicht grüßt oder der USB-Anschluss verschwindet

## [0.5.0] - 2026-12-04

### Hinzugefügt

- SSH-Freigabe vom Gerät: lang Bestätigen öffnet die Ansicht `Freigabe SSH`, das Rad wählt 15 oder 30 Minuten für GitHub oder GitHub und Pi, Bestätigen startet `freigabe` auf dem Mac, der YubiKey bestätigt jedes Ziel
- Die Fußzeile zeigt eine offene Freigabe mit Ziel und Restzeit, auch wenn sie im Terminal geöffnet wurde

## [0.4.0] - 2026-12-02

### Hinzugefügt

- Kopplung mit dem Gerät: Schlüssel im Schlüsselbund von macOS, Abschnitt Kopplung in den Einstellungen
- Mit Schlüssel zählen nur gültig signierte Tasten mit steigendem Zähler, alles andere wird ignoriert

### Geändert

- Ein gekoppeltes Gerät gibt alltägliche Arbeit im Projekt frei (lesen, bearbeiten, Commits, Tests, Builds). Push, Merges, sudo, ssh, Dateien außerhalb des Projekts, versteckte Pfade, Agent-Regeln, MCP und Web bleiben am Mac

## [0.3.0] - 2026-12-02

### Hinzugefügt

- VS-Code-Erweiterung: Agent-Tasten wählen Tabs von Claude und Gemini, Bestätigen und Abbrechen wirken im Fenster
- Hooks für Claude Code melden den Zustand der Agents und zeigen Freigabe-Anfragen am Gerät
- Lang drücken auf eine freie Projekttaste übernimmt Name, Ordner und Farbe aus dem Project Manager von VS Code
- A4 startet die Prüfung mit Gemini in Antigravity
- Archivierte Projekte lassen sich endgültig löschen

### Geändert

- Die Modell-Taste öffnet kurz einen Chat mit Claude, lang ein leeres VS-Code-Fenster. Die Modell-Liste ist weg
- Agents heißen wie ihr Chat-Tab statt wie der Ordner

### Sicherheit

- Das Gerät gibt nichts frei, es kann Anfragen nur ablehnen. Freigeben geht nur im Dialog von Claude Code am Mac, weil unsignierte Tastendrücke über USB gefälscht werden können

## [0.2.0] - 2026-11-30

### Hinzugefügt

- P1 bis P6 sind Projekte: Drücken wechselt das Projekt, holt seine Fenster und Agents nach vorn und zeigt seine Seite in der App
- Lang drücken auf P1 bis P6 bindet das vordere Fenster einer beliebigen App, auf einer belegten Taste bietet das Display Fenster hinzufügen, Projekt beenden sowie beenden und Programme schließen an
- A1 bis A4 gehören zum Projekt: lang drücken bindet oder löst das vordere Fenster, kurz drücken holt es zurück, auch von anderen Schreibtischen und als Tab in VS Code
- Die Modell-Taste öffnet ein neues VS-Code-Fenster im Projektordner, lang zeigt sie die Modell-Liste
- Ansicht Tasten für die Farben von Agents und unteren Tasten
- `scripts/install-local.sh` signiert mit einem lokalen Zertifikat, damit die Freigabe für Bedienungshilfen Updates übersteht

### Entfernt

- Aktionstasten mit Vorlagen

## [0.1.0] - 2026-11-25

### Hinzugefügt

- Menüleisten-App mit Verbindung zum Gerät über USB und Neuverbinden, Timer in der Menüleiste
- Projekte anlegen, umbenennen, einfärben, starten, archivieren und wiederherstellen, mit Projektordnern
- Ansichten Heute, Kalender, Statistik, Projekte und Einstellungen, Zeiteinträge nachträglich bearbeiten
- Arbeitstag bis 4 Uhr morgens, Pause im Ruhezustand
