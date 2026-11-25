#pragma once

#include <stddef.h>
#include <stdint.h>

// Everything the Mac describes in a "state" command (docs/PROTOCOL.md). Texts
// are already converted to display ASCII and cut to fixed sizes, so the rest
// of the firmware never handles UTF-8 or unbounded strings.

enum class View : uint8_t { Boot, Offline, Main, Preview, Overview, Insights, Mode, Critical };
enum class Style : uint8_t { Normal, Active, Alert, Muted };
enum class RingMode : uint8_t { Off, Solid, Pulse, Flash };
// How a key LED shows its colour. The Mac picks colour and mode; the device
// does not know what an agent or a slot means (docs/PROTOCOL.md).
enum class LightMode : uint8_t { Off, Dim, On, Pulse, Blink };
enum class Dock : uint8_t { Empty, Present, Touch, Window };

constexpr size_t kMaxLines = 4;
constexpr size_t kSlotCount = 6;
constexpr size_t kAgentCount = 4;
constexpr size_t kMaxSide = 3;

struct Line {
  char text[41];
  char right[13];
  char note[57];
  Style style;
  int8_t bar;  // 0..100, or -1 when the line has no bar
  bool hasColor;
  uint32_t color;
};

// Left column of the split view: label and value (docs/PROTOCOL.md)
struct SideEntry {
  char text[17];
  char right[17];
};

struct Light {
  uint32_t color;
  LightMode mode;
};

struct State {
  View view;
  char title[33];
  char time[13];
  uint32_t headerColor;
  uint8_t lineCount;
  Line lines[kMaxLines];
  char footer[61];
  uint8_t sideCount;
  SideEntry side[kMaxSide];
  // Note from another project, shown in the footer with a colour square
  bool hasNotice;
  char noticeText[61];
  uint32_t noticeColor;
  bool hasWindow;
  char windowLabel[25];
  char windowRemaining[13];
  uint32_t ringColor;
  RingMode ringMode;
  Light slots[kSlotCount];
  Light agents[kAgentCount];
  bool fkeys;
  Dock dock;
};

// A state is a complete description: fields the Mac leaves out get these
// defaults instead of keeping old values (docs/DECISIONS.md).
void resetState(State& state);
