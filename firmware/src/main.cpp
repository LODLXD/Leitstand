// Leitstand firmware (ESP32-S3)
//
// M0 scaffold: announces itself over USB. Display (M1), inputs (M2), LEDs and
// beeper (M3) and the protocol (M4) follow, see docs/ROADMAP.md.

#include <Arduino.h>

#include "version.h"

namespace {

void sendHello() {
  // One JSON object per line, see docs/PROTOCOL.md
  Serial.print("{\"evt\":\"hello\",\"fw\":\"" FW_VERSION "\",\"proto\":");
  Serial.print(PROTO_VERSION);
  Serial.print(",\"display\":\"dwin480x272\"}\n");
}

}  // namespace

void setup() {
  Serial.begin(115200);
  // Not waiting for the host on purpose: nothing may block. Re-sending hello
  // after the host (re)connects is part of M5.
  sendHello();
}

void loop() {}
