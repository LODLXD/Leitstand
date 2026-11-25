# Companion: Vorschlag

> Stand 25.11.2026, Vorschlag zur Abstimmung. Noch nichts davon ist gebaut.

Das Gerät ist absichtlich dumm (siehe [FIRMWARE.md](FIRMWARE.md), Abschnitt 1): Es zeigt an, was der Mac schickt, und meldet Tasten und Drehrad. **Projekte, Zeiten, Agents und was eine Taste bedeutet, entscheidet der Companion auf dem Mac.** Ohne ihn zeigt der Leitstand nur „Nicht verbunden“.

## Aufgaben

- Verbindung zum Gerät halten: Port finden, `hello` abwarten, bei Abbruch neu verbinden, mindestens alle 2 s ein `state` oder `ping`
- Projekte führen: anlegen, umbenennen, Farbe, einer Taste zuordnen, archivieren
- Zeit erfassen: aktives Projekt, Pause, Tages-, Wochen- und Monatssummen
- Agent-Zustände sammeln (arbeitet, wartet, fertig, Fehler) und melden
- Aus allem den `state` bauen und schicken, nur wenn sich etwas geändert hat oder die Zeit weiterläuft
- Tasten und Drehrad auswerten (Tabelle in FIRMWARE.md, Abschnitt 8)
- Kritische Freigaben: nur über den Sicherheitsschlüssel ([SECURITY.md](SECURITY.md)). Events in `critical` zusätzlich ignorieren

## Technik

**Empfehlung: Hammerspoon** (wie in FIRMWARE.md vorgesehen).

| | Hammerspoon (Lua) | Python | Swift-App |
|---|---|---|---|
| Serielle Schnittstelle | `hs.serial` eingebaut | `pyserial` | `IOKit` / ORSSerialPort |
| Fenster, Apps, Tastenkürzel, Menüleiste | eingebaut, genau dafür gemacht | nur über Umwege | nativ, viel Code |
| HTTP (OpenProject) | `hs.http` | `requests` | `URLSession` |
| Tests | Kern in reinem Lua, Tests mit `busted` außerhalb von Hammerspoon | sehr gut | gut |
| Aufwand bis zum ersten Bild | klein | klein | groß |

Hammerspoon kann das, was später am meisten zählt: auf Tastendruck das Fenster eines Agents nach vorn holen, App wechseln, Benachrichtigungen, Menüleisten-Symbol. Python könnte das alles nur über Umwege.

**Aufbau:**

```mermaid
flowchart LR
  subgraph Mac
    subgraph Companion
      D[device.lua<br/>Port, Zeilen, Neuverbinden] <--> C[controller.lua<br/>Events auswerten]
      C <--> S[store.lua<br/>Projekte, Zeiten]
      C --> B[state.lua<br/>state bauen]
      Q[sources/<br/>lokal, OpenProject, Agents] --> S
      M[menu.lua<br/>Menüleiste] --> S
    end
  end
  B --> D
  D <-- USB --> G[Leitstand]
```

- `controller.lua`, `state.lua`, `store.lua`: **reines Lua ohne `hs.*`**, damit sie mit `busted` getestet werden können. Nur `device.lua` und `menu.lua` sprechen mit Hammerspoon.
- Daten in `~/Library/Application Support/Leitstand/` als JSON (Projekte, Tastenbelegung, Zeitbuchungen pro Tag). Lesbar, leicht zu sichern, keine Datenbank nötig.
- Ort im Repo: `companion/hammerspoon/`, Tests in `companion/hammerspoon/spec/`.

## Projekte anlegen

Über das Menüleisten-Symbol: „Neues Projekt…“ fragt Name und Farbe ab, „Taste zuordnen“ legt es auf eine der belegbaren Tasten. Später zusätzlich „Aus OpenProject übernehmen“. Die JSON-Datei darf man auch von Hand bearbeiten.

## Quellen

Projekte und Agent-Zustände kommen aus austauschbaren Quellen mit derselben Schnittstelle (`list()`, `onChange()`):

| Quelle | Wann | Was |
|---|---|---|
| **lokal** | C1 | Projekte aus der JSON-Datei |
| **Claude Code** | C3 | Agent-Zustände über die [Hooks von Claude Code](https://docs.claude.com/en/docs/claude-code/hooks) (z. B. „wartet auf Eingabe“, „fertig“), die einen Befehl an Hammerspoon schicken (`hs -c …`) |
| **OpenProject** | C4 | Projekte und Arbeitspakete lesen, erfasste Zeit als Zeitbuchung zurückschreiben (API v3, `time_entries`) |

## Meilensteine

- [ ] **C1: Verbindung und Hauptansicht.** Port finden, Neuverbinden, lokale Projekte, Timer, `main` mit laufender Zeit. *Abnahme:* Gerät einstecken, nach 2 s erscheint die Hauptansicht; ausstecken und wieder einstecken geht ohne Neustart
- [ ] **C2: Bedienung.** Drehrad (`preview`, `overview`), Projekttasten, Pause, Modellwahl, Menüleiste mit Projekte anlegen. *Abnahme:* alle Zeilen aus FIRMWARE.md, Abschnitt 8 am Gerät
- [ ] **C3: Agents.** Claude-Code-Hooks, Agent-Tasten, `insights`, Ton bei „wartet“
- [ ] **C4: OpenProject.** Projekte übernehmen, Zeiten zurückschreiben
- [ ] **C5: Kritische Freigaben.** Sicherheitsschlüssel, `critical`, SSH-Fenster

## Offen

- **Neues Tastenlayout** (siehe unten): Bedienung am 25.11.2026 festgelegt, Umsetzung in Firmware und Protokoll vor C2
- **Modell wechseln aus VS Code heraus:** prüfen, welcher Weg trägt (siehe „Modell-Taste und Claude Code“)
- Welcher Sicherheitsschlüssel und wie Hammerspoon die Berührung prüft (C5)
- OpenProject: welche Instanz, Zugang per API-Token

## Neues Tastenlayout (Entwurf)

Statt 6 Slots + ✓ ✗ ✎ MODE (10 Tasten) künftig **14 Tasten**:

| Gruppe | Tasten | Bedeutung |
|---|---|---|
| Agents | 4 | Zustand eines Agents, Druck zeigt ihn an |
| Belegbar | 6 | frei zuordenbar: Projekt oder Aktion |
| Unten | 4 | Bestätigen, Abbrechen, Pausieren, Modell |

Folgen für die Firmware (eigener PR, Protokollversion 2):

- **4 zusätzliche Pins:** aus der Reserve GPIO 10, 11, 12, 42
- **28 statt 24 LEDs:** 12 Ring + 4 Agents + 6 belegbar + 4 unten + 2 Dock. Strombudget bleibt durch die 20-%-Grenze und das 400-mA-Limit gedeckt
- **Tasten mit Namen statt Nummern:** `{"evt":"key","key":"agent","n":2,"press":"short"}`, `"key":"slot"`, `"confirm"`, `"cancel"`, `"pause"`, `"model"`. Nummern müssten bei jeder Layout-Änderung neu gezählt werden
- **`state`:** `agents` (4 Zustände) und `slots` (6 × Farbe und Modus) statt eines gemeinsamen `slots`-Felds
- **`critical`:** nur noch `cancel` wird gesendet (bisher ✗, Taste 8)

### Festgelegt am 25.11.2026

- **Tasten mit Namen** im Protokoll, wie oben beschrieben
- **Abbrechen und Bestätigen** liegen nicht nebeneinander oder bekommen deutlich andere Kappen. In `critical` wirkt nur Abbrechen
- **Agent-Tasten:** kurz zeigt die letzten Aktionen des Agents auf dem Display, lang holt sein Fenster nach vorn
- **Farben statt Display-Leiste:** jeder Agent hat eine feste Farbe, seine Taste leuchtet darin. Der Zustand steckt in der Helligkeit und Bewegung, nicht in der Farbe: gedimmt = wartet nicht, hell = arbeitet, pulsierend = braucht mich. So bleibt die Zuordnung Taste zu Agent immer gleich
- **Belegbare Tasten sind immer projektbezogen.** Keine freien Aktionen, damit der Überblick bleibt
- **Pausieren:** kurz hält den Projekt-Timer an, lang zusätzlich Ton und Benachrichtigungen („Nicht stören“). Der Ring zeigt die Pause sichtbar an (langsam gelb pulsierend)
- **Modell:** Druck öffnet die Auswahl, Drehrad wählt, Druck aufs Rad übernimmt, zweiter Druck auf Modell bricht ab

### Modell-Taste und Claude Code

Das Gerät und der Companion wählen nur aus. Ob die Wahl im laufenden Claude Code in VS Code ankommt, hängt vom Weg ab:

| Weg | Wirkt auf | Bewertung |
|---|---|---|
| `model` in den Claude-Code-Einstellungen setzen | neue Sitzungen | sauber, aber nicht für die laufende Sitzung |
| `/model …` per Hammerspoon ins Eingabefeld tippen | laufende Sitzung im Vordergrund | funktioniert, ist aber empfindlich (Fokus, Fenster, Tippen während der Eingabe) |
| nur anzeigen und erinnern | nichts | Notlösung |

Vorschlag: Einstellungen für neue Sitzungen als Standard, Tippen in die laufende Sitzung als Zusatz nach Bestätigung am Gerät. Vor C3 am echten VS Code prüfen.

Bestätigen und Abbrechen für Rückfragen von Claude Code lassen sich über Hooks lösen: ein Hook fragt den Companion und wartet auf die Taste. Auch das wird in C3 geprüft.
