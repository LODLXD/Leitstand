# Protokoll Gerät ↔ Mac

Der Leitstand hängt per **nativem USB (USB-CDC)** am Mac. Beide Seiten schicken **eine JSON-Nachricht pro Zeile**, abgeschlossen mit `\n`, UTF-8. Die Baudrate spielt bei USB-CDC keine Rolle, Monitor und Werkzeuge nutzen trotzdem `115200`.

Protokollversion: **1** (steht im `hello`). Bei einer inkompatiblen Änderung wird sie hochgezählt, Firmware und Companion werden zusammen angepasst.

## Grundregeln

- Das Gerät ist dumm: Es meldet Eingaben und zeigt an, was der Mac schickt. Alle Entscheidungen trifft der Mac (siehe [FIRMWARE.md](FIRMWARE.md), Abschnitt 1).
- **Ungültiges JSON wird verworfen**, ohne Antwort und ohne Absturz.
- **Unbekannte Felder und unbekannte Kommandos werden ignoriert.** So kann der Mac neue Felder schicken, ohne dass alte Firmware ausfällt.
- **Fehlende Felder** im `state` bekommen Standardwerte (leer, aus, `main`), sie behalten nicht den alten Wert. Unbekannte Werte gelten wie fehlende.
- **Zeilen über 2048 Byte** werden komplett verworfen.
- Kommt **5 s lang kein Kommando**, zeigt das Gerät `offline`. Der Mac schickt darum mindestens alle paar Sekunden ein `state` oder `ping`.
- Text auf dem Display ist nur ASCII. Die Firmware wandelt `ä ö ü ß` (auch groß) in `ae oe ue ss` um. Andere Zeichen außerhalb von ASCII werden ersetzt.

## Gerät → Mac (Events)

| Nachricht | Wann |
|---|---|
| `{"evt":"hello","fw":"0.1.0","proto":1,"display":"dwin480x272"}` | nach dem Start und nach dem Wiedereinstecken von USB |
| `{"evt":"key","id":3,"press":"short"}` | Taste losgelassen, vorher kürzer als 500 ms gedrückt |
| `{"evt":"key","id":3,"press":"long"}` | Taste erreicht 500 ms (nur einmal pro Druck) |
| `{"evt":"knob","delta":1}` | eine Rastung, im Uhrzeigersinn `+1`, dagegen `-1` |
| `{"evt":"knob","press":"short"}` / `"long"` | Drucktaster am Drehrad, gleiche Regeln wie Tasten |

**Tasten-IDs:**

| ID | Taste |
|---|---|
| 1 bis 6 | Slot 1 bis 6 |
| 7 | ✓ Bestätigen |
| 8 | ✗ Ablehnen |
| 9 | ✎ Korrektur |
| 10 | MODE |

**Ausnahme `critical`:** Solange diese Ansicht angezeigt wird, sendet die Firmware **nur** `key` mit `id` 8 (✗). Drehrad, ENT, ✓ und alle anderen Tasten erzeugen dort kein Event. Der Mac ignoriert sie trotzdem zusätzlich, siehe [SECURITY.md](SECURITY.md). Beim Wechsel in `critical` piept die Firmware selbst einmal `long`.

## Mac → Gerät (Kommandos)

### `state`

Beschreibt vollständig, was das Gerät gerade zeigt.

```json
{"cmd":"state",
 "view":"main",
 "header":{"title":"Kliqtape","color":"#22c55e","time":"1:42h"},
 "lines":[
   {"text":"Wochenbericht","right":"0:55h","style":"alert","note":"Agent 1 wartet"},
   {"text":"Gartenplaner","right":"0:20h","style":"normal","note":""}
 ],
 "footer":"Agent 1 wartet auf dich",
 "ring":{"color":"#22c55e","mode":"solid"},
 "slots":["waiting","working","open","open","idle","idle"],
 "fkeys":"on",
 "dock":"present",
 "window":{"label":"SSH Pi","remaining":"12 min"}}
```

| Feld | Werte |
|---|---|
| `view` | `main`, `preview`, `overview`, `insights`, `mode`, `critical` |
| `header.title`, `header.time` | Text |
| `header.color` | Farbe `#rrggbb` |
| `lines[]` | höchstens 4 Einträge, weitere werden ignoriert |
| `lines[].text`, `.right`, `.note` | Text |
| `lines[].style` | `active`, `alert`, `normal`, `muted` |
| `lines[].bar` | nur `overview`: 0 bis 100 |
| `lines[].color` | nur `overview`: Balkenfarbe `#rrggbb` |
| `footer` | Text |
| `ring.color` | `#rrggbb` |
| `ring.mode` | `solid`, `pulse`, `flash`, `off` |
| `slots[]` | 6 Einträge: `working`, `waiting`, `done`, `open`, `error`, `idle` |
| `fkeys` | `on`, `off` |
| `dock` | `empty` (aus), `present` (weiß gedimmt), `touch` (lila pulsierend), `window` (türkis dauerhaft: SSH-Freigabe-Fenster offen) |
| `window` | optional: `{"label":"SSH Pi","remaining":"12 min"}`, rechts im Footer in Türkis. Fehlt das Feld, wird der Bereich geleert |

Wie die Ansichten aussehen, steht in [FIRMWARE.md](FIRMWARE.md), Abschnitt 7, die LED-Zuordnung in Abschnitt 9.

### Weitere Kommandos

| Nachricht | Wirkung |
|---|---|
| `{"cmd":"beep","pattern":"click"}` | Ton abspielen: `click`, `double`, `long` |
| `{"cmd":"brightness","display":60,"leds":20}` | Helligkeit in Prozent. LEDs werden unabhängig davon **hart auf 20 %** begrenzt |
| `{"cmd":"sound","on":false}` | alle Töne aus, bis `on:true` oder Neustart |
| `{"cmd":"ping"}` | hält die Verbindung wach, keine Antwort |

## Textlängen

Längere Texte werden abgeschnitten, auf dem Display zusätzlich so, dass sie nicht in den rechten Text laufen.

| Feld | Zeichen |
|---|---|
| `header.title` | 32 |
| `header.time`, `lines[].right`, `window.remaining` | 12 |
| `lines[].text` | 40 |
| `lines[].note` | 56 |
| `footer` | 60 |
| `window.label` | 24 |

Festgelegt in [DECISIONS.md](DECISIONS.md) (24.11.2026).
