# Eigene Schrift auf dem Display

Das DWIN-Display hat seine Schriften im eigenen Speicher. Die Firmware wählt nur die Größe (6×12 bis 32×64), nicht die Schrift. Eine andere Schrift kommt darum nicht per Firmware aufs Gerät, sondern als Datei per microSD-Karte direkt ins Display.

Gewählt: **JetBrains Mono** (Medium, ohne Ligaturen), Lizenz SIL Open Font License 1.1, siehe [tools/font/OFL.txt](../tools/font/OFL.txt).

**Am Gerät eingespielt am 25.11.2026, läuft.** Das Einspielen überschreibt die eingebaute Schrift. Die Originaldatei lässt sich aus dem Display nicht auslesen.

## Datei bauen

```sh
cd tools/font
python3 -m venv .venv && .venv/bin/pip install -r requirements.txt
.venv/bin/python build_hzk.py
```

Ergebnis in `tools/font/build/`:

- `DWIN_SET/0T5UIC1.HZK`: die Schriftdatei (125 440 Byte)
- `font-preview.png`: alle 10 Größen, aus der fertigen Datei zurückgelesen

Aufbau der Datei: für jede Größe der Reihe nach (6×12, 8×16, 10×20, 12×24, 14×28, 16×32, 20×40, 24×48, 28×56, 32×64) die 128 ASCII-Zeichen, jedes Zeichen Zeile für Zeile von oben, pro Zeile so viele Bytes, wie die Breite braucht, linkes Pixel im höchsten Bit. Abgeleitet aus Marlins Generator (`buildhzk.py`, GPL, nur gelesen, kein Code übernommen).

## Aufs Display spielen

1. microSD-Karte mit **FAT32** und 4096 Byte pro Block formatieren. Am Mac geht das ohne Administratorrechte, bei einer Karte bis 8 GB ergibt das automatisch 4-KB-Blöcke (vorher mit `diskutil list` die richtige Partition suchen):
   ```sh
   diskutil eraseVolume FAT32 LEITSTAND /dev/diskNs1
   ```
   **Geprüft:** Mit FAT16 und 32-KB-Blöcken hat das Display die Karte nicht gelesen.
2. Den Ordner `DWIN_SET` (nur mit `0T5UIC1.HZK` darin) ins Hauptverzeichnis der Karte kopieren. Die versteckte Begleitdatei `._0T5UIC1.HZK`, die macOS anlegt, hat nicht gestört.
3. Display ausschalten (USB vom ESP ziehen), Karte in den Schacht auf der Rückseite der Display-Platine stecken, wieder einschalten.
4. Der Bildschirm wird blau (Einspielen) und dann rot (fertig). Ausschalten, **Karte ziehen**, einschalten. Bleibt die Karte drin, spielt das Display die Schrift bei jedem Start neu ein.

## Warum nicht über die serielle Leitung

Laut Handbuch (T5UIC1 Kernel Application Guide, Abschnitt 3 „SD/SDHC interface“) kommen Schriften und Bilder nur über die SD-Karte ins Display. Über die serielle Leitung lassen sich nur ein 32-KB-Zwischenspeicher, 16 KB Datenspeicher (`0x31`, `0x32`) und Bilder (`0x33`) schreiben, nicht der Schriftspeicher (384 KB). Auslesen lässt sich der Schriftspeicher auch nicht.

## Zurück zur Originalschrift

Vorher die Originaldateien sichern: Das Display-Update von Creality für den Ender 3 V2 enthält einen Ordner `DWIN_SET`. Ob die Originalschrift darin liegt, ist nicht geprüft. Alternativ gibt es Marlins Schrift für dieses Display als Datei, verlinkt in [Marlin PR #22211](https://github.com/MarlinFirmware/Marlin/pull/22211).

## Grenzen

- Nur ASCII 0 bis 127, also weiter `ae oe ue ss` statt Umlauten. Umlaute wären möglich, wenn die Firmware sie auf freie Plätze (0 bis 31) legt und die Datei dort die Zeichen enthält. Erst sinnvoll, wenn die Schrift am Gerät läuft.
- Die Vorschau (`tools/preview.sh`) zeichnet weiter mit einer Ersatzschrift.

Quellen: [T5UIC1 Kernel Application Guide (englisch)](https://github.com/ihrapsa/T5UIC1-DWIN-toolset/blob/main/T5UIC1.Kernel.Application.Guide-en-v2.0%28translated%29.pdf), [Display-Update per SD-Karte](https://github.com/mriscoc/Ender3V2S1/wiki/How-to-update-the-display), [Hinweise zur Schriftdatei](https://cr6community-support-team.gitbook.io/cr6comm-touchscreen-refactored-firmware-docs/installation-guidelines/flashing-help), [T5UIC1-Werkzeuge](https://github.com/ihrapsa/T5UIC1-DWIN-toolset).
