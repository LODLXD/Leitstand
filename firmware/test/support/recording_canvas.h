#pragma once

// Records every drawing call as a short line of text, so tests can check
// exactly what would be sent to the display.

#include <stdio.h>
#include <string.h>

#include <string>
#include <vector>

#include "canvas.h"

class RecordingCanvas : public gfx::Canvas {
 public:
  std::vector<std::string> ops;

  void clear(uint16_t color) override { add("clear %04X", color); }
  void fillRect(int16_t x0, int16_t y0, int16_t x1, int16_t y1, uint16_t color) override {
    add("rect %d,%d-%d,%d %04X", x0, y0, x1, y1, color);
  }
  void text(int16_t x, int16_t y, gfx::Font font, uint16_t fg, uint16_t bg, const char* s) override {
    add("text %d,%d f%d %04X/%04X [%s]", x, y, static_cast<int>(font), fg, bg, s);
  }
  void update() override { ops.push_back("update"); }

  size_t count(const char* prefix) const {
    size_t n = 0;
    for (const std::string& op : ops) n += op.rfind(prefix, 0) == 0 ? 1 : 0;
    return n;
  }
  bool contains(const char* fragment) const {
    for (const std::string& op : ops) {
      if (op.find(fragment) != std::string::npos) return true;
    }
    return false;
  }
  void reset() { ops.clear(); }

 private:
  template <typename... Args>
  void add(const char* format, Args... args) {
    char line[160];
    snprintf(line, sizeof(line), format, args...);
    ops.push_back(line);
  }
};
