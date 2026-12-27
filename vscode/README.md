# Leitstand für VS Code

Verbindet VS Code mit der Leitstand-App auf dem Mac. Die App holt das richtige Fenster nach vorn, alles innerhalb von VS Code macht die Erweiterung: den Tab wählen, Tabs und Fenster schließen und die wenigen Befehle, für die die Tasten am Gerät stehen. Die App tippt nie in VS Code.

## Was sie macht

- **Agent-Tasten A1 bis A4:** lang drücken merkt sich den Tab, der vorne ist (die Erweiterung meldet ihn). Kurz drücken wählt ihn wieder, auch wenn mehrere im selben Fenster offen sind oder Claude den Namen mit „…“ gekürzt hat
- **Projekt beenden mit Programmen:** schließt die Tabs der Agents und die Fenster des Projekts
- **Projektfarbe:** meldet die Farbe des Profils (Statusleiste aus `workbench.colorCustomizations`), das Projekt am Leitstand übernimmt sie
- **A4 (Prüfen):** öffnet einen neuen Chat mit Gemini in Antigravity und legt die Prüfanfrage in die Zwischenablage. Antigravity nimmt keinen Text per Befehl an, darum einfügen und abschicken
- **Bestätigen und Abbrechen:** nehmen vorgeschlagene Änderungen von Claude oder Gemini an oder lehnen sie ab
- **Modell-Taste:** öffnet einen neuen Chat mit Claude

Befehle einer Erweiterung, die nicht installiert ist, werden übersprungen.

## Sicherheit

Jedes VS-Code-Fenster verbindet sich über einen Unix-Socket (`~/.leitstand/bridge.sock`), den nur der eigene Benutzer öffnen kann. Die Erweiterung nimmt nur die festen Aktionen aus `src/extension.ts` an, keine beliebigen Befehle. Ohne laufende App versucht sie es alle 3 Sekunden neu und tut sonst nichts.

## Installieren

Am einfachsten zusammen mit der App: `companion/scripts/install-local.sh` baut die Erweiterung und installiert sie mit `code --install-extension`. Danach offene VS-Code-Fenster einmal neu laden.

Von Hand:

```sh
cd vscode
npm ci
npm run package                  # baut leitstand-vscode.vsix
code --install-extension leitstand-vscode.vsix --force
```

Mehr zu den Tasten am Mac und zu VS Code in [docs/COMPANION.md](../docs/COMPANION.md).
