# Sicherheit

## Unterstützte Versionen

Nur der aktuelle Stand auf `main` bekommt Korrekturen.

## Sicherheitslücke melden

Bitte **nicht** als öffentliches Issue.

Vertraulich über **Security → Report a vulnerability** in diesem Repo ([direkt zum Formular](https://github.com/LODLXD/Leitstand/security/advisories/new)).

Hilfreich sind: Firmware-Version (steht im `hello`), welcher Teil betroffen ist, Schritte zum Nachstellen und was ein Angreifer damit erreichen könnte.

## Bekannte Grenzen

Das ist keine Lücke, sondern dokumentiert:

- **Tastendrücke sind nur gekoppelt abgesichert.** Gekoppelt signiert das Gerät jedes Event (HMAC-SHA256 mit Zufallszahl pro Verbindung und Zähler), der Mac nimmt dann nichts Unsigniertes an. Ungekoppelt, und kurz nach dem Start der App, bis macOS den Schlüssel aus dem Schlüsselbund herausgibt, werden Events ungeprüft angenommen. Das Gerät gibt dann nichts frei.
- **Die Richtung Mac zum Gerät ist nicht signiert.** Wer sich am USB als Mac ausgibt, kann beliebige Inhalte anzeigen lassen. Ein fremdes Gerät kann die Verbindung stören, aber gekoppelt nichts auslösen.
- **Kritisches gibt nur der Mac frei.** `git push`, Merges, `sudo`, `ssh` und alles außerhalb des Projekts gehen nie über das Gerät allein. SSH öffnet sich nur mit Berührung am YubiKey. Siehe [docs/SECURITY.md](docs/SECURITY.md).
- **Kein Netzwerk.** WLAN und Bluetooth bleiben aus. Das Gerät ist nur per USB erreichbar.
- **Die Firmware speichert genau ein Geheimnis:** den Kopplungsschlüssel im NVS (seit 0.8.0). Wer das Gerät in der Hand hat, kann ihn aus dem Flash lesen und dann signieren. Neu koppeln ersetzt ihn auf beiden Seiten. Den YubiKey prüft nur der Mac.
