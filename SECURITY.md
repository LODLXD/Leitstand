# Sicherheit

## Unterstützte Versionen

Nur der aktuelle Stand auf `main` bekommt Korrekturen.

## Sicherheitslücke melden

Bitte **nicht** als öffentliches Issue.

- Solange das Repo privat ist: direkt an Aaron oder Noah wenden.
- Sobald es öffentlich ist: vertraulich über **Security → Report a vulnerability** in diesem Repo.

Hilfreich sind: Firmware-Version (steht im `hello`), welcher Teil betroffen ist, Schritte zum Nachstellen und was ein Angreifer damit erreichen könnte.

## Bekannte Grenzen

Das ist keine Lücke, sondern dokumentiert:

- **Die USB-Verbindung ist nicht abgesichert.** Wer am USB des Geräts hängt, kann beliebige Events schicken und beliebige Inhalte anzeigen lassen. Darum reicht kein Event vom Gerät, um etwas Kritisches freizugeben. Das geht nur über den Sicherheitsschlüssel, siehe [docs/SECURITY.md](docs/SECURITY.md).
- **Kein Netzwerk.** WLAN und Bluetooth bleiben aus. Das Gerät ist nur per USB erreichbar.
- Die Firmware speichert nichts im Flash (höchstens später die Helligkeit), insbesondere **keine Schlüssel oder Geheimnisse**. Den Sicherheitsschlüssel prüft nur der Mac.
