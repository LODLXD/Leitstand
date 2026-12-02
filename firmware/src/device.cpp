#include "device.h"

#include <string.h>

#include "config.h"
#include "sha256.h"

void Device::begin(uint32_t now) {
  resetState(state_);
  hasState_ = false;
  offline_ = false;
  lastCommand_ = now;
  screenDirty_ = true;
}

View Device::shownView() const {
  if (offline_) return View::Offline;
  if (pairing_) return View::Pairing;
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
    case protocol::CommandType::Pair:
      // Only shown here; nothing changes until both keys are held
      if (crypto::fromHex(command.hex, pendingKey_, pairing::kKeySize)) {
        pairing_ = true;
        pairingSince_ = now;
        holding_ = false;
        screenDirty_ = true;
        beeper_.play(beeper::Pattern::Double, now);
      }
      break;
    case protocol::CommandType::Session:
      signer_.startSession(command.hex);
      break;
    default:
      break;  // ping and unknown commands only keep the connection alive
  }
}

void Device::tick(uint32_t now) {
  if (pairing_ && now - pairingSince_ >= pairing::kRequestTimeoutMs) {
    pairing_ = false;
    screenDirty_ = true;
  }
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
    case View::Pairing: {
      char code[16];
      pairing::formatCode(pairing::code(pendingKey_), code, sizeof(code));
      ui::layoutPairing(code, out);
      break;
    }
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

void Device::pairingKeys(bool bothDown, uint32_t now) {
  if (!pairing_ || !bothDown) {
    holding_ = false;
    return;
  }
  if (!holding_) {
    holding_ = true;
    holdSince_ = now;
    return;
  }
  if (now - holdSince_ < pairing::kHoldMs) return;
  signer_.setKey(pendingKey_);
  memset(pendingKey_, 0, sizeof(pendingKey_));
  pairing_ = false;
  holding_ = false;
  newKey_ = true;
  pairedEvent_ = true;
  screenDirty_ = true;
  beeper_.play(beeper::Pattern::Long, now);
}

bool Device::takeNewKey(uint8_t out[pairing::kKeySize]) {
  if (!newKey_) return false;
  newKey_ = false;
  memcpy(out, signer_.key(), pairing::kKeySize);
  return true;
}

size_t Device::takeEvent(char* out, size_t size) {
  if (!pairedEvent_) return 0;
  pairedEvent_ = false;
  const size_t length = protocol::formatPaired(out, size);
  return length > 0 ? signer_.sign(out, length, size) : 0;
}
