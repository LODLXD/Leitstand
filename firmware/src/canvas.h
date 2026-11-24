#pragma once

#include <stdint.h>

// Drawing interface the UI renders into. The DWIN encoder implements it for
// the real display; tests and the preview implement it to record or draw SVG.
// Colours are RGB565, coordinates are pixels with inclusive corners, exactly
// like the DWIN commands.

namespace gfx {

// Built-in fixed-width DWIN fonts (docs/FIRMWARE.md 4.2). The value is the
// size code sent to the display.
enum class Font : uint8_t {
  F6x12 = 0,
  F8x16 = 1,
  F10x20 = 2,
  F12x24 = 3,
  F14x28 = 4,
  F16x32 = 5,
  F20x40 = 6,
  F24x48 = 7,
  F28x56 = 8,
  F32x64 = 9,
};

constexpr uint8_t kFontWidth[] = {6, 8, 10, 12, 14, 16, 20, 24, 28, 32};
constexpr uint8_t kFontHeight[] = {12, 16, 20, 24, 28, 32, 40, 48, 56, 64};

constexpr uint8_t width(Font f) { return kFontWidth[static_cast<uint8_t>(f)]; }
constexpr uint8_t height(Font f) { return kFontHeight[static_cast<uint8_t>(f)]; }

class Canvas {
 public:
  virtual ~Canvas() = default;
  virtual void clear(uint16_t color) = 0;
  virtual void fillRect(int16_t x0, int16_t y0, int16_t x1, int16_t y1, uint16_t color) = 0;
  // Always paints the character cells' background, so changing values can be
  // overwritten in place without clearing first (no flicker).
  virtual void text(int16_t x, int16_t y, Font font, uint16_t fg, uint16_t bg, const char* s) = 0;
  // Nothing becomes visible on the DWIN display before this.
  virtual void update() = 0;
};

}  // namespace gfx
