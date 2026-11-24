#include "beeper.h"

#include <stddef.h>
#include <string.h>

namespace beeper {

namespace {

struct Steps {
  const uint16_t* durations;  // alternating on/off in ms, starting with on
  size_t count;
};

constexpr uint16_t kClick[] = {15};
constexpr uint16_t kDouble[] = {60, 80, 60};
constexpr uint16_t kLong[] = {400};

Steps stepsFor(Pattern pattern) {
  switch (pattern) {
    case Pattern::Click: return {kClick, 1};
    case Pattern::Double: return {kDouble, 3};
    case Pattern::Long: return {kLong, 1};
    default: return {nullptr, 0};
  }
}

}  // namespace

bool parsePattern(const char* name, Pattern& out) {
  if (name == nullptr) return false;
  if (strcmp(name, "click") == 0) out = Pattern::Click;
  else if (strcmp(name, "double") == 0) out = Pattern::Double;
  else if (strcmp(name, "long") == 0) out = Pattern::Long;
  else return false;
  return true;
}

void Sequencer::play(Pattern pattern, uint32_t now) {
  if (!enabled_) return;
  pattern_ = pattern;
  start_ = now;
}

bool Sequencer::isOn(uint32_t now) {
  const Steps steps = stepsFor(pattern_);
  uint32_t elapsed = now - start_;  // unsigned: survives millis() overflow
  for (size_t i = 0; i < steps.count; ++i) {
    if (elapsed < steps.durations[i]) return i % 2 == 0;
    elapsed -= steps.durations[i];
  }
  pattern_ = Pattern::None;
  return false;
}

void Sequencer::setEnabled(bool enabled) {
  enabled_ = enabled;
  if (!enabled) pattern_ = Pattern::None;  // also silences a running pattern
}

}  // namespace beeper
