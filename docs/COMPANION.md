# Companion: die Mac-App

> Stand 25.11.2026, abgestimmt mit Aaron. Noch nichts davon ist gebaut, nur ein Spielprogramm zum Ausprobieren der Bedienung.

Das Gerät ist absichtlich dumm (siehe [FIRMWARE.md](FIRMWARE.md), Abschnitt 1): Es zeigt an, was der Mac schickt, und meldet Tasten und Drehrad. **Projekte, Zeiten, Agents und was eine Taste bedeutet, entscheidet die App auf dem Mac.** Ohne sie zeigt der Leitstand nur „Nicht verbunden“.

## Vorbild und Abgrenzung

Orientiert an [timeBuzzer](https://timebuzzer.com): Dort wählt man das Projekt in der App, ein Druck auf den Buzzer startet oder stoppt die Zeit, der Buzzer leuchtet in der Projektfarbe. Einträge lassen sich nachtragen und korrigieren, die App erinnert, wenn keine Zeit läuft.

Übernommen: Gerät für Start, Stopp und Wechsel, alles andere in der App. Projektfarbe am Gerät. Einträge korrigierbar. Erinnerungen.

Anders: **lokal auf dem Mac, ohne Konto und ohne Cloud** (timeBuzzer gleicht über ein eigenes Konto ab). Nach außen später nur OpenProject. Dazu die **Agents**: bis zu 4 pro Projekt, mit Zustand am Gerät und Verlauf in der App.

## Aufgaben

- Verbindung zum Gerät halten: Port finden, `hello` abwarten, bei Abbruch neu verbinden, mindestens jede Sekunde ein `state`
- Projekte führen: anlegen, Farbe, die 6 Projekttasten belegen, archivieren
- Zeit erfassen: aktives Projekt, Stopp und Start, Einträge nachtragen und korrigieren, Leerlauf erkennen
- Agents je Projekt: Zustand aus Claude Code, Verlauf protokollieren, LED an der Agent-Taste (an = arbeitet, blinkt = braucht etwas)
- Aus allem den `state` bauen, Rad und Tasten auswerten (FIRMWARE.md, Abschnitt 8)
- Auswertungen (Heute, Woche, Monat) nur in der App, nicht am Gerät
- Kritische Freigaben nur über den Sicherheitsschlüssel ([SECURITY.md](SECURITY.md)). Nur dabei springt das Gerät auf und piept

## Technik: Tauri

**Entscheidung: eine Mac-App mit [Tauri](https://tauri.app).** Kern in Rust, Oberfläche in React und TypeScript.

| | Tauri | Hammerspoon | Electron | Swift |
|---|---|---|---|---|
| Oberfläche für Projekte, Zeiten, Auswertung | React, wie Aarons PWAs | mühsam | React | SwiftUI, neu zu lernen |
| Läuft dauernd im Hintergrund | klein und sparsam | ja | schwer (Chromium) | sehr sparsam |
| Serielle Schnittstelle, SQLite, lokaler Server | Rust-Bibliotheken | teils | Node-Bibliotheken | nativ |
| Neue Sprache im Projekt | Rust (kleiner Teil) | Lua | keine | Swift |

Der erste Vorschlag (Hammerspoon) fällt weg, weil die App eine richtige Oberfläche braucht. Rust bleibt auf den Kern beschränkt.

**Aufbau:**

```
Leitstand.app (Tauri)
├── Kern in Rust (läuft immer im Hintergrund)
│   ├── device     USB-Verbindung, Wiederverbinden, hello
│   ├── engine     Projekte, Timer, Agents, Ansichten → state fürs Gerät
│   ├── store      SQLite: Projekte, Aufgaben, Zeiteinträge, Agent-Verlauf
│   ├── hooks      lokaler Empfang für Claude Code (nur 127.0.0.1, mit Token)
│   └── mac        Fenster nach vorn holen, Benachrichtigungen, Leerlauf erkennen
└── Oberfläche in React + TypeScript
    ├── Menüleiste  laufender Timer, schneller Projektwechsel
    └── Fenster     Projekte · Zeiten · Auswertung · Agents · Einstellungen
```

- **`engine` ohne Ein- und Ausgabe:** bekommt Events und die Uhrzeit, liefert den nächsten `state`. Damit lässt sich die Bedienung ohne Gerät testen, wie die Firmware. Die Logik des Spielprogramms zieht hierhin um.
- **Daten** in `~/Library/Application Support/Leitstand/leitstand.sqlite`, ein Backup ist eine Datei.
- **Hooks:** Claude Code ruft bei „arbeitet“, „braucht etwas“, „fertig“ und vor kritischen Aktionen einen kleinen Befehl auf, der an den lokalen Empfang schickt. Nur von 127.0.0.1, mit einem Token aus den Einstellungen.
- **Ort im Repo:** `companion/` (Tauri-Projekt), Tests für `engine` und `store` in der CI.

**Fenster:**

- **Projekte:** anlegen, Farbe, die 6 Tasten belegen, archivieren
- **Zeiten:** ein Tag als Zeitleiste, Einträge verschieben, teilen, nachtragen
- **Auswertung:** Heute, Woche, Monat pro Projekt, Export als CSV
- **Agents:** Verlauf pro Projekt, was welcher Agent wann gemacht hat
- **Einstellungen:** Gerät, Helligkeit und Ton, Claude-Code-Hooks einrichten, später OpenProject

## Meilensteine

- [ ] **C1: Kern, Gerät, Projekte, Timer.** SQLite, Verbindung mit Neuverbinden, Bedienung am Rad wie im Spielprogramm. *Abnahme:* ersetzt das Spielprogramm im Alltag, ausstecken und einstecken ohne Neustart
- [ ] **C2: Fenster für Projekte und Zeiten.** Anlegen, Tasten belegen, Einträge korrigieren und nachtragen
- [ ] **C3: Leerlauf.** Nach 10 Minuten ohne Eingabe am Mac fragt die App beim Zurückkommen, ob die Zeit zählt
- [ ] **C4: Agents.** Claude-Code-Hooks, Agent-Tasten, Verlauf, `insights`
- [ ] **C5: Auswertung und Export**
- [ ] **C6: OpenProject.** Projekte übernehmen, Zeiten als Zeitbuchung zurückschreiben ([API v3, Time entries](https://www.openproject.org/docs/api/endpoints/time_entries))
- [ ] **C7: Kritische Freigaben.** Sicherheitsschlüssel, `critical`, SSH-Fenster

Bewusst nicht: eigenes Konto oder eigene Cloud, Diagramme vor einer zuverlässigen Erfassung.

## Offen

- **Modell wechseln aus VS Code heraus:** prüfen, welcher Weg trägt (siehe „Modell-Taste und Claude Code“)
- Welcher Sicherheitsschlüssel und wie die App die Berührung prüft (C7)
- OpenProject: welche Instanz, Zugang per API-Token

## Tastenlayout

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
