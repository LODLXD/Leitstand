#include "leds.h"

#include <math.h>

namespace leds {

namespace {

constexpr uint32_t kFlashMs = 300;
constexpr uint32_t kPulsePeriodMs = 1500;
// "Dimmed" LEDs (function keys, dock present) at 40 % of the allowed level
constexpr uint8_t kDimPercent = 40;
// Offline: ring at 5 % white, independent of the brightness setting
constexpr uint8_t kOfflineLevel = 13;

constexpr uint32_t kWhite = 0xFFFFFF;
constexpr uint32_t kBlue = 0x3B82F6;
constexpr uint32_t kOrange = 0xF59E0B;
constexpr uint32_t kGreen = 0x22C55E;
constexpr uint32_t kRed = 0xEF4444;
constexpr uint32_t kYellow = 0xEAB308;
constexpr uint32_t kPurple = 0x7F77DD;
constexpr uint32_t kTeal = 0x14B8A6;

Rgb scaled(uint32_t rgb, uint16_t level) {
  // level 0..255 scales the colour; level never exceeds the hard cap
  return {static_cast<uint8_t>(((rgb >> 16) & 0xFF) * level / 255),
          static_cast<uint8_t>(((rgb >> 8) & 0xFF) * level / 255),
          static_cast<uint8_t>((rgb & 0xFF) * level / 255)};
}

// 0..1, sine with the pulse period; starts dark so a new pulse fades in
float pulse(uint32_t now) {
  const float phase = static_cast<float>(now % kPulsePeriodMs) / kPulsePeriodMs;
  return 0.5f - 0.5f * cosf(2.0f * 3.14159265f * phase);
}

uint16_t pulseLevel(uint8_t scale, uint32_t now) {
  // Never fully off, so a pulsing LED is still recognisable
  return static_cast<uint16_t>(scale * (0.15f + 0.85f * pulse(now)));
}

uint32_t slotColor(SlotState slot) {
  switch (slot) {
    case SlotState::Working: return kBlue;
    case SlotState::Waiting: return kOrange;
    case SlotState::Done:
    case SlotState::Open: return kGreen;
    case SlotState::Error: return kRed;
    default: return 0;
  }
}

}  // namespace

void Animator::apply(const State& state, uint32_t now) {
  if (state.ringMode == RingMode::Flash) {
    // Start a flash only when it is new, so repeated states do not retrigger.
    // Colour and mode from before stay, the ring returns to them afterwards.
    if (!lastWasFlash_ || state.ringColor != flashColor_) {
      flashing_ = true;
      flashStart_ = now;
      flashColor_ = state.ringColor;
    }
    lastWasFlash_ = true;
  } else {
    ringColor_ = state.ringColor;
    ringMode_ = state.ringMode;
    lastWasFlash_ = false;
  }
  for (size_t i = 0; i < kSlotCount; ++i) slots_[i] = state.slots[i];
  fkeys_ = state.fkeys;
  dock_ = state.dock;
  hasState_ = true;
}

void Animator::setBrightnessPercent(int percent) {
  if (percent < 0) percent = 0;
  if (percent > 100) percent = 100;
  const int level = percent * 255 / 100;
  scale_ = static_cast<uint8_t>(level < config::LED_MAX_BRIGHTNESS ? level : config::LED_MAX_BRIGHTNESS);
}

void Animator::compute(uint32_t now, Rgb out[config::LED_COUNT]) const {
  for (uint8_t i = 0; i < config::LED_COUNT; ++i) out[i] = {0, 0, 0};

  if (offline_) {
    // Stale agent states would mislead, so only the dimmed ring stays on
    for (uint8_t i = 0; i < 12; ++i) out[config::LED_RING_FIRST + i] = scaled(kWhite, kOfflineLevel);
    return;
  }
  if (!hasState_) return;

  // Ring
  Rgb ring = {0, 0, 0};
  const bool flashActive = flashing_ && (now - flashStart_) < kFlashMs;
  if (flashActive) {
    ring = scaled(flashColor_, scale_);
  } else if (ringMode_ == RingMode::Pulse) {
    ring = scaled(ringColor_, pulseLevel(scale_, now));
  } else if (ringMode_ == RingMode::Solid) {
    ring = scaled(ringColor_, scale_);
  }
  for (uint8_t i = 0; i < 12; ++i) out[config::LED_RING_FIRST + i] = ring;

  // Slots
  for (uint8_t i = 0; i < kSlotCount; ++i) out[config::LED_SLOT_FIRST + i] = scaled(slotColor(slots_[i]), scale_);

  // Function keys: confirm, reject, correct, MODE
  if (fkeys_) {
    const uint16_t dim = scale_ * kDimPercent / 100;
    const uint32_t colors[] = {kGreen, kRed, kYellow, kBlue};
    for (uint8_t i = 0; i < 4; ++i) out[config::LED_FKEY_FIRST + i] = scaled(colors[i], dim);
  }

  // Dock
  Rgb dock = {0, 0, 0};
  switch (dock_) {
    case Dock::Present: dock = scaled(kWhite, scale_ * kDimPercent / 100); break;
    case Dock::Touch: dock = scaled(kPurple, pulseLevel(scale_, now)); break;
    case Dock::Window: dock = scaled(kTeal, scale_); break;
    default: break;
  }
  out[config::LED_DOCK_FIRST] = dock;
  out[config::LED_DOCK_FIRST + 1] = dock;
}

}  // namespace leds
