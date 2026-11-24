// Leitstand firmware (ESP32-S3)
//
// Thin hardware layer: moves bytes between USB, the DWIN display, the LED
// chain and the beeper. All decisions live in Device (device.h) and are tested
// without hardware. Inputs (keys, encoder) follow in M2, see docs/ROADMAP.md.

#include <Arduino.h>
#include <FastLED.h>

#include "config.h"
#include "device.h"
#include "dwin.h"
#include "line_reader.h"
#include "protocol.h"
#include "ui.h"
#include "version.h"

namespace {

class DisplaySink : public dwin::ByteSink {
 public:
  void write(const uint8_t* data, size_t len) override { Serial1.write(data, len); }
};

DisplaySink displaySink;
dwin::Encoder display(displaySink);
dwin::HandshakeMatcher handshake;
ui::Renderer renderer;
ui::Screen screen;
Device device;
LineReader<config::LINE_BUFFER> usbLines;
CRGB pixels[config::LED_COUNT];

bool displayReady = false;
bool redrawPending = false;  // display (re)connected: draw everything once
uint32_t lastLedShow = 0;
constexpr uint32_t kLedFrameMs = 16;  // about 60 updates per second is plenty
uint32_t lastHandshake = 0;
bool hostConnected = false;
bool beeperOn = false;

void sendHello() {
  char line[96];
  const size_t length = protocol::formatHello(line, sizeof(line), FW_VERSION, PROTO_VERSION);
  if (length > 0) Serial.write(reinterpret_cast<const uint8_t*>(line), length);
}

// The display may answer late or be plugged in after boot: keep asking every
// second until it says OK, then set it up and draw everything.
void serviceDisplayLink(uint32_t now) {
  while (Serial1.available() > 0) {
    if (handshake.feed(static_cast<uint8_t>(Serial1.read())) && !displayReady) {
      displayReady = true;
      display.rotation(static_cast<dwin::Rotation>(config::DWIN_ROTATION));
      display.backlight(config::DWIN_DEFAULT_BACKLIGHT);
      renderer.invalidate();
      redrawPending = true;
    }
  }
  if (!displayReady && now - lastHandshake >= config::DWIN_HANDSHAKE_RETRY_MS) {
    lastHandshake = now;
    handshake.reset();
    display.handshake();
  }
}

void serviceUsb(uint32_t now) {
  // HWCDC reports whether a host has the port open; greet on every new open
  const bool connected = static_cast<bool>(Serial);
  if (connected && !hostConnected) sendHello();
  hostConnected = connected;

  while (Serial.available() > 0) {
    const char* line = usbLines.feed(static_cast<char>(Serial.read()));
    if (line != nullptr) device.handleLine(line, now);
  }
}

void serviceScreen() {
  uint8_t level;
  if (displayReady && device.takeBacklight(level)) display.backlight(level);

  if (!displayReady) return;
  // Redraw when something changed or the display was (re)connected, but only
  // if UART1 has room, so writing never blocks the loop.
  if (static_cast<size_t>(Serial1.availableForWrite()) < config::DWIN_TX_RESERVE) return;
  if (!device.screenChanged() && !redrawPending) return;
  device.takeScreen(screen, FW_VERSION);
  renderer.render(screen, display);
  redrawPending = false;
}

void serviceLeds(uint32_t now) {
  if (now - lastLedShow < kLedFrameMs) return;
  lastLedShow = now;
  leds::Rgb colors[config::LED_COUNT];
  device.leds().compute(now, colors);
  for (uint8_t i = 0; i < config::LED_COUNT; ++i) pixels[i] = CRGB(colors[i].r, colors[i].g, colors[i].b);
  FastLED.show();
}

void serviceBeeper(uint32_t now) {
  const bool on = device.beeper().isOn(now);
  if (on == beeperOn) return;
  beeperOn = on;
  if (config::BEEPER_PASSIVE) {
    if (on) {
      ledcWriteTone(config::PIN_BEEPER, config::BEEPER_TONE_HZ);
    } else {
      ledcWriteTone(config::PIN_BEEPER, 0);
    }
  } else {
    digitalWrite(config::PIN_BEEPER, on ? HIGH : LOW);
  }
}

}  // namespace

void setup() {
  Serial.setRxBufferSize(config::USB_RX_BUFFER);
  Serial.begin(115200);

  Serial1.setTxBufferSize(config::DWIN_TX_BUFFER);  // must come before begin()
  Serial1.begin(config::DWIN_BAUD, SERIAL_8N1, config::PIN_DWIN_RX, config::PIN_DWIN_TX);

  if (config::BEEPER_PASSIVE) {
    ledcAttach(config::PIN_BEEPER, config::BEEPER_TONE_HZ, 8);
  } else {
    pinMode(config::PIN_BEEPER, OUTPUT);
    digitalWrite(config::PIN_BEEPER, LOW);
  }

  FastLED.addLeds<WS2812B, config::PIN_LED_DATA, GRB>(pixels, config::LED_COUNT);
  // Colours are already capped at 20 % (leds.cpp); this is a second limit on
  // the current drawn from USB.
  FastLED.setMaxPowerInVoltsAndMilliamps(5, 400);
  FastLED.clear(true);

  device.begin(millis());
  sendHello();
}

void loop() {
  const uint32_t now = millis();
  serviceUsb(now);
  device.tick(now);
  serviceDisplayLink(now);
  serviceScreen();
  serviceLeds(now);
  serviceBeeper(now);
}
