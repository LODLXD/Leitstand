#pragma once

#include <stdint.h>

#include "config.h"
#include "state.h"

// Colours of the 28 LEDs from the state (docs/FIRMWARE.md 9), including the
// pulse and flash animations. Hardware independent: main.cpp only copies the
// result into the WS2812B chain.

namespace leds {

struct Rgb {
  uint8_t r, g, b;
};

class Animator {
 public:
  void apply(const State& state, uint32_t now);
  void setOffline(bool offline) { offline_ = offline; }
  // Brightness the Mac asked for, in percent. Capped at 20 % regardless.
  void setBrightnessPercent(int percent);
  void compute(uint32_t now, Rgb out[config::LED_COUNT]) const;

 private:
  // Never Flash: a flash is tracked separately and returns to these
  uint32_t ringColor_ = 0;
  RingMode ringMode_ = RingMode::Off;
  // A flash lights the ring for 300 ms, then the ring returns to what it
  // showed before the flash.
  bool flashing_ = false;
  bool lastWasFlash_ = false;
  uint32_t flashStart_ = 0;
  uint32_t flashColor_ = 0;
  Light slots_[kSlotCount] = {};
  Light agents_[kAgentCount] = {};
  bool fkeys_ = false;
  uint32_t fkeyColors_[kFkeyCount] = {};
  bool offline_ = false;
  bool hasState_ = false;
  uint8_t scale_ = config::LED_MAX_BRIGHTNESS;
};

}  // namespace leds
