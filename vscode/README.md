# Leitstand für VS Code

Verbindet VS Code mit der Leitstand-App auf dem Mac. Die App holt das richtige Fenster nach vorn, die Erweiterung wählt darin den Tab und führt die wenigen Befehle aus, für die die Tasten am Gerät stehen.

## Was sie macht

- **Agent-Tasten A1 bis A4:** wählen den Tab einer Claude- oder Gemini-Sitzung, auch wenn mehrere im selben Fenster offen sind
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
