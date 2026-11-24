#include "dwin.h"

namespace dwin {

namespace {

constexpr uint8_t kStart = 0xAA;
constexpr uint8_t kTail[] = {0xCC, 0x33, 0xC3, 0x3C};
constexpr uint8_t kHandshakeAnswer[] = {0xAA, 0x00, 0x4F, 0x4B, 0xCC, 0x33, 0xC3, 0x3C};

constexpr uint8_t kCmdHandshake = 0x00;
constexpr uint8_t kCmdClear = 0x01;
constexpr uint8_t kCmdRect = 0x05;
constexpr uint8_t kCmdText = 0x11;
constexpr uint8_t kCmdBacklight = 0x30;
constexpr uint8_t kCmdRotation = 0x34;
constexpr uint8_t kCmdUpdate = 0x3D;

constexpr uint8_t kRectFilled = 0x01;

}  // namespace

void Encoder::begin(uint8_t command) {
  length_ = 0;
  byte(kStart);
  byte(command);
}

void Encoder::byte(uint8_t value) {
  if (length_ < sizeof(buffer_)) buffer_[length_++] = value;
}

void Encoder::word(uint16_t value) {
  byte(static_cast<uint8_t>(value >> 8));
  byte(static_cast<uint8_t>(value & 0xFF));
}

void Encoder::coord(int16_t value) { word(static_cast<uint16_t>(value < 0 ? 0 : value)); }

void Encoder::end() {
  for (uint8_t b : kTail) byte(b);
  sink_.write(buffer_, length_);
}

void Encoder::handshake() {
  begin(kCmdHandshake);
  end();
}

void Encoder::backlight(uint8_t level) {
  begin(kCmdBacklight);
  byte(level);
  end();
}

void Encoder::rotation(Rotation rotation) {
  begin(kCmdRotation);
  byte(0x5A);
  byte(0xA5);
  byte(static_cast<uint8_t>(rotation));
  end();
}

void Encoder::clear(uint16_t color) {
  begin(kCmdClear);
  word(color);
  end();
}

void Encoder::fillRect(int16_t x0, int16_t y0, int16_t x1, int16_t y1, uint16_t color) {
  begin(kCmdRect);
  byte(kRectFilled);
  word(color);
  coord(x0);
  coord(y0);
  coord(x1);
  coord(y1);
  end();
}

void Encoder::text(int16_t x, int16_t y, gfx::Font font, uint16_t fg, uint16_t bg, const char* s) {
  constexpr uint8_t kShowBackground = 1 << 6;  // widthAdjust (bit 7) stays off: fixed width
  begin(kCmdText);
  byte(kShowBackground | static_cast<uint8_t>(font));
  word(fg);
  word(bg);
  coord(x);
  coord(y);
  for (size_t i = 0; s != nullptr && s[i] != '\0' && i < kMaxTextChars; ++i) {
    byte(static_cast<uint8_t>(s[i]));
  }
  end();
}

void Encoder::update() {
  begin(kCmdUpdate);
  end();
}

bool HandshakeMatcher::feed(uint8_t value) {
  if (value == kHandshakeAnswer[position_]) {
    if (++position_ == sizeof(kHandshakeAnswer)) {
      position_ = 0;
      return true;
    }
    return false;
  }
  // The answer contains 0xAA only at its start, so a restart is enough
  position_ = (value == kHandshakeAnswer[0]) ? 1 : 0;
  return false;
}

}  // namespace dwin
