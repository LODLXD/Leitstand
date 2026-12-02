// Leitstand firmware (ESP32-S3)
//
// Thin hardware layer: moves bytes between USB, the DWIN display, the LED
// chain and the beeper. All decisions live in Device (device.h) and are tested
// without hardware; key and encoder decoding lives in input.h.

#include <Arduino.h>
#include <FastLED.h>
#include <Preferences.h>

#include "config.h"
#include "device.h"
#include "dwin.h"
#include "input.h"
#include "line_reader.h"
#include "pairing.h"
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
// The pairing key lives in NVS, namespace "leitstand" (docs/SECURITY.md)
Preferences settings;
constexpr const char* kKeyName = "pairkey";
// Events with counter and signature (pairing.h) are about 120 bytes
constexpr size_t kEventBuffer = 192;

bool displayReady = false;
bool redrawPending = false;  // display (re)connected: draw everything once
uint32_t lastLedShow = 0;
constexpr uint32_t kLedFrameMs = 16;  // about 60 updates per second is plenty
uint32_t lastHandshake = 0;
bool hostConnected = false;
bool beeperOn = false;

input::Button keys[config::KEY_COUNT];
input::Button knobButton;
input::Encoder knob(config::ENC_STEPS_PER_DETENT);

void sendHello() {
  char line[128];
  const size_t length = protocol::formatHello(line, sizeof(line), FW_VERSION, PROTO_VERSION, device.paired());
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

void sendLine(const char* line, size_t length) {
  if (length > 0 && static_cast<bool>(Serial)) Serial.write(reinterpret_cast<const uint8_t*>(line), length);
}

// Events go out signed once paired; Device decides (0: do not send)
void sendEvent(char* line, size_t length) {
  if (length > 0) sendLine(line, device.signEvent(line, length, kEventBuffer));
}

bool keyDown(config::KeyGroup group) {
  for (const config::KeyDef& key : config::KEYS) {
    if (key.group == group) return digitalRead(key.pin) == LOW;
  }
  return false;
}

// Accepting a new key needs both keys held on the device itself, so nothing
// on the USB line alone can pair.
void servicePairing(uint32_t now) {
  device.pairingKeys(keyDown(config::KeyGroup::Confirm) && keyDown(config::KeyGroup::Cancel), now);
  uint8_t key[pairing::kKeySize];
  if (device.takeNewKey(key)) settings.putBytes(kKeyName, key, sizeof(key));
  char line[kEventBuffer];
  sendLine(line, device.takeEvent(line, sizeof(line)));
}

// Reads all inputs on every loop pass. The loop never blocks, so polling is
// fast enough for the encoder; events pass the critical filter in Device.
void serviceInput(uint32_t now) {
  char line[kEventBuffer];
  for (uint8_t i = 0; i < config::KEY_COUNT; ++i) {
    const config::KeyDef& key = config::KEYS[i];
    const input::Press press = keys[i].update(digitalRead(key.pin) == LOW, now);
    if (press == input::Press::None || !device.eventAllowed(protocol::Input::Key, key.group)) continue;
    sendEvent(line, protocol::formatKey(line, sizeof(line), key.group, key.n, press == input::Press::Long));
  }

  const input::Press press = knobButton.update(digitalRead(config::PIN_ENC_BUTTON) == LOW, now);
  if (press != input::Press::None && device.eventAllowed(protocol::Input::KnobPress, config::KeyGroup::Slot)) {
    sendEvent(line, protocol::formatKnobPress(line, sizeof(line), press == input::Press::Long));
  }

  int8_t step = knob.update(digitalRead(config::PIN_ENC_A) == HIGH, digitalRead(config::PIN_ENC_B) == HIGH);
  if (config::ENC_REVERSE) step = static_cast<int8_t>(-step);
  if (step != 0 && device.eventAllowed(protocol::Input::Knob, config::KeyGroup::Slot)) {
    sendEvent(line, protocol::formatKnobTurn(line, sizeof(line), step));
  }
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

  pinMode(config::PIN_ENC_A, INPUT_PULLUP);
  pinMode(config::PIN_ENC_B, INPUT_PULLUP);
  pinMode(config::PIN_ENC_BUTTON, INPUT_PULLUP);
  for (const config::KeyDef& key : config::KEYS) pinMode(key.pin, INPUT_PULLUP);

  if (config::BEEPER_PASSIVE) {
    ledcAttach(config::PIN_BEEPER, config::BEEPER_TONE_HZ, 8);
  } else {
    pinMode(config::PIN_BEEPER, OUTPUT);
    digitalWrite(config::PIN_BEEPER, LOW);
  }

  FastLED.addLeds<WS2812B, config::PIN_LED_DATA, GRB>(pixels, config::LED_COUNT);
  // Colours are already capped (config::LED_MAX_BRIGHTNESS); this is a second
  // limit on the current drawn from USB and dims all LEDs evenly when hit.
  FastLED.setMaxPowerInVoltsAndMilliamps(5, 400);
  // WS2812B green and blue are much brighter than red; without this, colours
  // from the Mac's screen palette look bluish on the keys
  FastLED.setCorrection(TypicalLEDStrip);
  FastLED.clear(true);

  device.begin(millis());
  settings.begin("leitstand", false);
  uint8_t key[pairing::kKeySize];
  if (settings.getBytesLength(kKeyName) == sizeof(key) && settings.getBytes(kKeyName, key, sizeof(key)) == sizeof(key)) {
    device.setStoredKey(key);
  }
  sendHello();
}

void loop() {
  const uint32_t now = millis();
  serviceUsb(now);
  serviceInput(now);
  servicePairing(now);
  device.tick(now);
  serviceDisplayLink(now);
  serviceScreen();
  serviceLeds(now);
  serviceBeeper(now);
}
