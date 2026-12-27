# Companion: die Mac-App

> Stand 02.12.2026. C1 und C2 sind gebaut und laufen im Alltag auf Aarons Mac, dazu die Tasten am Mac (Projekte, Fenster, Agents je Projekt), die VS-Code-Erweiterung, Projektnamen aus dem Project Manager und A4 als Prüfer mit Gemini, seit 0.4.0 auch Kopplung mit dem Gerät und Freigaben über signierte Tasten (SECURITY.md). Noch kein Release. Bauen und installieren: [unten](#bauen-installieren-signieren).

![Mac-App, Ansicht Heute: laufendes Projekt Kliqtape Branding mit 3:57:11, Zeitstrahl des Tages, Liste der Projekte mit Zeiten heute und in der Woche](screenshots/app-heute.png)

| Kalender | Statistik | Projekte | Einstellungen |
|---|---|---|---|
| ![Monatsansicht mit Stunden und Projektfarben pro Tag, darunter der Tag als Zeitstrahl von 0 bis 24 Uhr](screenshots/app-kalender.png) | ![Anteile pro Projekt als Ring und Rangliste, Verlauf pro Tag](screenshots/app-statistik.png) | ![Projekt bearbeiten: Name, Farbe, Taste am Leitstand, Ordner und Fenster](screenshots/app-projekte.png) | ![Helligkeit von Display und LEDs, Töne, Kopplung, Datenordner](screenshots/app-einstellungen.png) |

<sub>Screenshots mit erfundenen Demo-Daten (`companion/scripts/screenshots.sh`).</sub>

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

- **`engine` ohne Ein- und Ausgabe:** bekommt Events und die Uhrzeit, liefert den nächsten `state`. Damit lässt sich die Bedienung ohne Gerät testen, wie die Firmware. Die Logik des ersten Prototyps (ein kleines Python-Skript zum Ausprobieren, nicht im Repo) ist hierhin umgezogen.
- **Daten** in `~/Library/Application Support/io.github.lodlxd.leitstand/leitstand.sqlite`, ein Backup ist eine Datei.
- **Hooks:** Claude Code ruft bei „arbeitet“, „braucht etwas“, „fertig“ und vor kritischen Aktionen einen kleinen Befehl auf, der an den lokalen Empfang schickt. Nur von 127.0.0.1, mit einem Token aus den Einstellungen.
- **Ort im Repo:** `companion/` (Tauri-Projekt), Tests für `engine` und `store` in der CI.

**Fenster:**

- **Projekte:** anlegen, Farbe, die 6 Tasten belegen, archivieren
- **Zeiten:** ein Tag als Zeitleiste, Einträge verschieben, teilen, nachtragen
- **Auswertung:** Heute, Woche, Monat pro Projekt, Export als CSV
- **Agents:** Verlauf pro Projekt, was welcher Agent wann gemacht hat
- **Einstellungen:** Gerät, Helligkeit und Ton, Kopplung, Datenordner, Versionen, Claude-Code-Hooks einrichten, später OpenProject

## Meilensteine

- [x] **C1: Kern, Gerät, Projekte, Timer.** SQLite, Verbindung mit Neuverbinden, Bedienung am Rad wie im Prototyp. *Abnahme:* ersetzt den Prototyp im Alltag, ausstecken und einstecken ohne Neustart
- [x] **C2: Fenster für Projekte und Zeiten.** Anlegen, umbenennen, archivieren und zurückholen, Tasten belegen, Einträge korrigieren und nachtragen, Kalender mit Zeitstrahl
- [ ] **C3: Leerlauf.** Nach 10 Minuten ohne Eingabe am Mac fragt die App beim Zurückkommen, ob die Zeit zählt
  - Schon da: Schläft der Mac, endet der Eintrag beim Einschlafen, und die App fragt nach dem Aufwachen (weiter, Pause mitzählen, gestoppt lassen). **Offen:** Leerlauf ohne Ruhezustand
- [ ] **C4: Agents.** Claude-Code-Hooks, Agent-Tasten, Verlauf, `insights`
  - Schon da (02.12.): Hooks melden die Zustände, Agent-Tasten je Projekt, VS-Code-Erweiterung für Tabs, Anfragen von Claude Code am Gerät. **Offen:** Verlauf, `insights`
- [ ] **C5: Auswertung und Export**
  - Statistik fertig (26.11.): Woche, Monat, Jahr, gesamt, eigener Zeitraum; Ring, Rangliste, Verlauf; Gesamtzeit pro Projekt. **Offen:** Export als CSV
- [ ] **C6: OpenProject.** Projekte übernehmen, Zeiten als Zeitbuchung zurückschreiben ([API v3, Time entries](https://www.openproject.org/docs/api/endpoints/time_entries))
- [ ] **C7: Kritische Freigaben.** Sicherheitsschlüssel, `critical`, SSH-Fenster
  - Schon da: Kopplung und signierte Tastendrücke (App 0.4.0), Freigaben fürs Alltägliche am Gerät, SSH-Freigabe-Fenster mit YubiKey (App 0.5.0). **Offen:** schwere Aktionen mit Gerät und YubiKey freigeben

Bewusst nicht: eigenes Konto oder eigene Cloud, Diagramme vor einer zuverlässigen Erfassung.

## Zeiten

- **Ein Tag zählt bis 4 Uhr früh.** „Heute“ und „Woche“ (am Gerät, im Fenster, in der Menüleiste) beginnen um 4 Uhr, damit Arbeit über Mitternacht beim Abend bleibt und die Uhr um 0 Uhr nicht auf null springt. Der Kalender zeigt dagegen echte Kalendertage von 0 bis 24 Uhr.
- **Große Uhr** überall gleich: heutige Zeit des aktiven Projekts. Die laufende Sitzung steht klein daneben.
- **Ruhezustand:** Springt die Uhrzeit zwischen zwei Takten um mehr als 60 s, hat der Mac geschlafen. Der laufende Eintrag endet beim Einschlafen, am Gerät steht „Ruhezustand: gestoppt“, das Fenster fragt nach.
- **Absturz:** Der laufende Eintrag wird alle 5 s gesichert. Nach einem Neustart ist der Timer gestoppt, nie still weitergelaufen.

## Bauen, installieren, signieren

Voraussetzungen: Rust (über `rustup`), Node 22 oder neuer, Xcode-Befehlszeilenwerkzeuge.

```sh
cd companion
npm ci
npx tauri dev                    # Entwicklung mit Neuladen
npx tauri build --bundles app    # Leitstand.app in target/release/bundle/macos/
cp -R target/release/bundle/macos/Leitstand.app /Applications/
scripts/install-local.sh         # beides in einem, mit lokaler Signatur (unten)

cargo test --workspace           # Tests für Kern (engine, store, controller)
npm run build                    # Typen prüfen und Oberfläche bauen
scripts/screenshots.sh           # Screenshots mit Demo-Daten nach docs/screenshots/
```

Die App läuft in der Menüleiste, ohne Symbol im Dock. Das Fenster öffnet sich über die Menüleiste oder mit langem Druck aufs Drehrad.

**Bedienungshilfen:** Fenster erkennen, nach vorn holen und schließen geht über AppleScript und System Events. Dafür braucht Leitstand einmal die Freigabe unter Systemeinstellungen, Datenschutz und Sicherheit, Bedienungshilfen (beim ersten Mal fragt macOS auch nach „System Events“ unter Automation). Fehlt sie, steht am Display „Bedienungshilfen fuer Leitstand erlauben“. Was die Tasten auf dem Mac getan haben, steht in `leitstand.log` neben der Datenbank, ebenso wann das Gerät verbunden und getrennt wurde und warum.

**Versionen:** Am Ende der Einstellungen stehen die installierte App-Version, die Firmware des angeschlossenen Geräts und der Versionsverlauf von App ([companion/CHANGELOG.md](../companion/CHANGELOG.md)) und Firmware ([CHANGELOG.md](../CHANGELOG.md)). Beide Dateien werden beim Bauen in die App übernommen, sie zeigt also immer den Stand, aus dem sie gebaut wurde. Wer an der App etwas ändert, trägt es oben unter „Unveröffentlicht“ ein.

![Abschnitt Versionen in den Einstellungen: App 0.7.0, Firmware 0.8.0, umschaltbarer Verlauf von Mac-App und Firmware](screenshots/app-versionen.png)

**Lokale Signatur:** macOS bindet die Freigabe an die Signatur. Ein ad-hoc signiertes Build sieht nach jedem Update wie eine neue App aus, die Freigabe ist dann weg. Abhilfe ohne Apple-Konto: ein selbst erstelltes Zertifikat zum Signieren von Code namens „Leitstand Local Signing“ im Anmelde-Schlüsselbund (zum Beispiel mit der Schlüsselbundverwaltung: Zertifikatsassistent, Zertifikat erstellen, Typ Codesignierung). `scripts/install-local.sh` signiert damit, wenn es da ist, sonst ad-hoc. Das Zertifikat bleibt auf dem eigenen Mac und gehört nie ins Repo.

**Signatur zum Weitergeben:** Das App-Paket wird beim Bauen sonst ad-hoc versiegelt (`signingIdentity: "-"` in `tauri.conf.json`). Das reicht für den eigenen Mac. Zum Weitergeben braucht es eine Signatur mit einer Developer ID und eine Beglaubigung bei Apple (Notarisierung), dafür ist ein Apple-Developer-Konto nötig. Sobald es das gibt:

1. Zertifikat „Developer ID Application“ in den Schlüsselbund laden
2. In `tauri.conf.json` `signingIdentity` auf den Namen des Zertifikats setzen
3. Beim Bauen `APPLE_ID`, `APPLE_PASSWORD` (App-spezifisches Passwort) und `APPLE_TEAM_ID` setzen, Tauri lässt die App dann notarisieren

Die Schrift ist JetBrains Mono (OFL), mitgeliefert über `@fontsource/jetbrains-mono`, wie auf dem Display. Die App lädt nichts aus dem Netz.

## Offen

- **Modell wechseln aus VS Code heraus:** prüfen, welcher Weg trägt (siehe „Modell-Taste und Claude Code“)
- Welcher Sicherheitsschlüssel und wie die App die Berührung prüft (C7)
- OpenProject: welche Instanz, Zugang per API-Token

## Tastenlayout

Statt 6 Slots + ✓ ✗ ✎ MODE (10 Tasten) künftig **14 Tasten**:

| Gruppe | Tasten | Bedeutung |
|---|---|---|
| Agents | 4 | Zustand eines Agents, Druck zeigt ihn an |
| Projekte | 6 | je ein Projekt (seit 30.11.2026, vorher Projekt oder Aktion) |
| Unten | 4 | Bestätigen, Abbrechen, Pausieren, Modell |

Folgen für die Firmware (eigener PR, Protokollversion 2):

- **4 zusätzliche Pins:** aus der Reserve GPIO 10, 11, 12, 42
- **28 statt 24 LEDs:** 12 Ring + 4 Agents + 6 belegbar + 4 unten + 2 Dock (seit 0.5.0 ohne Dock: 26, siehe DECISIONS.md vom 29.11.). Strombudget bleibt durch die Helligkeitsgrenze (seit 0.6.0: 70 %) und das 400-mA-Limit gedeckt
- **Tasten mit Namen statt Nummern:** `{"evt":"key","key":"agent","n":2,"press":"short"}`, `"key":"slot"`, `"confirm"`, `"cancel"`, `"pause"`, `"model"`. Nummern müssten bei jeder Layout-Änderung neu gezählt werden
- **`state`:** `agents` (4 Zustände) und `slots` (6 × Farbe und Modus) statt eines gemeinsamen `slots`-Felds
- **`critical`:** nur noch `cancel` wird gesendet (bisher ✗, Taste 8)

### Festgelegt am 25.11.2026

- **Tasten mit Namen** im Protokoll, wie oben beschrieben
- **Abbrechen und Bestätigen** liegen nicht nebeneinander oder bekommen deutlich andere Kappen. In `critical` wirkt nur Abbrechen
- **Agent-Tasten:** kurz zeigt die letzten Aktionen des Agents auf dem Display, lang holt sein Fenster nach vorn. *Ersetzt am 30.11.2026, siehe „Tasten am Mac“*
- **Farben statt Display-Leiste:** jeder Agent hat eine feste Farbe, seine Taste leuchtet darin. Der Zustand steckt in der Helligkeit und Bewegung, nicht in der Farbe: gedimmt = wartet nicht, hell = arbeitet, pulsierend = braucht mich. So bleibt die Zuordnung Taste zu Agent immer gleich
- **Belegbare Tasten sind immer projektbezogen.** Keine freien Aktionen, damit der Überblick bleibt. *Ersetzt am 30.11.2026: die sechs Tasten sind jetzt Projekte*
- **Pausieren:** kurz hält den Projekt-Timer an, lang zusätzlich Ton und Benachrichtigungen („Nicht stören“). Der Ring zeigt die Pause sichtbar an (langsam gelb pulsierend)
- **Modell:** Druck öffnet die Auswahl, Drehrad wählt, Druck aufs Rad übernimmt, zweiter Druck auf Modell bricht ab. *Seit 30.11.2026 lang, kurz öffnet ein VS-Code-Fenster*

### Tasten am Mac (30.11.2026)

![Ansicht Tasten der Mac-App: Agents mit ihren Fenstern, Projekte auf P1 bis P6, Farben der unteren Tasten](screenshots/app-tasten.png)

| Taste | Kurz | Lang |
|---|---|---|
| P1 bis P6, belegt | zum Projekt wechseln (Timer startet), seine Fenster und Agents nach vorn, die App zeigt seine Seite. Beim aktiven Projekt: Timer stoppen oder starten | Auswahl am Display, Rad wählt, Drücken bestätigt: vorderes Fenster dazu, Projekt beenden, beenden und Programme schließen, Abbrechen |
| P1 bis P6, frei | Doppelpiep | das vordere Fenster (jede App) wird ein Projekt auf dieser Taste. Ein VS-Code-Fenster, das der Project Manager kennt, bekommt Name, Ordner und Bereichsfarbe von dort; hat ein Projekt den Ordner schon, kommt dieses auf die Taste. Sonst benannt nach dem Fenster |
| A1 bis A4, belegt | sein Fenster nach vorn, auch von einem anderen Schreibtisch oder als Tab in VS Code | entkoppeln |
| A1 bis A3, frei | Doppelpiep | das vordere Fenster wird dieser Agent des aktiven Projekts |
| A4, frei | Prüfung: neuer Gemini-Chat (Antigravity) im Fenster des Projekts, der Prüfauftrag liegt in der Zwischenablage. A4 ist danach als „Gemini Review“ belegt, kurz holt das Fenster mit dem Gemini-Panel nach vorn | das vordere Fenster wird dieser Agent des aktiven Projekts |
| Modell | neuer Claude-Chat im Fenster des aktiven Projekts (neues Fenster im ersten Ordner, wenn keins offen ist) | neues leeres VS-Code-Fenster im Default-Profil, für alles außerhalb der Projekte |
| Pausieren | Timer stoppen oder starten | |
| Bestätigen | Rückfrage von Claude Code erlauben (siehe SECURITY.md), sonst Bestätigen im VS-Code-Fenster vorne | Ansicht „Freigabe SSH“ (seit 0.5.0): Rad wählt 15 oder 30 min für GitHub oder GitHub + Pi, Bestätigen kurz öffnet nach einer Berührung am YubiKey, X schließt alle Freigaben. Die offene Freigabe steht rechts im Footer |

Die Modellauswahl am Gerät ist seit 02.12.2026 entfallen: Das Modell wählt man in Claude Code selbst, Gemini kommt über A4. Das Feld links unten auf dem Display bleibt dadurch leer.

- **Agents gehören zu einem Projekt**, jedes hat eigene A1 bis A4. Leuchten nur mit Fenster.
- **Name eines Agents** ist der Name seines Chat-Tabs (Claude benennt den Tab nach der Sitzung), sonst der Ordner. Deshalb erst den ersten Auftrag schicken, dann zuweisen.
- **A1 bis A3 sind Claude-Code-Sitzungen, A4 ist der Prüfer.** Ein zweites Modell (Gemini in Antigravity) prüft, was Claude geschrieben hat, bevor es nach `main` geht: nur lesen, Funde mit Datei und Zeile, zum Schluss eine kurze Erklärung der Änderung. Antigravity nimmt keinen Auftrag von außen an, deshalb legt die Erweiterung ihn in die Zwischenablage (Cmd+V, Enter).
- **Projektnamen aus dem Project Manager:** Die App liest `projects.json` der VS-Code-Erweiterung Project Manager (alefragnani) nur, schreibt sie nie. Der Ordner kommt von der Leitstand-Erweiterung im Fenster; ein Eintrag mit `.code-workspace` steht für den Ordner, in dem die Datei liegt. Bereichsfarben: Web & App gelb, Infra & GitOps rot, Hardware & System violett, Unity & C# grün, GitHub & Profile grau. Liegt die Liste woanders (`projectManager.projectsLocation`), gilt wie vorher der Fenstertitel.
- **Gespeichert** in SQLite: Projekte auf Tasten, ihre Fenster und Agents bleiben über Neustarts, bis man sie lang drückend löst.
- **Projekt beenden:** Timer stoppt, Taste wird frei, Fenster und Agents werden vergessen. Projekt, Ordner und Zeiten bleiben in der App. Mit „Programme schließen“ gehen die Fenster zu, bei VS Code nur der Tab des Agents.
- **Farben** der Agents und der unteren Tasten in der Ansicht „Tasten“, die Projekttasten leuchten in der Projektfarbe.
- **Nur über die Erweiterung (seit App 0.7.0):** In VS Code wählt, zeigt und schließt die Leitstand-Erweiterung Tabs und Fenster. Die App holt nur das Fenster nach vorn (Bedienungshilfen) und tippt nie in VS Code. Ohne verbundene Erweiterung meldet eine Agent-Taste „VS-Code-Erweiterung nicht verbunden“. Beim langen Druck auf eine A-Taste fragt die App die Erweiterung nach dem Tab, der vorne ist. Profilname, App-Name oder ein mit „…“ gekürzter Claude-Name im Fenstertitel stören deshalb nicht mehr
- **Projektfarbe aus dem Profil:** Die Erweiterung meldet die Farbe ihres Profils (`workbench.colorCustomizations`, Statusleiste, sonst Titelleiste). Die App hellt sie für die LEDs auf (gleicher Farbton, volle Helligkeit, Sättigung mindestens 75 %) und gibt sie den Projekten, deren Ordner das Fenster zeigt
- **Grenzen:** Andere Apps findet die App am Fenstertitel; ändert er sich ganz (anderer Tab im Browser), muss man neu zuordnen. In VS Code reicht der Tab-Name, auch gekürzt

### Modell-Taste und Claude Code

Das Gerät und der Companion wählen nur aus. Ob die Wahl im laufenden Claude Code in VS Code ankommt, hängt vom Weg ab:

| Weg | Wirkt auf | Bewertung |
|---|---|---|
| `model` in den Claude-Code-Einstellungen setzen | neue Sitzungen | sauber, aber nicht für die laufende Sitzung |
| `/model …` per App ins Eingabefeld tippen | laufende Sitzung im Vordergrund | funktioniert, ist aber empfindlich (Fokus, Fenster, Tippen während der Eingabe) |
| nur anzeigen und erinnern | nichts | Notlösung |

Vorschlag: Einstellungen für neue Sitzungen als Standard, Tippen in die laufende Sitzung als Zusatz nach Bestätigung am Gerät. Vor C3 am echten VS Code prüfen.

Bestätigen und Abbrechen für Rückfragen von Claude Code lassen sich über Hooks lösen: ein Hook fragt den Companion und wartet auf die Taste. Auch das wird in C3 geprüft.
