#include "leds.h"

#include <math.h>

namespace leds {

namespace {

constexpr uint32_t kFlashMs = 300;
constexpr uint32_t kPulsePeriodMs = 1500;
// "blink": hard on/off, faster than a pulse, for errors
constexpr uint32_t kBlinkPeriodMs = 500;
// "Dimmed" LEDs (mode "dim") at 40 % of the allowed level
constexpr uint8_t kDimPercent = 40;
// The bottom keys stay a little below the others so they do not compete with
// agents and slots, but bright enough to tell their colours apart (checked on
// the device, 2026-11-29: 40 % looked washed out, yellow read as orange)
constexpr uint8_t kFkeyPercent = 70;
// Offline: ring at 5 % white, independent of the brightness setting
constexpr uint8_t kOfflineLevel = 13;

constexpr uint32_t kWhite = 0xFFFFFF;
// Bottom keys in saturated LED colours. The screen palette (#22C55E and so
// on) mixes in other channels that look washed out on WS2812B: green read as
// light blue, red as pink (checked on the device, 2026-11-29). Yellow needs
// much less green than on a screen, because the green LED is the brightest.
constexpr uint32_t kGreen = 0x00FF00;
constexpr uint32_t kRed = 0xFF0000;
constexpr uint32_t kYellow = 0xFFA000;
constexpr uint32_t kBlue = 0x0000FF;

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

Rgb lightColor(const Light& light, uint8_t scale, uint32_t now) {
  switch (light.mode) {
    case LightMode::Dim: return scaled(light.color, scale * kDimPercent / 100);
    case LightMode::On: return scaled(light.color, scale);
    case LightMode::Pulse: return scaled(light.color, pulseLevel(scale, now));
    case LightMode::Blink: return (now % kBlinkPeriodMs) < kBlinkPeriodMs / 2 ? scaled(light.color, scale) : Rgb{0, 0, 0};
    default: return {0, 0, 0};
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
  for (size_t i = 0; i < kAgentCount; ++i) agents_[i] = state.agents[i];
  fkeys_ = state.fkeys;
  hasState_ = true;
}

void Animator::setBrightnessPercent(int percent) {
  if (percent < 0) percent = 0;
  if (percent > 100) percent = 100;
  // Relative to the cap, so the whole slider in the Mac app stays usable
  scale_ = static_cast<uint8_t>(percent * config::LED_MAX_BRIGHTNESS / 100);
}

void Animator::compute(uint32_t now, Rgb out[config::LED_COUNT]) const {
  for (uint8_t i = 0; i < config::LED_COUNT; ++i) out[i] = {0, 0, 0};

  if (offline_) {
    // Stale agent states would mislead, so only the dimmed ring stays on
    for (uint8_t i = 0; i < config::LED_RING_COUNT; ++i) out[config::LED_RING_FIRST + i] = scaled(kWhite, kOfflineLevel);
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
  for (uint8_t i = 0; i < config::LED_RING_COUNT; ++i) out[config::LED_RING_FIRST + i] = ring;

  // Slots and agents: colour and mode come from the Mac
  for (uint8_t i = 0; i < kSlotCount; ++i) out[config::LED_SLOT[i]] = lightColor(slots_[i], scale_, now);
  for (uint8_t i = 0; i < kAgentCount; ++i) out[config::LED_AGENT[i]] = lightColor(agents_[i], scale_, now);

  // Bottom keys: confirm, cancel, pause, model
  if (fkeys_) {
    const uint16_t dim = scale_ * kFkeyPercent / 100;
    const uint32_t colors[] = {kGreen, kRed, kYellow, kBlue};
    for (uint8_t i = 0; i < 4; ++i) out[config::LED_FKEY[i]] = scaled(colors[i], dim);
  }
}

}  // namespace leds
