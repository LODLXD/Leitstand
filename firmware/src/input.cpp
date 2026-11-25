#include "input.h"

#include "config.h"

namespace input {

Press Button::update(bool pressedLevel, uint32_t now) {
  if (pressedLevel != raw_) {
    raw_ = pressedLevel;
    rawSince_ = now;
  }
  if (raw_ != stable_ && now - rawSince_ >= config::DEBOUNCE_MS) {
    stable_ = raw_;
    if (stable_) {
      pressedAt_ = now;
      longSent_ = false;
    } else if (!longSent_) {
      return Press::Short;
    }
  }
  if (stable_ && !longSent_ && now - pressedAt_ >= config::LONG_PRESS_MS) {
    longSent_ = true;
    return Press::Long;
  }
  return Press::None;
}

int8_t Encoder::update(bool a, bool b) {
  // Gray code transition table, index = previous state * 4 + new state
  static const int8_t kTransition[16] = {0, -1, 1, 0, 1, 0, 0, -1, -1, 0, 0, 1, 0, 1, -1, 0};
  const uint8_t next = static_cast<uint8_t>((a ? 2 : 0) | (b ? 1 : 0));
  if (next == state_) return 0;
  count_ = static_cast<int8_t>(count_ + kTransition[state_ * 4 + next]);
  state_ = next;
  // Rest positions: 11 always; with two steps per detent also 00
  const bool rest = next == 3 || (stepsPerDetent_ == 2 && next == 0);
  if (!rest) return 0;
  const int8_t half = static_cast<int8_t>(stepsPerDetent_ / 2);
  int8_t step = 0;
  if (count_ >= half) step = 1;
  if (count_ <= -half) step = -1;
  count_ = 0;
  return step;
}

}  // namespace input
