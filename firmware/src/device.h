#pragma once

#include <stdint.h>

#include "beeper.h"
#include "leds.h"
#include "pairing.h"
#include "protocol.h"
#include "state.h"
#include "ui.h"

// Everything the firmware decides on its own, without touching hardware:
// which view is shown (boot, offline or the Mac's state), the offline
// timeout, the automatic beep on entering "critical", the input filter and
// pairing with the Mac (accepting a key, signing events).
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
    // While a pairing request is shown the keys belong to it
    return !pairing_ && protocol::eventAllowed(shownView(), input, key);
  }

  // Pairing (docs/SECURITY.md). The key from NVS at boot (nullptr: none).
  void setStoredKey(const uint8_t* key) { signer_.setKey(key); }
  bool paired() const { return signer_.paired(); }
  // Whether Bestätigen and Abbrechen are both down right now. Held for
  // pairing::kHoldMs while a request is shown, they accept its key.
  void pairingKeys(bool bothDown, uint32_t now);
  // A key just accepted, to keep in NVS. Taken once.
  bool takeNewKey(uint8_t out[pairing::kKeySize]);
  // Signs an event line in place (paired). Returns the length to send, 0 for
  // none.
  size_t signEvent(char* line, size_t length, size_t size) { return signer_.sign(line, length, size); }
  // A line the device sends on its own (the "paired" confirmation). Once.
  size_t takeEvent(char* out, size_t size);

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
  pairing::Signer signer_;
  bool pairing_ = false;
  uint8_t pendingKey_[pairing::kKeySize] = {};
  uint32_t pairingSince_ = 0;
  bool holding_ = false;
  uint32_t holdSince_ = 0;
  bool newKey_ = false;
  bool pairedEvent_ = false;
  beeper::Sequencer beeper_;
  leds::Animator leds_;
};
