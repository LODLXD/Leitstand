#pragma once

// Draws the display commands into an SVG file for previews without hardware.
// The DWIN fonts live in the display, so text is approximated with a
// monospace font stretched to the exact cell size (width x height).

#include <stdio.h>

#include <string>

#include "canvas.h"

class SvgCanvas : public gfx::Canvas {
 public:
  void clear(uint16_t color) override {
    body_.clear();
    rect(0, 0, 479, 271, color);
  }
  void fillRect(int16_t x0, int16_t y0, int16_t x1, int16_t y1, uint16_t color) override { rect(x0, y0, x1, y1, color); }
  void text(int16_t x, int16_t y, gfx::Font font, uint16_t fg, uint16_t bg, const char* s) override {
    const int w = gfx::width(font);
    const int h = gfx::height(font);
    std::string escaped;
    size_t length = 0;
    for (const char* p = s; *p != '\0'; ++p, ++length) {
      switch (*p) {
        case '&': escaped += "&amp;"; break;
        case '<': escaped += "&lt;"; break;
        case '>': escaped += "&gt;"; break;
        case ' ': escaped += "&#160;"; break;
        default: escaped += *p;
      }
    }
    rect(x, y, x + static_cast<int>(length) * w - 1, y + h - 1, bg);
    char head[256];
    snprintf(head, sizeof(head),
             "<text x=\"%d\" y=\"%d\" fill=\"%s\" font-size=\"%d\" textLength=\"%d\" "
             "lengthAdjust=\"spacingAndGlyphs\">",
             x, y + h * 4 / 5, hex(fg).c_str(), h, static_cast<int>(length) * w);
    body_ += head + escaped + "</text>\n";
  }
  void update() override {}

  bool save(const char* path) const {
    FILE* f = fopen(path, "w");
    if (f == nullptr) return false;
    fprintf(f,
            "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"960\" height=\"544\" viewBox=\"0 0 480 272\" "
            "shape-rendering=\"crispEdges\" font-family=\"Menlo, 'DejaVu Sans Mono', monospace\">\n%s</svg>\n",
            body_.c_str());
    fclose(f);
    return true;
  }

 private:
  static std::string hex(uint16_t c) {
    // RGB565 back to RGB888, low bits filled so white stays white
    const int r = ((c >> 11) & 0x1F) * 255 / 31;
    const int g = ((c >> 5) & 0x3F) * 255 / 63;
    const int b = (c & 0x1F) * 255 / 31;
    char out[8];
    snprintf(out, sizeof(out), "#%02X%02X%02X", r, g, b);
    return out;
  }
  void rect(int x0, int y0, int x1, int y1, uint16_t color) {
    char line[160];
    snprintf(line, sizeof(line), "<rect x=\"%d\" y=\"%d\" width=\"%d\" height=\"%d\" fill=\"%s\"/>\n", x0, y0,
             x1 - x0 + 1, y1 - y0 + 1, hex(color).c_str());
    body_ += line;
  }

  std::string body_;
};
