#pragma once

#include <stddef.h>
#include <stdint.h>

#include "canvas.h"

// Own driver for the DWIN T5UIC1 command set (docs/FIRMWARE.md 4). Marlin's
// implementation is GPL and was not copied; this follows the frame layout from
// the DWIN documentation. Hardware independent: frames go to a ByteSink, which
// is UART1 on the device and a buffer in tests.

namespace dwin {

class ByteSink {
 public:
  virtual ~ByteSink() = default;
  virtual void write(const uint8_t* data, size_t len) = 0;
};

// Longer strings are cut. Keeps every frame well inside the display's
// receive buffer.
constexpr size_t kMaxTextChars = 64;

enum class Rotation : uint8_t { Deg0 = 0, Deg90 = 1, Deg180 = 2, Deg270 = 3 };

class Encoder : public gfx::Canvas {
 public:
  explicit Encoder(ByteSink& sink) : sink_(sink) {}

  void handshake();
  void backlight(uint8_t level);
  void rotation(Rotation rotation);

  void clear(uint16_t color) override;
  void fillRect(int16_t x0, int16_t y0, int16_t x1, int16_t y1, uint16_t color) override;
  void text(int16_t x, int16_t y, gfx::Font font, uint16_t fg, uint16_t bg, const char* s) override;
  void update() override;

 private:
  void begin(uint8_t command);
  void byte(uint8_t value);
  void word(uint16_t value);  // high byte first
  void coord(int16_t value);  // negative values are clamped to 0
  void end();

  ByteSink& sink_;
  uint8_t buffer_[1 + 1 + 1 + 2 * 4 + kMaxTextChars + 4];
  size_t length_ = 0;
};

// Finds the handshake answer AA 00 4F 4B CC 33 C3 3C ("OK") in the bytes the
// display sends back, wherever it starts.
class HandshakeMatcher {
 public:
  bool feed(uint8_t value);
  void reset() { position_ = 0; }

 private:
  uint8_t position_ = 0;
};

}  // namespace dwin
