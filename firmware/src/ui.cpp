#include "ui.h"

#include <stdio.h>
#include <string.h>

#include "color_util.h"

namespace ui {

namespace {

using gfx::Font;

constexpr int16_t kWidth = 480;
constexpr int16_t kHeight = 272;
constexpr int16_t kMargin = 20;
constexpr int16_t kRightEdge = kWidth - kMargin;  // right-aligned text ends here
constexpr int16_t kHeaderBottom = 60;             // separator line
constexpr int16_t kFooterTop = 240;               // separator line
constexpr int16_t kFooterTextY = 248;
constexpr int16_t kAccentBarWidth = 8;
constexpr int16_t kFrame = 6;                     // critical frame

// Palette (docs/FIRMWARE.md 7)
constexpr uint16_t kBackground = color::rgb565(0x0D, 0x10, 0x14);
constexpr uint16_t kHighlight = color::rgb565(0x1B, 0x22, 0x29);
constexpr uint16_t kSeparator = color::rgb565(0x25, 0x2C, 0x34);
constexpr uint16_t kWhite = color::rgb565(0xFF, 0xFF, 0xFF);
constexpr uint16_t kOrange = color::rgb565(0xF5, 0x9E, 0x0B);
constexpr uint16_t kLightGray = color::rgb565(0xC2, 0xC6, 0xCC);
constexpr uint16_t kGray = color::rgb565(0x6B, 0x71, 0x78);
constexpr uint16_t kPurple = color::rgb565(0x7F, 0x77, 0xDD);
constexpr uint16_t kTeal = color::rgb565(0x14, 0xB8, 0xA6);
// Split view: slightly lifted left column and stronger separators
constexpr uint16_t kPanel = color::rgb565(0x16, 0x1B, 0x21);
constexpr uint16_t kStrongSeparator = color::rgb565(0x3A, 0x42, 0x4C);

// Region indices; the same slot always means the same thing within a view
constexpr size_t kHeader = 0;
constexpr size_t kFirstLine = 1;  // 1..4
constexpr size_t kFooter = 5;

// Text slots inside a region
constexpr size_t kSlotMain = 0;   // title, line text, footer text
constexpr size_t kSlotRight = 1;  // time, line right, window
constexpr size_t kSlotNote = 2;

uint8_t charsFitting(int16_t pixels, Font font) {
  if (pixels <= 0) return 0;
  const int chars = pixels / gfx::width(font);
  return static_cast<uint8_t>(chars > static_cast<int>(kMaxText) ? kMaxText : chars);
}

// `fit` cuts the text so it never runs into its neighbour. The slot's
// capacity stays the full line width, so it does not change with the
// neighbour's length and the text can still be redrawn in place.
void setText(TextSlot& slot, Align align, int16_t x, int16_t y, Font font, uint16_t fg, uint16_t bg, uint8_t fit,
             const char* text) {
  const uint8_t maxChars = fit;
  slot.used = true;
  slot.align = align;
  slot.x = x;
  slot.y = y;
  slot.font = font;
  slot.fg = fg;
  slot.bg = bg;
  slot.maxChars = charsFitting(kRightEdge - kMargin, font);
  size_t n = 0;
  for (; text != nullptr && text[n] != '\0' && n < maxChars; ++n) slot.text[n] = text[n];
  slot.text[n] = '\0';
}

void beginRegion(Region& region, int16_t x0, int16_t y0, int16_t x1, int16_t y1, uint16_t bg) {
  memset(&region, 0, sizeof(region));
  region.used = true;
  region.area = {x0, y0, x1, y1, bg};
}

void addRect(Region& region, int16_t x0, int16_t y0, int16_t x1, int16_t y1, uint16_t color) {
  if (region.rectCount < kMaxRects) region.rects[region.rectCount++] = {x0, y0, x1, y1, color};
}

void addStatic(Screen& screen, int16_t x0, int16_t y0, int16_t x1, int16_t y1, uint16_t color) {
  if (screen.staticCount < kMaxStatics) screen.statics[screen.staticCount++] = {x0, y0, x1, y1, color};
}

void beginScreen(Screen& screen, View view, uint8_t layoutKey) {
  memset(&screen, 0, sizeof(screen));
  screen.view = view;
  screen.layoutKey = layoutKey;
  screen.background = kBackground;
}

uint16_t styleColor(Style style) {
  switch (style) {
    case Style::Active: return kWhite;
    case Style::Alert: return kOrange;
    case Style::Muted: return kGray;
    default: return kLightGray;
  }
}

// Footer with the optional SSH window on the right, in teal. Without a window
// the slot stays in use but empty, so the old text gets painted over.
void layoutFooter(const State& state, Region& region, int16_t x0, int16_t x1, int16_t y1) {
  beginRegion(region, x0, kFooterTop + 1, x1, y1, kBackground);
  char window[kMaxText + 1] = "";
  if (state.hasWindow) {
    const char* parts[] = {state.windowLabel, state.windowRemaining};
    size_t n = 0;
    for (const char* part : parts) {
      if (part[0] == '\0') continue;
      if (n > 0 && n < kMaxText) window[n++] = ' ';
      for (size_t i = 0; part[i] != '\0' && n < kMaxText; ++i) window[n++] = part[i];
    }
    window[n] = '\0';
  }
  const int16_t windowWidth = static_cast<int16_t>(strlen(window) * gfx::width(Font::F8x16));
  const int16_t gap = windowWidth > 0 ? 2 * gfx::width(Font::F8x16) : 0;
  setText(region.texts[kSlotMain], Align::Left, kMargin, kFooterTextY, Font::F8x16, kLightGray, kBackground,
          charsFitting(kRightEdge - windowWidth - gap - kMargin, Font::F8x16), state.footer);
  setText(region.texts[kSlotRight], Align::Right, kRightEdge, kFooterTextY, Font::F8x16, kTeal, kBackground,
          charsFitting(kRightEdge - kMargin, Font::F8x16), window);
}

void layoutHeader(const State& state, Region& region, int16_t x0, int16_t y0, int16_t x1, bool accentBar,
                  uint16_t titleColor, const char* title) {
  beginRegion(region, x0, y0, x1, kHeaderBottom - 1, kBackground);
  if (accentBar) addRect(region, 0, 0, kAccentBarWidth - 1, kHeaderBottom - 1, color::rgb565(state.headerColor));
  const int16_t timeWidth = static_cast<int16_t>(strlen(state.time) * gfx::width(Font::F16x32));
  setText(region.texts[kSlotMain], Align::Left, kMargin, 14, Font::F16x32, titleColor, kBackground,
          charsFitting(kRightEdge - timeWidth - gfx::width(Font::F16x32) - kMargin, Font::F16x32), title);
  setText(region.texts[kSlotRight], Align::Right, kRightEdge, 14, Font::F16x32, kWhite, kBackground,
          charsFitting(kRightEdge - kMargin, Font::F16x32), state.time);
}

// main, preview, overview, insights, mode
void layoutList(const State& state, Screen& out) {
  const uint8_t count = state.lineCount;
  // Four lines with notes do not fit 54 px apart above the footer, so four
  // lines move closer together (docs/DECISIONS.md).
  const bool dense = count > 3;
  const int16_t top = dense ? 64 : 70;
  const int16_t spacing = dense ? 44 : 54;
  const int16_t gap = spacing - 40;  // 40 = text (20) + 4 + note (16)
  beginScreen(out, state.view, count);

  addStatic(out, 0, kHeaderBottom, kWidth - 1, kHeaderBottom, kSeparator);
  addStatic(out, 0, kFooterTop, kWidth - 1, kFooterTop, kSeparator);

  layoutHeader(state, out.regions[kHeader], kAccentBarWidth, 0, kWidth - 1, true, kWhite, state.title);
  // The accent bar belongs to the header region: start its area at 0 so a
  // colour change repaints it together with the texts.
  out.regions[kHeader].area.x0 = 0;

  for (uint8_t i = 0; i < count; ++i) {
    const Line& line = state.lines[i];
    const int16_t y = static_cast<int16_t>(top + i * spacing);
    const int16_t y0 = (i == 0) ? kHeaderBottom + 1 : static_cast<int16_t>(y - gap / 2);
    const int16_t y1 = (i == count - 1) ? kFooterTop - 1 : static_cast<int16_t>(y + spacing - gap / 2 - 1);
    const bool highlighted = state.view == View::Preview && line.style == Style::Active;
    const uint16_t bg = highlighted ? kHighlight : kBackground;
    const uint16_t fg = styleColor(line.style);
    Region& region = out.regions[kFirstLine + i];
    beginRegion(region, 0, y0, kWidth - 1, y1, bg);

    if (line.style == Style::Active) addRect(region, 0, y0, kAccentBarWidth - 1, y1, color::rgb565(state.headerColor));

    const int16_t rightWidth = static_cast<int16_t>(strlen(line.right) * gfx::width(Font::F10x20));
    setText(region.texts[kSlotMain], Align::Left, kMargin, y, Font::F10x20, fg, bg,
            charsFitting(kRightEdge - rightWidth - gfx::width(Font::F10x20) - kMargin, Font::F10x20), line.text);
    setText(region.texts[kSlotRight], Align::Right, kRightEdge, y, Font::F10x20, fg, bg,
            charsFitting(kRightEdge - kMargin, Font::F10x20), line.right);

    if (line.bar >= 0) {
      // Overview: bar instead of the note, length proportional to `bar`
      const int16_t barTop = static_cast<int16_t>(y + 28);
      const int16_t barBottom = static_cast<int16_t>(y + 35);
      const int16_t length = static_cast<int16_t>((kRightEdge - kMargin) * line.bar / 100);
      const uint32_t barColor = line.hasColor ? line.color : state.headerColor;
      if (length > 0) addRect(region, kMargin, barTop, kMargin + length - 1, barBottom, color::rgb565(barColor));
      if (length < kRightEdge - kMargin) {
        addRect(region, kMargin + length, barTop, kRightEdge - 1, barBottom, highlighted ? kBackground : kHighlight);
      }
    } else {
      setText(region.texts[kSlotNote], Align::Left, kMargin, static_cast<int16_t>(y + 24), Font::F8x16, kGray, bg,
              charsFitting(kRightEdge - kMargin, Font::F8x16), line.note);
    }
  }

  layoutFooter(state, out.regions[kFooter], 0, kWidth - 1, kHeight - 1);
}

// Text whose capacity is its own box, not the full line: in two columns a
// padded redraw must never reach into the other column.
void setBoxText(TextSlot& slot, Align align, int16_t x, int16_t y, Font font, uint16_t fg, uint16_t bg,
                int16_t boxPixels, uint8_t fit, const char* text) {
  setText(slot, align, x, y, font, fg, bg, fit, text);
  slot.maxChars = charsFitting(boxPixels, font);
}

// main and preview: project, time and stats on the left, four rows on the
// right (agents in main, projects in preview), footer with a notice from
// another project (docs/FIRMWARE.md 7.1).
namespace split {
constexpr int16_t kLeft = 152;  // width of the left column
constexpr int16_t kRowsX = kLeft + 2;
constexpr int16_t kTextX = kRowsX + 18;
constexpr int16_t kRowRight = kWidth - 16;
constexpr int16_t kLeftX = 18;
constexpr int16_t kLeftRight = kLeft - 6;
constexpr int16_t kRowHeight = 57;
constexpr int16_t kRowPitch = kRowHeight + 2;  // 2 px separator
constexpr int16_t kBodyBottom = 235;
constexpr int16_t kFooterY0 = 238;
constexpr int16_t kAccent = 6;
constexpr uint8_t kLayoutKey = 20;
}  // namespace split

void layoutSplit(const State& state, Screen& out) {
  using namespace split;
  beginScreen(out, state.view, kLayoutKey);
  const uint16_t accent = color::rgb565(state.headerColor);

  addStatic(out, kLeft, 0, kLeft + 1, kBodyBottom, kStrongSeparator);
  addStatic(out, 0, kBodyBottom + 1, kWidth - 1, kFooterY0 - 1, kStrongSeparator);
  for (int i = 1; i < 4; ++i) {
    const int16_t y = static_cast<int16_t>(i * kRowPitch - 2);
    addStatic(out, kRowsX, y, kWidth - 1, y + 1, kStrongSeparator);
  }

  // Left: project and running time
  Region& top = out.regions[0];
  beginRegion(top, 0, 0, kLeft - 1, 91, kPanel);
  addRect(top, 0, 0, kAccent - 1, 91, accent);
  // Long project names wrap at a space onto a second line (e.g. "Kliqtape
  // Branding"); the time moves down a little to make room.
  const uint8_t perLine = charsFitting(kLeftRight - kLeftX, Font::F10x20);
  char first[kMaxText + 1];
  const char* second = "";
  const size_t titleLength = strlen(state.title);
  size_t cut = titleLength;
  if (titleLength > perLine) {
    cut = perLine;
    for (size_t i = perLine; i > 0; --i) {
      if (state.title[i] == ' ') {
        cut = i;
        break;
      }
    }
    second = state.title + cut + (state.title[cut] == ' ' ? 1 : 0);
  }
  memcpy(first, state.title, cut);
  first[cut] = '\0';
  const bool twoLines = second[0] != '\0';
  setBoxText(top.texts[0], Align::Left, kLeftX, twoLines ? 8 : 14, Font::F10x20, kWhite, kPanel, kLeftRight - kLeftX,
             perLine, first);
  setBoxText(top.texts[2], Align::Left, kLeftX, 30, Font::F10x20, kWhite, kPanel, kLeftRight - kLeftX, perLine,
             second);
  setBoxText(top.texts[1], Align::Left, kLeftX, twoLines ? 56 : 50, Font::F16x32, kWhite, kPanel,
             kLeftRight - kLeftX, charsFitting(kLeftRight - kLeftX, Font::F16x32), state.time);

  // Left: two label/value rows (e.g. today, week)
  Region& stats = out.regions[1];
  beginRegion(stats, 0, 92, kLeft - 1, 155, kPanel);
  addRect(stats, 0, 92, kAccent - 1, 155, accent);
  for (uint8_t i = 0; i < 2; ++i) {
    const SideEntry* e = i < state.sideCount ? &state.side[i] : nullptr;
    const char* label = e != nullptr ? e->text : "";
    const char* value = e != nullptr ? e->right : "";
    const int16_t y = static_cast<int16_t>(98 + i * 22);
    const int16_t valueWidth = static_cast<int16_t>(strlen(value) * gfx::width(Font::F8x16));
    setBoxText(stats.texts[i * 2], Align::Left, kLeftX, y, Font::F8x16, kGray, kPanel, kLeftRight - kLeftX,
               charsFitting(kLeftRight - kLeftX - valueWidth - gfx::width(Font::F8x16), Font::F8x16), label);
    setBoxText(stats.texts[i * 2 + 1], Align::Right, kLeftRight, y, Font::F8x16, kLightGray, kPanel,
               kLeftRight - kLeftX, charsFitting(kLeftRight - kLeftX, Font::F8x16), value);
  }

  // Left: third entry as a block, label above value (e.g. model)
  Region& block = out.regions[2];
  beginRegion(block, 0, 156, kLeft - 1, kBodyBottom, kPanel);
  addRect(block, 0, 156, kAccent - 1, kBodyBottom, accent);
  addRect(block, kLeftX, 160, kLeftRight - 6, 160, kSeparator);
  const SideEntry* third = state.sideCount > 2 ? &state.side[2] : nullptr;
  setBoxText(block.texts[0], Align::Left, kLeftX, 172, Font::F8x16, kGray, kPanel, kLeftRight - kLeftX,
             charsFitting(kLeftRight - kLeftX, Font::F8x16), third != nullptr ? third->text : "");
  setBoxText(block.texts[1], Align::Left, kLeftX, 194, Font::F8x16, kLightGray, kPanel, kLeftRight - kLeftX,
             charsFitting(kLeftRight - kLeftX, Font::F8x16), third != nullptr ? third->right : "");

  // Right: four rows
  for (uint8_t i = 0; i < 4; ++i) {
    Region& region = out.regions[3 + i];
    const int16_t y0 = static_cast<int16_t>(i * kRowPitch);
    const int16_t y1 = i == 3 ? kBodyBottom : static_cast<int16_t>(y0 + kRowHeight - 1);
    if (i >= state.lineCount) {
      beginRegion(region, kRowsX, y0, kWidth - 1, y1, kBackground);
      continue;
    }
    const Line& line = state.lines[i];
    const uint16_t lineColor = line.hasColor ? color::rgb565(line.color) : kGray;
    // alert: filled with the line colour (agent needs something);
    // active: highlighted with a white frame (selection in preview)
    const bool filled = line.style == Style::Alert;
    const bool selected = line.style == Style::Active;
    const uint16_t bg = filled ? lineColor : (selected ? kHighlight : kBackground);
    beginRegion(region, kRowsX, y0, kWidth - 1, y1, bg);
    if (!filled) addRect(region, kRowsX, y0, kRowsX + kAccent - 1, y1, lineColor);
    if (selected) {
      addRect(region, kRowsX + kAccent, y0, kWidth - 1, y0 + 1, kWhite);
      addRect(region, kRowsX + kAccent, y1 - 1, kWidth - 1, y1, kWhite);
    }
    const bool muted = line.style == Style::Muted;
    const uint16_t fg = filled || selected ? kWhite : (muted ? kGray : kLightGray);
    const uint16_t noteColor = filled ? kWhite : (muted ? kGray : lineColor);
    const int16_t rightWidth = static_cast<int16_t>(strlen(line.right) * gfx::width(Font::F8x16));
    const int16_t box = kRowRight - kTextX;
    setBoxText(region.texts[0], Align::Left, kTextX, y0 + 9, Font::F8x16, fg, bg, box,
               charsFitting(box - rightWidth - gfx::width(Font::F8x16), Font::F8x16), line.text);
    setBoxText(region.texts[1], Align::Right, kRowRight, y0 + 9, Font::F8x16, filled || selected ? kWhite : kGray, bg,
               box, charsFitting(box, Font::F8x16), line.right);
    setBoxText(region.texts[2], Align::Left, kTextX, y0 + 31, Font::F8x16, noteColor, bg, box,
               charsFitting(box, Font::F8x16), line.note);
  }

  // Footer: notice from another project (with its colour) or the footer text,
  // SSH window on the right
  Region& footer = out.regions[7];
  beginRegion(footer, 0, kFooterY0, kWidth - 1, kHeight - 1, kBackground);
  char window[kMaxText + 1] = "";
  if (state.hasWindow) {
    snprintf(window, sizeof(window), "%s%s%s", state.windowLabel,
             state.windowLabel[0] != '\0' && state.windowRemaining[0] != '\0' ? " " : "", state.windowRemaining);
  }
  const int16_t windowWidth = static_cast<int16_t>(strlen(window) * gfx::width(Font::F8x16));
  const int16_t gap = windowWidth > 0 ? 2 * gfx::width(Font::F8x16) : 0;
  int16_t textX = kLeftX;
  const char* text = state.footer;
  if (state.hasNotice) {
    addRect(footer, kLeftX, 250, kLeftX + 9, 259, color::rgb565(state.noticeColor));
    textX = kLeftX + 18;
    text = state.noticeText;
  }
  setBoxText(footer.texts[0], Align::Left, textX, 247, Font::F8x16, kLightGray, kBackground, kRowRight - textX,
             charsFitting(kRowRight - windowWidth - gap - textX, Font::F8x16), text);
  setBoxText(footer.texts[1], Align::Right, kRowRight, 247, Font::F8x16, kTeal, kBackground, kRowRight - kLeftX,
             charsFitting(kRowRight - kLeftX, Font::F8x16), window);
}

void layoutCritical(const State& state, Screen& out) {
  beginScreen(out, View::Critical, 0);
  const int16_t inner0 = kFrame;
  const int16_t inner1 = kWidth - 1 - kFrame;

  addStatic(out, 0, 0, kWidth - 1, kFrame - 1, kPurple);
  addStatic(out, 0, kHeight - kFrame, kWidth - 1, kHeight - 1, kPurple);
  addStatic(out, 0, kFrame, kFrame - 1, kHeight - kFrame - 1, kPurple);
  addStatic(out, kWidth - kFrame, kFrame, kWidth - 1, kHeight - kFrame - 1, kPurple);
  addStatic(out, inner0, kHeaderBottom, inner1, kHeaderBottom, kSeparator);
  addStatic(out, inner0, kFooterTop, inner1, kFooterTop, kSeparator);

  const char* title = state.title[0] != '\0' ? state.title : "Kritische Freigabe";
  layoutHeader(state, out.regions[kHeader], inner0, kFrame, inner1, false, kPurple, title);

  // Line 1: project and agent. Lines 2 and 3: the action in large letters.
  struct Row {
    int16_t y0, y1, textY;
    Font font;
    uint16_t fg;
  };
  const Row rows[] = {
      {kHeaderBottom + 1, 99, 72, Font::F10x20, kLightGray},
      {100, 147, 108, Font::F16x32, kWhite},
      {148, kFooterTop - 1, 156, Font::F16x32, kWhite},
  };
  for (size_t i = 0; i < 3; ++i) {
    Region& region = out.regions[kFirstLine + i];
    beginRegion(region, inner0, rows[i].y0, inner1, rows[i].y1, kBackground);
    const char* text = i < state.lineCount ? state.lines[i].text : "";
    setText(region.texts[kSlotMain], Align::Left, kMargin, rows[i].textY, rows[i].font, rows[i].fg, kBackground,
            charsFitting(kRightEdge - kMargin, rows[i].font), text);
  }

  layoutFooter(state, out.regions[kFooter], inner0, inner1, kHeight - kFrame - 1);
}

void layoutCentered(Screen& out, View view, const char* big, Font bigFont, int16_t bigY, const char* small,
                    int16_t smallY) {
  beginScreen(out, view, 0);
  Region& region = out.regions[kHeader];
  beginRegion(region, 0, 0, kWidth - 1, kHeight - 1, kBackground);
  const int16_t bigWidth = static_cast<int16_t>(strlen(big) * gfx::width(bigFont));
  setText(region.texts[kSlotMain], Align::Left, static_cast<int16_t>((kWidth - bigWidth) / 2), bigY, bigFont, kWhite,
          kBackground, charsFitting(kWidth, bigFont), big);
  if (small != nullptr) {
    const int16_t smallWidth = static_cast<int16_t>(strlen(small) * gfx::width(Font::F10x20));
    setText(region.texts[kSlotRight], Align::Left, static_cast<int16_t>((kWidth - smallWidth) / 2), smallY,
            Font::F10x20, kGray, kBackground, charsFitting(kWidth, Font::F10x20), small);
  }
}

// --- rendering ---

bool sameRect(const Rect& a, const Rect& b) {
  return a.x0 == b.x0 && a.y0 == b.y0 && a.x1 == b.x1 && a.y1 == b.y1 && a.color == b.color;
}

// Same position, font, alignment and background: the text can be redrawn in
// place. Colour and content may differ.
bool samePlace(const TextSlot& a, const TextSlot& b) {
  return a.used == b.used && a.align == b.align && a.x == b.x && a.y == b.y && a.font == b.font && a.bg == b.bg &&
         a.maxChars == b.maxChars;
}

bool sameText(const TextSlot& a, const TextSlot& b) {
  return samePlace(a, b) && a.fg == b.fg && strcmp(a.text, b.text) == 0;
}

bool sameShape(const Region& a, const Region& b) {
  if (a.used != b.used || !sameRect(a.area, b.area) || a.rectCount != b.rectCount) return false;
  for (size_t i = 0; i < a.rectCount; ++i) {
    if (!sameRect(a.rects[i], b.rects[i])) return false;
  }
  for (size_t i = 0; i < kMaxTexts; ++i) {
    if (!samePlace(a.texts[i], b.texts[i])) return false;
  }
  return true;
}

bool sameFrame(const Screen& a, const Screen& b) {
  if (a.view != b.view || a.layoutKey != b.layoutKey || a.background != b.background) return false;
  if (a.staticCount != b.staticCount) return false;
  for (size_t i = 0; i < a.staticCount; ++i) {
    if (!sameRect(a.statics[i], b.statics[i])) return false;
  }
  return true;
}

// Draws `slot`, padded with spaces to `padTo` characters so a shorter text
// covers the old one. Right-aligned text is padded on the left.
void drawText(const TextSlot& slot, size_t padTo, gfx::Canvas& canvas) {
  const size_t length = strlen(slot.text);
  size_t total = length > padTo ? length : padTo;
  if (total > slot.maxChars) total = slot.maxChars;
  if (total == 0) return;
  char buffer[kMaxText + 1];
  const size_t pad = total > length ? total - length : 0;
  if (slot.align == Align::Right) {
    memset(buffer, ' ', pad);
    memcpy(buffer + pad, slot.text, total - pad);
  } else {
    memcpy(buffer, slot.text, total - pad);
    memset(buffer + (total - pad), ' ', pad);
  }
  buffer[total] = '\0';
  const int16_t width = static_cast<int16_t>(total * gfx::width(slot.font));
  const int16_t x = slot.align == Align::Right ? static_cast<int16_t>(slot.x - width) : slot.x;
  canvas.text(x, slot.y, slot.font, slot.fg, slot.bg, buffer);
}

void drawRegion(const Region& region, gfx::Canvas& canvas) {
  const Rect& a = region.area;
  canvas.fillRect(a.x0, a.y0, a.x1, a.y1, a.color);
  for (size_t i = 0; i < region.rectCount; ++i) {
    const Rect& r = region.rects[i];
    canvas.fillRect(r.x0, r.y0, r.x1, r.y1, r.color);
  }
  for (const TextSlot& slot : region.texts) {
    if (slot.used) drawText(slot, 0, canvas);
  }
}

}  // namespace

void layoutState(const State& state, Screen& out) {
  if (state.view == View::Critical) {
    layoutCritical(state, out);
  } else if (state.view == View::Main || state.view == View::Preview) {
    layoutSplit(state, out);
  } else {
    layoutList(state, out);
  }
}

void layoutBoot(const char* version, Screen& out) {
  char line[kMaxText + 1] = "v";
  strncat(line, version != nullptr ? version : "", kMaxText - 1);
  layoutCentered(out, View::Boot, "LEITSTAND", Font::F32x64, 80, line, 170);
}

void layoutOffline(Screen& out) { layoutCentered(out, View::Offline, "Nicht verbunden", Font::F16x32, 120, nullptr, 0); }

void layoutPairing(const char* code, Screen& out) {
  layoutCentered(out, View::Pairing, code, Font::F32x64, 70, "Bestaetigen + Abbrechen 3 s halten", 170);
}

bool Renderer::render(const Screen& next, gfx::Canvas& canvas) {
  bool drew = false;
  if (!valid_ || !sameFrame(previous_, next)) {
    canvas.clear(next.background);
    for (size_t i = 0; i < next.staticCount; ++i) {
      const Rect& r = next.statics[i];
      canvas.fillRect(r.x0, r.y0, r.x1, r.y1, r.color);
    }
    for (const Region& region : next.regions) {
      if (region.used) drawRegion(region, canvas);
    }
    drew = true;
  } else {
    for (size_t i = 0; i < kMaxRegions; ++i) {
      const Region& before = previous_.regions[i];
      const Region& after = next.regions[i];
      if (!sameShape(before, after)) {
        if (after.used) {
          drawRegion(after, canvas);
        } else if (before.used) {
          const Rect& a = before.area;
          canvas.fillRect(a.x0, a.y0, a.x1, a.y1, next.background);
        }
        drew = true;
        continue;
      }
      size_t changed = 0;
      for (size_t t = 0; t < kMaxTexts; ++t) {
        if (after.texts[t].used && !sameText(before.texts[t], after.texts[t])) ++changed;
      }
      if (changed == 0) continue;
      if (changed > 1) {
        // Padding of one text could paint over the other's new position
        drawRegion(after, canvas);
      } else {
        for (size_t t = 0; t < kMaxTexts; ++t) {
          if (after.texts[t].used && !sameText(before.texts[t], after.texts[t])) {
            drawText(after.texts[t], strlen(before.texts[t].text), canvas);
          }
        }
      }
      drew = true;
    }
  }
  if (drew) canvas.update();
  previous_ = next;
  valid_ = true;
  return drew;
}

}  // namespace ui
