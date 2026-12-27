# Entscheidungen

Kurz und datiert. Neue Einträge oben. Wer eine Entscheidung ändert, schreibt einen neuen Eintrag und verweist auf den alten.

## 2026-12-05: In VS Code nur die Erweiterung, die App tippt nie

Ersetzt den Notweg aus „Tasten am Mac“ (30.11.2026), Claude-Tabs über die Editor-Liste (Cmd+P, „edt “) zu wählen.

- **Warum:** Der Notweg sprang an, sobald ein Tab nicht sofort gefunden wurde, und beim Beenden eines Projekts mit seinen Programmen. Er holte jedes VS-Code-Fenster nach vorn, tippte und drückte Escape. Fenster sprangen, und mit wachsenden Fenstertiteln (Profil, App-Name, gekürzte Claude-Namen) traf er fast immer.
- **Entscheidung:** Alles innerhalb von VS Code macht die Leitstand-Erweiterung: den vorderen Tab melden, Tabs zeigen und schließen, Fenster schließen. Die App holt nur noch das Fenster nach vorn. Fehlt die Erweiterung, sagt die Taste das, statt zu tippen.
- **Projektfarben:** Die Farbe des VS-Code-Profils gilt auch für das Projekt am Leitstand, aufgehellt für die LEDs. Wer im Leitstand eine andere Farbe wählt, bekommt beim nächsten Verbinden des Fensters wieder die Profilfarbe. Bewusst so: eine Farbe pro Profil überall.

## 2026-12-05: Die App wartet beim Start nicht auf den Schlüsselbund

Ergänzt „Kopplung, signierte Tastendrücke“ (2026-12-02). Noch mit Noah abzustimmen.

- **Warum:** macOS bindet den Schlüsselbund-Eintrag zusätzlich an genau einen Build der App (Partition `cdhash:…`). Ohne Team-ID von Apple gibt es keine stabile Partition, darum fragt macOS nach **jedem Update** mit dem Mac-Passwort, auch nach „Immer erlauben“. Bisher hat die App beim Start auf diesen Dialog gewartet und sich so lange nicht mit dem Gerät verbunden. Das sah aus, als sei der Leitstand kaputt.
- **Jetzt:** Die App liest den Schlüssel im Hintergrund und verbindet sofort. Bis er da ist, gilt das Gerät als **ungekoppelt**: Tasten und Drehrad werden ungeprüft angenommen, Freigaben für Claude Code gehen nicht, Ablehnen schon. Am Display steht „Schluesselbund am Mac erlauben“, in den Einstellungen ein Hinweis. Sobald der Schlüssel da ist, prüft der Mac die Signaturen auch für die laufende Verbindung.
- **Preis:** In dieser Zeit könnte ein fremdes Gerät an USB Projekte wechseln, Timer stoppen oder Fenster öffnen, aber nichts freigeben. Wie vor der Kopplung.
- **Vorrang:** Koppeln oder Entkoppeln in der Wartezeit gewinnt, ein später gelieferter alter Schlüssel wird verworfen.
- **Später:** Mit einem Apple-Entwicklerkonto (Team-ID) bleibt die Freigabe über Updates erhalten, dann fragt macOS nur noch einmal.

## 2026-12-02: Kopplung, signierte Tastendrücke, Freigaben am Gerät

Mit Noah abgesprochen. Ersetzt „Die Firmware speichert keine Schlüssel und keine Geheimnisse“ (SECURITY.md, FIRMWARE.md).

- **Warum:** Tastendrücke kommen unsigniert über USB, jedes Gerät an der Leitung könnte sich als Leitstand ausgeben. Jede Regel, welche Claude-Freigaben dafür „harmlos genug“ wären, hatte Lücken (Code in Tests und Commit-Hooks, Git-Einstellungen, symbolische Links). Darum gab das Gerät seit PR #24 gar nichts mehr frei.
- **Kopplung:** Der Mac erzeugt einen Schlüssel, das Gerät übernimmt ihn nur nach 3 s Bestätigen + Abbrechen, beide zeigen denselben Code. Mac: Schlüsselbund. Gerät: NVS, bewusst noch nicht eFuse, weil die nur sechs Plätze hat und endgültig ist.
- **Signiert wird jedes Event**, nicht nur Bestätigen: HMAC-SHA256 über eine Zufallszahl pro Verbindung und einen Zähler. Gekoppelt ignoriert der Mac alles Unsignierte, auch Drehrad und Projekttasten. Ein fremdes Gerät kann so keine Fenster wechseln oder Timer stoppen.
- **Eigenes SHA-256/HMAC in der Firmware** statt mbedTLS: läuft in `env:native` mit, beide Seiten haben dieselben Testwerte.
- **Freigaben gekoppelt:** Alltag im Projekt am Gerät (lesen, ändern, committen, testen, bauen), der Rest am Mac. Die schweren Aktionen kommen später mit YubiKey dazu.
- Firmware 0.8.0, Protokoll 3, Mac-App 0.4.0.

## 2026-11-30: Projekttasten, Agents je Projekt, Fenster statt Aktionen

Ersetzt „Belegbare Tasten sind immer projektbezogen“ und die Agent-Tasten aus COMPANION.md (Festgelegt am 25.11.2026).

- **P1 bis P6 sind Projekte**, nicht mehr Aktionen des aktiven Projekts. Kurz: wechseln (Timer startet) und die Fenster des Projekts nach vorn holen, die App zeigt seine Seite. Beim aktiven Projekt: Timer stoppen oder starten. Die Aktionstasten mit Vorlagen (Öffnen, Befehl, Ein/Aus, Status) fallen weg, Drehrad und Projekttasten reichen zum Wechseln.
- **Lang drücken heißt belegen oder lösen.** Freie Projekttaste: das vordere Fenster (jede App) wird ein neues Projekt. Belegte: Auswahl am Display mit dem Rad (vorderes Fenster dazu, Projekt beenden, beenden und Programme schließen). Freier Agent: bekommt das vordere Fenster. Belegter: entkoppeln. Beenden heißt: Timer stoppen, Taste frei, Fenster und Agents vergessen; Projekt und Zeiten bleiben.
- **Agents gehören zu einem Projekt.** Jedes Projekt hat eigene A1 bis A4, die Projekttaste holt sie mit nach vorn. Freie Agents leuchten nicht, wie freie Projekttasten.
- **Modell-Taste:** kurz ein neues VS-Code-Fenster im ersten Ordner des aktiven Projekts, lang die Modellwahl.
- **Fenster per Titel:** Die App findet Fenster über AppleScript und System Events am Titel, bei VS Code auch am Ordner. Fenster auf anderen Schreibtischen über das Fenster-Menü der App, Claude-Sitzungen in Tabs über die Editor-Liste von VS Code („edt “, kurz über die Zwischenablage). Ändert sich ein Titel ganz, muss man neu zuordnen. Eine stabile Kennung für Fenster gibt macOS nicht her.
- **Bedienungshilfen und Signatur:** Ohne die Freigabe liefert macOS keine Fenstertitel, die App meldet das am Display statt leere Fenster zu speichern. Ad-hoc signierte Builds verlieren die Freigabe bei jedem Update, darum signiert `scripts/install-local.sh` mit einem lokalen Zertifikat, falls vorhanden (COMPANION.md).
- **Farben** für Agents und untere Tasten stellt man in der App ein (Firmware 0.7.0 nimmt sie über `fkeys` an), Projekte behalten ihre Projektfarbe.

## 2026-11-29: LED-Reihenfolge und Helligkeit am Gerät festgelegt

- **Reihenfolge wie verdrahtet:** Die 14 Tasten-LEDs hängen in Schlangenlinie an GPIO 47: A1, A2, P1, P2, P3, P6, P5, P4, A4, A3, Bestätigen, Pausieren, Abbrechen, Modell. Statt die Kabel umzulöten, kennt die Firmware die Plätze über eine Tabelle in `config.h`. Der Ring ist noch nicht angeschlossen und kommt ans Ende (14 bis 25).
- **70 % statt 20 %:** 20 % war am Gerät zu dunkel. Sicher bleibt es durch die zweite Grenze: FastLED begrenzt die LEDs auf 400 mA und dimmt alle gleichmäßig, wenn es mehr würde. Die 14 Tasten-LEDs in ihren Farben brauchen bei 70 % etwa 280 mA. Mit dem Ring greift die Bremse bei viel Weiß. Ersetzt die 20-%-Grenze aus FIRMWARE.md und dem Eintrag zum Strom vom 25.11.
- **`leds` relativ zur Grenze:** So bleibt der Regler in der Mac-App über die ganze Breite nutzbar. 100 % sind 70 %.
- **Untere Tasten 70 % statt 40 %** der Helligkeit: Bei 40 % sahen die Farben blass aus, Gelb wirkte wie Orange.
- **Satte LED-Farben statt Bildschirmpalette** für die unteren Tasten, dazu FastLED-Farbkorrektur `TypicalLEDStrip` für alle LEDs. Mit `#22C55E` und Co. sah Grün hellblau und Rot pink aus, weil Grün und Blau der WS2812B viel heller leuchten als Rot.
- **Kein Pegelwandler eingebaut:** Die erste LED bekommt das 3,3-V-Signal direkt vom ESP, mit 220 Ω in der Leitung. Das reicht im Moment. Der 74AHCT125 aus der Planung bleibt empfohlen, falls A1 unzuverlässig wird.

## 2026-11-29: Kein Dock, der Stick steckt am MacBook

- **Der Sicherheitsschlüssel steckt an einer eigenen Buchse am MacBook**, nicht mehr in einem Dock am Leitstand. Der Kostenaufwand für das Dock (Mechanik, Platz im Gehäuse, zwei LEDs mit Verdrahtung) stand in keinem Verhältnis zu seiner Funktion: Der Stick war nie mit dem ESP verbunden, das Dock wäre nur eine Ablage mit Anzeige gewesen.
- **Folgen:** Firmware 0.5.0 ohne Dock-LEDs und ohne Feld `dock`, 26 statt 28 LEDs. Die Agent-LEDs rücken auf 22 bis 25. Protokollversion bleibt 2, weil ein noch gesendetes `dock` einfach ignoriert wird.
- **Am Ablauf ändert sich nichts:** Kritische Freigaben gehen weiterhin nur über den Stick, geprüft vom Mac. Das Gerät zeigt sie mit der Ansicht `critical` und dem Ton `long` an. Ersetzt den Teil zum Dock im Eintrag vom 24.11. (Sicherheitsschlüssel).

## 2026-11-26: Tasten verdrahtet und geprüft

- **Pins aus dem Eintrag vom 25.11. am Gerät bestätigt.** Alle 14 Tasten melden kurz und lang jeweils genau ein Event, `config.h` bleibt unverändert. Anordnung in [FIRMWARE.md](FIRMWARE.md), Abschnitt 3.
- **Untere Reihe:** am Gerät liegen die Tasten in der Reihenfolge Bestätigen, Pausieren, Abbrechen, Modell. So gewollt und belassen.
- **Direkter Anschluss statt Matrix.** Die Pins reichen für alles Geplante, es braucht keine Dioden, und ein Fehler betrifft immer nur eine Taste. Eine Matrix lohnt erst bei deutlich mehr Tasten oder wenn Pins knapp werden (frei sind noch 1 und 2).

## 2026-11-25: Mac-App mit Tauri statt Hammerspoon

- Die App braucht eine richtige Oberfläche (Projekte, Zeiten korrigieren, Auswertung). Das ist in Hammerspoon mühsam. Tauri: Kern in Rust, Oberfläche in React und TypeScript wie Aarons PWAs, klein genug, um dauernd zu laufen.
- Vorbild timeBuzzer, aber lokal ohne Konto und Cloud. Plan und Meilensteine C1 bis C7 in [COMPANION.md](COMPANION.md).

## 2026-11-25: Geteilte Hauptansicht und Bedienung am Rad (0.4.0)

- **Entwurf C** von vier Varianten gewählt: links Projekt, Uhr und Werte, rechts die 4 Agents des aktiven Projekts. Linke Spalte 152 px, Trennlinien 2 px und heller. Meldungen aus anderen Projekten unten mit Projektfarbe.
- **Projekt = Rahmen, Agents arbeiten darin.** Mit dem Projekt wechseln die Agents rechts, die 4 Agent-Tasten und die 6 Projekttasten.
- **Rad:** Drehen öffnet die Projektliste, das aktive Projekt läuft beim Blättern weiter. Kurz drücken stoppt oder startet den Timer, in der Liste wechselt es das Projekt. Lang drücken springt zum Projekt aus der Notiz. Übersichten gehören auf den Mac.
- **Drehrichtung umgedreht** (`ENC_REVERSE`), am Gerät geprüft. Pro Rastung 4 Schritte, passt.
- **Neue Felder `side` und `notice`** statt die alten Felder umzudeuten. Alte Firmware ignoriert sie, darum bleibt es Protokoll 2.
- **Schrift JetBrains Mono** (OFL) als Datei fürs Display gewählt und am Gerät eingespielt, siehe [DISPLAY-FONT.md](DISPLAY-FONT.md). Die Firmware ändert sich dafür nicht. Die Karte muss FAT32 mit 4-KB-Blöcken sein, FAT16 wurde nicht gelesen.

## 2026-11-25: Neues Tastenlayout (Protokoll 2, Firmware 0.3.0)

Aus den Entscheidungen in [COMPANION.md](COMPANION.md) (25.11.2026).

- **14 Tasten statt 10:** 4 Agents, 6 belegbar, 4 unten (Bestätigen, Abbrechen, Pausieren, Modell). ✎ Korrektur entfällt.
- **Tasten mit Namen** (`"key":"agent","n":2`) statt Nummern. Die Zuordnung zu Pins steht nur in `config::KEYS`.
- **Bestehende Verdrahtung bleibt gültig.** Slots 13 bis 18, Bestätigen 21, Abbrechen 39 (vorher ✗), Pausieren 40 (vorher ✎), Modell 41 (vorher MODE). Agents an 10, 11, 12, 42 aus der Reserve. Die 4 Agent-LEDs hängen am Ende der Kette (24 bis 27). **Annahme**, am Gerät noch nicht verdrahtet: Wer anders verdrahtet, ändert nur `config.h`.
- **`agents` und `slots` als `{"color","mode"}`.** Das Gerät kennt keine Agent-Zustände mehr, nur Farbe und Modus (`off`, `dim`, `on`, `pulse`, `blink`). Was ein Zustand bedeutet, entscheidet der Mac. Die alten Zustandsnamen (`"working"` usw.) gelten als ungültig und bleiben aus.
- **Strom:** 28 LEDs bei Weiß und 20 % ziehen etwa 340 mA, unter dem Limit von 400 mA.

## 2026-11-24: Erster Test am Gerät

- **Ausrichtung `0`.** Mit `1` (Annahme aus FIRMWARE.md) stand das Bild hochkant und war rechts abgeschnitten, weil Marlin das Panel genau damit hochkant betreibt. Das Panel ist von Haus aus quer, `0` passt. `2` wäre quer und um 180° gedreht.
- **Eigene Build-Umgebung `leitstand-xmc-a` für unser Board.** Auf dem ESP32-S3-Board (Nachbau, verkauft als N16R8) sitzt ein Flash-Chip XMC XM25QH128A (JEDEC-ID `20 70 18`). Der Bootloader von ESP-IDF (seit v4.4) erkennt XMC am Code `0x20`, akzeptiert danach aber nur die C-Serie und startet sonst endlos neu (`XMC flash startup fail`). `scripts/xmc_a_bootloader.py` patcht im mitgelieferten Bootloader nur die Funktion `bootloader_flash_xmc_startup`, sodass sie sofort `ESP_OK` liefert, und prüft vorher, ob an der Stelle der erwartete Code steht. Der Chip kann außerdem kein QIO (`Failed to set QIE bit`), darum läuft diese Umgebung in DIO. Die Standard-Umgebung `leitstand` bleibt für Original-Boards unverändert. Die CI baut beide.
- **USB-Empfangspuffer 4096 Byte.** Der Arduino-Core puffert über USB nur 256 Byte und verwirft bei vollem Puffer den Rest eines Pakets. Ein `state` hat etwa 700 Byte, am Gerät kam er deshalb teils kaputt an, und das Gerät fiel auf „Nicht verbunden“. Jetzt passen zwei volle Zeilen hinein.
- **Display an GPIO 8/9, nicht an den Pins mit der Beschriftung TX/RX.** Die beschrifteten Pins sind GPIO 43/44 (UART0) und hängen am USB-Chip der COM-Buchse. Beim ersten Anschluss steckten die Adern dort, das Display hat dann geantwortet, aber nicht an den vorgesehenen Pins.

## 2026-11-24: Festlegungen beim Bau der UI (0.2.0)

Punkte, die FIRMWARE.md offen ließ oder die sich beim Bauen ergeben haben. Alle änderbar.

- **Fehlende Felder im `state` bekommen Standardwerte**, sie behalten nicht den alten Wert. Ein `state` beschreibt das Gerät vollständig, das macht das Verhalten vorhersehbar. Unbekannte Werte (z. B. `"view":"warp"`) gelten wie fehlende.
- **Vier Zeilen rücken zusammen.** Vier Zeilen mit Notiz passen mit 54 px Abstand nicht über den Footer (die letzte endet bei y=272). Bis drei Zeilen gilt FIRMWARE.md (y=70, Abstand 54), bei vier: y=64, Abstand 44.
- **Längste Zeile vom Mac: 2048 Byte.** Längere Zeilen werden komplett verworfen, nicht abgeschnitten. Ein voller `state` hat etwa 700 Byte.
- **Kein `pong`.** `ping` hält nur die Verbindung wach. Ob der Mac das Gerät hört, sieht er an den Events und am `hello`.
- **Offline:** Ring 5 % weiß, alle anderen LEDs aus, weil alte Agent-Zustände sonst falsch informieren.
- **Flash:** Der Ring leuchtet 300 ms in der Flash-Farbe und kehrt dann zu Farbe und Modus von vorher zurück. Ein weiterer `state` mit demselben Flash löst keinen neuen aus.
- **Neu zeichnen:** Ändert sich in einer Zeile genau ein Text, wird nur er neu gezeichnet, mit Hintergrund und mit Leerzeichen auf die alte Länge aufgefüllt. Bei mehreren Änderungen oder neuem Aufbau wird der Bereich neu gezeichnet. Andere Ansicht oder Zeilenzahl: ganzes Bild.
- **UART1 mit 4 KB Sendepuffer.** Ein ganzes Bild passt hinein, Zeichnen wartet also nie auf die Leitung. Ist weniger als die Hälfte frei, verschiebt sich das Zeichnen um einen Schleifendurchlauf.
- **Ausrichtung `1` (90°) als Startwert**, Piepser als aktiver Piepser. Beides muss am echten Gerät geprüft werden (`config.h`).
- Trennlinien unter dem Header und über dem Footer in `#252C34`. `·` wird auf dem Display zu `-`.
- Eigene Quelldateien dürfen nicht wie Header von Bibliotheken heißen: FastLED bringt selbst eine `color.h` mit, darum heißt unsere `color_util.h`.

## 2026-11-24: Sicherheitsschlüssel, Schutz in `critical`

- In `critical` sendet die Firmware **nur** ✗ (Taste 8). Drehrad, ENT, ✓ und die übrigen Tasten erzeugen dort kein Event. Das ersetzt die frühere Regel aus "Das Gerät ist dumm", nach der nur der Mac filtert: Kritische Freigaben gehen ausschließlich über den Stick, und doppelt hält besser.
- Beim Wechsel in `critical` piept die Firmware selbst einmal `long`.
- Neuer Dock-Zustand `window` (türkis `#14B8A6`, dauerhaft) und optionales Feld `window` im `state` für ein offenes SSH-Freigabe-Fenster.
- Die Firmware erkennt den Stick nicht und speichert keine Schlüssel oder Geheimnisse.

## 2026-11-24: Versionen fest, PlatformIO von Hand aktualisieren

`platformio.ini` nennt Plattform und Bibliotheken mit **exakter Version** (z. B. `platformio/espressif32@8.0.0`), nicht wie in FIRMWARE.md mit `^7` bzw. ohne Version. Grund: Jeder Build, lokal und in der CI, nutzt dieselbe Toolchain. Ein stilles Update kann sonst das Display-Timing oder den USB-Treiber ändern. **Renovate kennt PlatformIO nicht**, darum werden diese Versionen von Hand aktualisiert. Renovate hält nur GitHub Actions und PlatformIO selbst (`requirements-ci.txt`) aktuell.

## 2026-11-24: Sprache

Code (Firmware, Skripte), Bezeichner, Kommentare und Commit-Nachrichten auf **Englisch** (wie in FIRMWARE.md vorgegeben), auch in Workflows, Job- und Schrittnamen und `renovate.json`. README, `docs/`, CHANGELOG, Issue- und PR-Vorlagen und SECURITY.md auf **Deutsch** mit kurzem englischem Absatz im README.

## 2026-11-24: Lizenz MIT (Aaron und Noah)

Der Leitstand ist ein Werkzeug für uns selbst. MIT hält Weitergabe einfach. Voraussetzung: kein fremder GPL-Code im Repo (siehe DWIN-Treiber).

## 2026-11-24: Annahmen aus FIRMWARE.md, Abschnitt 0

Vorläufig festgelegt, änderbar:

- **Display quer, 480 × 272.**
- **Piepser an**, drei Muster (`click`, `double`, `long`), per `sound` abschaltbar.
- **Drehrad lang drücken = Übersicht** (Tag/Woche/Monat), kein Einstellungsmenü.
- **Eigener DWIN-Treiber.** Marlin (GPL) nur als Referenz lesen, keinen Code kopieren.

## 2026-11-24: Das Gerät ist dumm

Keine Projektlogik, Zeiten oder Menüs im ESP, alles entscheidet der Mac. Ausnahmen: Ansichten `boot` und `offline`. Grund: Die Firmware soll man selten flashen müssen.

## 2026-11-24: Natives USB statt UART-Brücke

Verbindung zum Mac über das native USB des ESP32-S3 (Buchse "USB"). UART0 (GPIO 43/44, Buchse "COM") bleibt frei, weil dort Boot-Meldungen landen, die das JSON-Protokoll stören würden.
