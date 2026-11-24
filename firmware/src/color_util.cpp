#include "color_util.h"

namespace color {

uint16_t rgb565(uint32_t rgb) {
  return rgb565(static_cast<uint8_t>(rgb >> 16), static_cast<uint8_t>(rgb >> 8),
                static_cast<uint8_t>(rgb));
}

namespace {

int hexDigit(char c) {
  if (c >= '0' && c <= '9') return c - '0';
  if (c >= 'a' && c <= 'f') return c - 'a' + 10;
  if (c >= 'A' && c <= 'F') return c - 'A' + 10;
  return -1;
}

}  // namespace

bool parseHex(const char* text, uint32_t& out) {
  if (text == nullptr || text[0] != '#') return false;
  uint32_t value = 0;
  for (int i = 1; i <= 6; ++i) {
    const int digit = hexDigit(text[i]);
    if (digit < 0) return false;  // also stops at an early '\0'
    value = (value << 4) | static_cast<uint32_t>(digit);
  }
  if (text[7] != '\0') return false;
  out = value;
  return true;
}

}  // namespace color
