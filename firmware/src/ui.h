#pragma once

#include <stddef.h>
#include <stdint.h>

#include "canvas.h"
#include "state.h"

// Views from docs/FIRMWARE.md 7. Works in two steps, both hardware
// independent:
//   1. layout*() turns a state into a Screen: a few regions (header, lines,
//      footer), each with a background, rectangles and text slots.
//   2. Renderer compares the new Screen with the last one and draws only the
//      difference. A changed text is redrawn in place with its background and
//      padded to the old length, so a timer update is a single text command.

namespace ui {

constexpr size_t kMaxText = 64;
constexpr size_t kMaxRects = 3;
constexpr size_t kMaxTexts = 4;
constexpr size_t kMaxRegions = 8;
constexpr size_t kMaxStatics = 6;

enum class Align : uint8_t { Left, Right };

struct Rect {
  int16_t x0, y0, x1, y1;
  uint16_t color;
};

struct TextSlot {
  bool used;
  Align align;
  int16_t x;  // Left: first pixel; Right: one past the last pixel
  int16_t y;
  gfx::Font font;
  uint16_t fg, bg;
  uint8_t maxChars;
  char text[kMaxText + 1];
};

struct Region {
  bool used;
  Rect area;  // filled with area.color on a full redraw of the region
  uint8_t rectCount;
  Rect rects[kMaxRects];
  TextSlot texts[kMaxTexts];
};

struct Screen {
  View view;
  uint8_t layoutKey;  // changes force a full redraw (e.g. 3 vs 4 lines)
  uint16_t background;
  uint8_t staticCount;
  Rect statics[kMaxStatics];  // separators, critical frame
  Region regions[kMaxRegions];
};

void layoutState(const State& state, Screen& out);
void layoutBoot(const char* version, Screen& out);
void layoutOffline(Screen& out);
// The six digits to compare with the Mac, e.g. "123 456"
void layoutPairing(const char* code, Screen& out);

class Renderer {
 public:
  // Draws the difference to the last screen. Returns true if anything was
  // sent (then followed by exactly one update()).
  bool render(const Screen& next, gfx::Canvas& canvas);
  // Next render() redraws everything, e.g. after the display came back.
  void invalidate() { valid_ = false; }

 private:
  Screen previous_ = {};
  bool valid_ = false;
};

}  // namespace ui
