# Protokoll Gerät ↔ Mac

Der Leitstand hängt per **nativem USB (USB-CDC)** am Mac. Beide Seiten schicken **eine JSON-Nachricht pro Zeile**, abgeschlossen mit `\n`, UTF-8. Die Baudrate spielt bei USB-CDC keine Rolle, Monitor und Werkzeuge nutzen trotzdem `115200`.

Protokollversion: **3** (steht im `hello`, seit Firmware 0.8.0: Kopplung und signierte Events; 2 seit 0.3.0; Version 1 hatte 10 Tasten mit Nummern). Bei einer inkompatiblen Änderung wird sie hochgezählt, Firmware und Companion werden zusammen angepasst.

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
| `{"evt":"hello","fw":"0.8.0","proto":3,"display":"dwin480x272","paired":true}` | nach dem Start und nach dem Wiedereinstecken von USB. `paired`: das Gerät hat einen Kopplungsschlüssel |
| `{"evt":"paired","ctr":1,"sig":"…"}` | nach `pair`, sobald Bestätigen und Abbrechen 3 s gehalten wurden. Schon mit dem neuen Schlüssel signiert |
| `{"evt":"key","key":"agent","n":2,"press":"short"}` | Taste losgelassen, vorher kürzer als 500 ms gedrückt |
| `{"evt":"key","key":"confirm","press":"long"}` | Taste erreicht 500 ms (nur einmal pro Druck) |
| `{"evt":"knob","delta":1}` | eine Rastung, im Uhrzeigersinn `+1`, dagegen `-1` |
| `{"evt":"knob","press":"short"}` / `"long"` | Drucktaster am Drehrad, gleiche Regeln wie Tasten |

**Tasten:** 14 Stück, benannt statt nummeriert. So bleibt das Protokoll gleich, wenn sich die Verdrahtung ändert.

| `key` | `n` | Taste |
|---|---|---|
| `agent` | 1 bis 4 | Agent-Tasten |
| `slot` | 1 bis 6 | Projekttasten P1 bis P6 |
| `confirm` | (fehlt) | Bestätigen |
| `cancel` | (fehlt) | Abbrechen |
| `pause` | (fehlt) | Pausieren |
| `model` | (fehlt) | Modell auswählen |

Was ein Druck bedeutet, entscheidet der Mac. Die Vorgabe dazu steht in [COMPANION.md](COMPANION.md).

**Ausnahme `critical`:** Solange diese Ansicht angezeigt wird, sendet die Firmware **nur** `key` mit `"key":"cancel"`. Drehrad, ENT, Bestätigen und alle anderen Tasten erzeugen dort kein Event. Der Mac ignoriert sie trotzdem zusätzlich, siehe [SECURITY.md](SECURITY.md). Beim Wechsel in `critical` piept die Firmware selbst einmal `long`.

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
 "agents":[{"color":"#3b82f6","mode":"pulse"},{"color":"#a855f7","mode":"on"},
           {"color":"#f97316","mode":"dim"},{"color":"#ec4899","mode":"off"}],
 "slots":[{"color":"#22c55e","mode":"on"},{"color":"#22c55e","mode":"dim"}],
 "fkeys":"on",
 "window":{"label":"SSH Pi","remaining":"12 min"}}
```

| Feld | Werte |
|---|---|
| `view` | `main`, `preview`, `overview`, `insights`, `mode`, `critical` |
| `header.title`, `header.time` | Text |
| `header.color` | Farbe `#rrggbb` |
| `lines[]` | höchstens 4 Einträge, weitere werden ignoriert |
| `lines[].text`, `.right`, `.note` | Text |
| `lines[].style` | `active`, `alert`, `normal`, `muted`. In `main`/`preview`: `alert` füllt die Zeile mit ihrer Farbe, `active` ist die Auswahl |
| `lines[].bar` | nur `overview`: 0 bis 100 |
| `lines[].color` | `overview`: Balkenfarbe. `main`/`preview`: Farbe der Zeile (Agent oder Projekt) |
| `footer` | Text |
| `side[]` | nur `main`/`preview`: bis zu 3 Einträge `{"text","right"}` für die linke Spalte, z. B. `heute 4:15h`, `Woche 18:40h`, `Modell Opus 5.5` |
| `notice` | nur `main`: `{"text","color"}`, Meldung aus einem anderen Projekt im Footer, mit Quadrat in der Projektfarbe. Ersetzt `footer` |
| `ring.color` | `#rrggbb` |
| `ring.mode` | `solid`, `pulse`, `flash`, `off` |
| `agents[]` | bis zu 4 Einträge `{"color","mode"}`, LEDs der Agent-Tasten |
| `slots[]` | bis zu 6 Einträge `{"color","mode"}`, LEDs der Projekttasten |
| `…mode` | `off`, `dim` (40 %), `on`, `pulse` (Sinus 1,5 s), `blink` (an/aus, 0,5 s) |
| `fkeys` | `off`, `on` (feste Farben: Bestätigen Grün, Abbrechen Rot, Pausieren Gelb, Modell Blau) oder seit Firmware 0.7.0 ein Objekt mit eigenen Farben, z. B. `{"confirm":"#00ff00","pause":"#ffa000","cancel":"#ff0000","model":"#0000ff"}`. Fehlende oder ungültige Einträge behalten die feste Farbe. Immer mit 70 % der Helligkeit |
| `window` | optional: `{"label":"SSH Pi","remaining":"12 min"}`, rechts im Footer in Türkis. Fehlt das Feld, wird der Bereich geleert |

Das frühere Feld `dock` (bis Firmware 0.4.0) gibt es nicht mehr, die Firmware ignoriert es. Fehlende Einträge in `agents` und `slots` bleiben aus, ebenso Einträge ohne gültige Farbe. Die Firmware weiß nicht, was ein Agent oder ein Slot ist: Farbe und Modus bestimmt der Mac. Vorgabe für den Companion:

| Agent | `mode` |
|---|---|
| kein Fenster zugeordnet | `off` |
| Fenster zugeordnet, noch kein Zustand aus Claude Code | `on` |
| nichts zu tun, fertig | `dim` |
| arbeitet | `on` |
| braucht mich | `pulse` |
| Fehler | `blink` |

Die Farbe ist die feste Farbe des Agents (in der App einstellbar) und ändert sich mit dem Zustand nicht. Bei den Slots: das aktive Projekt `on` (Timer läuft) oder `pulse` (gestoppt), die übrigen belegten `dim`, freie Tasten `off`, jeweils in der Projektfarbe.

Wie die Ansichten aussehen, steht in [FIRMWARE.md](FIRMWARE.md), Abschnitt 7, die LED-Zuordnung in Abschnitt 9.

### Weitere Kommandos

| Nachricht | Wirkung |
|---|---|
| `{"cmd":"beep","pattern":"click"}` | Ton abspielen: `click`, `double`, `long` |
| `{"cmd":"brightness","display":60,"leds":100}` | Helligkeit in Prozent. `leds` gilt relativ zur festen Obergrenze der Firmware: 100 % sind 70 % der vollen Leistung (seit 0.6.0, vorher absolut mit Grenze 20 %) |
| `{"cmd":"sound","on":false}` | alle Töne aus, bis `on:true` oder Neustart |
| `{"cmd":"ping"}` | hält die Verbindung wach, keine Antwort |
| `{"cmd":"session","nonce":"<32 hex>"}` | neue Zufallszahl für diese Verbindung, der Zähler beginnt neu. Schickt der Mac nach jedem `hello` |
| `{"cmd":"pair","key":"<64 hex>"}` | neuer Kopplungsschlüssel. Das Gerät zeigt den Code (Ansicht `pairing`, nur lokal) und übernimmt ihn erst nach 3 s Bestätigen + Abbrechen. Verfällt nach 60 s |

## Signierte Events (seit Protokoll 3)

Ist das Gerät gekoppelt und hat ein `session` bekommen, hängt es an jedes Event (`key`, `knob`, `paired`) zwei Felder an, in dieser Reihenfolge am Ende:

```json
{"evt":"key","key":"confirm","press":"short","ctr":1,"sig":"3d711ee21822bfb17e5c6130646ed2b9"}
```

- `ctr`: Zähler dieser Verbindung, beginnt bei 1 und steigt mit jedem Event.
- `sig`: die ersten 16 Byte von HMAC-SHA256 als Hex. Schlüssel ist der Kopplungsschlüssel, Nachricht ist die Zufallszahl aus `session` als kleingeschriebenes Hex, direkt gefolgt von der Zeile **genau so, wie sie gesendet wird, bis vor `,"sig":`**. Der Mac prüft also die empfangenen Bytes und baut kein JSON nach.
- Gekoppelt, aber noch ohne `session`, sendet das Gerät keine Events.
- Der Mac nimmt mit Kopplungsschlüssel nur Events mit gültiger Signatur und höherem Zähler an, siehe [SECURITY.md](SECURITY.md). `hello` ist nicht signiert, es startet nur die Verbindung.

Beispiel zum Nachrechnen (in beiden Testsuiten): Schlüssel `000102…1f`, Zufallszahl `000102…0f`, Zeile wie oben ergibt `3d711ee21822bfb17e5c6130646ed2b9`. Der Code zum Vergleichen beim Koppeln ist HMAC-SHA256(Schlüssel, `leitstand-pairing-code`), die ersten 4 Byte als Zahl modulo 1 000 000, angezeigt als `811 702`.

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
