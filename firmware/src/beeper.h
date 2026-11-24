#pragma once

#include <stdint.h>

// Tone patterns from docs/FIRMWARE.md 10, played without blocking: the main
// loop asks every pass whether the beeper should be on right now.
// Hardware independent; driving the pin happens in main.cpp.

namespace beeper {

enum class Pattern : uint8_t { None, Click, Double, Long };

bool parsePattern(const char* name, Pattern& out);

class Sequencer {
 public:
  // A new pattern replaces one that is still playing.
  void play(Pattern pattern, uint32_t now);
  // True while the beeper should sound.
  bool isOn(uint32_t now);
  void setEnabled(bool enabled);
  bool enabled() const { return enabled_; }

 private:
  Pattern pattern_ = Pattern::None;
  uint32_t start_ = 0;
  bool enabled_ = true;
};

}  // namespace beeper
