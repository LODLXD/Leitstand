# Changelog

Alle wichtigen Änderungen an der Firmware. Format nach [Keep a Changelog](https://keepachangelog.com/de/1.1.0/), Versionen nach [SemVer](https://semver.org/lang/de/). Die Version oben muss mit `FW_VERSION` in `firmware/src/version.h` übereinstimmen, sonst bricht die CI ab.

## [0.1.0] - 2026-11-24

### Hinzugefügt

- Gerüst: PlatformIO-Projekt für den ESP32-S3 N16R8, Pinbelegung, CI und Releases
- Gerät meldet sich nach dem Start mit `hello` über USB
- Farbumrechnung für das Display (RGB565) und Umlaut-Umwandlung für die ASCII-Schrift, mit Tests ohne Hardware
