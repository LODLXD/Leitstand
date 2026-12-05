# Produkt: Leitstand

> Stand 05.12.2026, abgeleitet aus [FIRMWARE.md](FIRMWARE.md) und [COMPANION.md](COMPANION.md). Was dort nicht steht, ist unten als offen markiert.

## Was es ist

Ein Bedienpult für den Schreibtisch, das am Mac hängt. Es zeigt, woran gerade gearbeitet wird (Projekt und Zeit), wie es den KI-Agents geht und wann einer wartet. Mit echten Tasten und einem Drehrad steuert man das, ohne das Fenster zu wechseln.

## Teile

| Teil | Aufgabe |
|---|---|
| Display 4,3" quer | aktuelles Projekt mit Zeit, Projektliste, Übersicht, Agent-Verlauf, Freigaben, Kopplungscode, SSH-Freigabe |
| Drehrad mit Drucktaster und LED-Ring | blättern, wählen, Übersicht. Der Ring zeigt Projektfarbe und Zustand |
| 4 Agent-Tasten mit LED | eine pro Agent, in seiner festen Farbe. Helligkeit und Bewegung = Zustand (arbeitet, braucht mich, nichts zu tun, Fehler) |
| 6 Projekttasten mit LED | je ein Projekt, in seiner Farbe: wechseln, Fenster nach vorn holen (seit 30.11.2026, vorher Aktionen des aktiven Projekts) |
| 4 Tasten unten | Bestätigen, Abbrechen, Pausieren, Modell (kurz neuer Chat mit Claude, lang leeres VS-Code-Fenster) |
| Piepser | Klick, Agent wartet, kritische Freigabe |

Der Sicherheitsschlüssel (YubiKey) gehört nicht zum Gerät, er steckt an einer eigenen Buchse am MacBook ([DECISIONS.md](DECISIONS.md), 29.11.2026). Gerät und Mac sind gekoppelt, das Gerät signiert jeden Tastendruck ([SECURITY.md](SECURITY.md)).

## Aufteilung

```mermaid
flowchart LR
  subgraph Gerät
    FW[Firmware ESP32-S3]
  end
  subgraph Mac
    HS[Mac-App Tauri]
  end
  FW -- Events: Tasten, Rad --> HS
  HS -- state, beep, brightness --> FW
```

- **Firmware** (`firmware/`): Eingaben melden, anzeigen, LEDs, Töne. Keine Logik. Details in [FIRMWARE.md](FIRMWARE.md).
- **Mac-App** (`companion/`, Tauri): Projekte, Zeiten, Agents, Freigaben für Claude Code, was ein Tastendruck bedeutet. Details in [COMPANION.md](COMPANION.md), Vorgabe für das Drehrad in FIRMWARE.md, Abschnitt 8.
- **VS-Code-Erweiterung** (`vscode/`): Tabs von Claude und Gemini, Bestätigen und Abbrechen im Fenster.
- **Protokoll** dazwischen: [PROTOCOL.md](PROTOCOL.md).

## Offen

- Zeiten an OpenProject übergeben (COMPANION.md, C6)
- Gehäuse, Verdrahtungsplan
