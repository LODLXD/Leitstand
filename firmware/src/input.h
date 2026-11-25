#pragma once

#include <stdint.h>

// Debounced key and rotary encoder decoding (docs/FIRMWARE.md 5).
// Hardware independent: main.cpp reads the pins and feeds the levels in.

namespace input {

enum class Press : uint8_t { None, Short, Long };

// One key or the knob's push button, active LOW. A short press is reported
// on release (held < LONG_PRESS_MS), a long press once when the time is
// reached; the release after a long press reports nothing.
class Button {
 public:
  Press update(bool pressedLevel, uint32_t now);

 private:
  bool raw_ = false;
  bool stable_ = false;
  uint32_t rawSince_ = 0;
  uint32_t pressedAt_ = 0;
  bool longSent_ = false;
};

// Quadrature decoder. Counts every valid transition and reports one step
// per detent, decided when the encoder comes back to a rest position, so
// bounces and half turns never add up to a wrong step.
class Encoder {
 public:
  explicit Encoder(uint8_t stepsPerDetent = 4) : stepsPerDetent_(stepsPerDetent) {}
  // Returns -1, 0 or +1.
  int8_t update(bool a, bool b);

 private:
  uint8_t stepsPerDetent_;
  uint8_t state_ = 3;  // both lines high: rest position with pull-ups
  int8_t count_ = 0;
};

}  // namespace input
