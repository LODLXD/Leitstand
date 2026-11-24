#include "device.h"

#include "config.h"

void Device::begin(uint32_t now) {
  resetState(state_);
  hasState_ = false;
  offline_ = false;
  lastCommand_ = now;
  screenDirty_ = true;
}

View Device::shownView() const {
  if (offline_) return View::Offline;
  if (!hasState_) return View::Boot;
  return state_.view;
}

void Device::handleLine(const char* line, uint32_t now) {
  const View before = shownView();
  const protocol::Command command = protocol::parseLine(line, state_);
  if (command.type == protocol::CommandType::Invalid) return;  // not a sign of life

  lastCommand_ = now;
  if (offline_) {
    offline_ = false;
    leds_.setOffline(false);
    screenDirty_ = true;
  }

  switch (command.type) {
    case protocol::CommandType::State:
      hasState_ = true;
      leds_.apply(state_, now);
      screenDirty_ = true;
      // Only on the change into critical, not on every following state
      if (state_.view == View::Critical && before != View::Critical) beeper_.play(beeper::Pattern::Long, now);
      break;
    case protocol::CommandType::Beep:
      beeper_.play(command.pattern, now);
      break;
    case protocol::CommandType::Brightness:
      if (command.hasDisplay) {
        // 0 % still leaves the display readable (lowest useful level 0x1F)
        backlight_ = static_cast<uint8_t>(0x1F + (0xFF - 0x1F) * command.displayPercent / 100);
        backlightPending_ = true;
      }
      if (command.hasLeds) leds_.setBrightnessPercent(command.ledsPercent);
      break;
    case protocol::CommandType::Sound:
      beeper_.setEnabled(command.soundOn);
      break;
    default:
      break;  // ping and unknown commands only keep the connection alive
  }
}

void Device::tick(uint32_t now) {
  if (!offline_ && now - lastCommand_ >= config::OFFLINE_TIMEOUT_MS) {
    offline_ = true;
    leds_.setOffline(true);
    screenDirty_ = true;
  }
}

void Device::takeScreen(ui::Screen& out, const char* firmwareVersion) {
  switch (shownView()) {
    case View::Offline: ui::layoutOffline(out); break;
    case View::Boot: ui::layoutBoot(firmwareVersion, out); break;
    default: ui::layoutState(state_, out); break;
  }
  screenDirty_ = false;
}

bool Device::takeBacklight(uint8_t& level) {
  if (!backlightPending_) return false;
  backlightPending_ = false;
  level = backlight_;
  return true;
}
