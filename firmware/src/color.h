#pragma once

#include <stdint.h>

// Colour helpers shared by the display (RGB565) and the LEDs (RGB888).
// Hardware independent, tested in env:native.

namespace color {

// Packs 8-bit channels into RGB565 as expected by the DWIN display.
constexpr uint16_t rgb565(uint8_t r, uint8_t g, uint8_t b) {
  return static_cast<uint16_t>(((r & 0xF8) << 8) | ((g & 0xFC) << 3) | (b >> 3));
}

uint16_t rgb565(uint32_t rgb);

// Parses "#rrggbb" (case-insensitive) into 0xRRGGBB. Returns false and leaves
// `out` untouched for anything else, so a bad value from the host keeps the
// previous colour instead of turning black.
bool parseHex(const char* text, uint32_t& out);

}  // namespace color
