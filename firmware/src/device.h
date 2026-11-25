#pragma once

#include <stdint.h>

#include "beeper.h"
#include "leds.h"
#include "protocol.h"
#include "state.h"
#include "ui.h"

// Everything the firmware decides on its own, without touching hardware:
// which view is shown (boot, offline or the Mac's state), the offline
// timeout, the automatic beep on entering "critical" and the input filter.
// main.cpp feeds it lines and the time and moves the results to the hardware.

class Device {
 public:
  void begin(uint32_t now);
  void handleLine(const char* line, uint32_t now);
  void tick(uint32_t now);

  View shownView() const;
  bool screenChanged() const { return screenDirty_; }
  // Lays out the current view and clears the changed flag.
  void takeScreen(ui::Screen& out, const char* firmwareVersion);

  // Brightness for the display backlight, set by a "brightness" command.
  bool takeBacklight(uint8_t& level);

  bool eventAllowed(protocol::Input input, config::KeyGroup key) const {
    return protocol::eventAllowed(shownView(), input, key);
  }

  beeper::Sequencer& beeper() { return beeper_; }
  const leds::Animator& leds() const { return leds_; }

 private:
  State state_ = {};
  bool hasState_ = false;
  bool offline_ = false;
  uint32_t lastCommand_ = 0;
  bool screenDirty_ = true;
  bool backlightPending_ = false;
  uint8_t backlight_ = 0;
  beeper::Sequencer beeper_;
  leds::Animator leds_;
};
