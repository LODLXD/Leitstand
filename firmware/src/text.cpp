#include "text.h"

#include <stdint.h>

namespace text {

namespace {

// Replacement for a two-byte sequence starting with 0xC2 or 0xC3, or nullptr.
const char* latin1Replacement(uint8_t lead, uint8_t second) {
  if (lead == 0xC2 && second == 0xB7) return "-";  // middle dot used in footers
  if (lead != 0xC3) return nullptr;
  switch (second) {
    case 0xA4: return "ae";
    case 0xB6: return "oe";
    case 0xBC: return "ue";
    case 0x84: return "Ae";
    case 0x96: return "Oe";
    case 0x9C: return "Ue";
    case 0x9F: return "ss";
    default: return nullptr;
  }
}

// Length of a UTF-8 sequence from its lead byte; 1 for invalid lead bytes so
// the decoder always makes progress.
size_t sequenceLength(uint8_t lead) {
  if (lead >= 0xF0 && lead <= 0xF4) return 4;
  if (lead >= 0xE0) return 3;
  if (lead >= 0xC2) return 2;
  return 1;
}

}  // namespace

size_t toDisplayAscii(const char* in, char* out, size_t outSize) {
  if (out == nullptr || outSize == 0) return 0;
  size_t written = 0;
  const size_t capacity = outSize - 1;  // room for '\0'

  auto put = [&](const char* s) {
    for (; *s != '\0' && written < capacity; ++s) out[written++] = *s;
  };

  const uint8_t* p = reinterpret_cast<const uint8_t*>(in);
  while (p != nullptr && *p != 0 && written < capacity) {
    const uint8_t c = *p;
    if (c < 0x80) {
      out[written++] = (c < 0x20 || c == 0x7F) ? '?' : static_cast<char>(c);
      ++p;
      continue;
    }
    const size_t len = sequenceLength(c);
    // Do not read past a string that ends in the middle of a sequence
    size_t available = 1;
    while (available < len && p[available] != 0 && (p[available] & 0xC0) == 0x80) ++available;
    const char* replacement = (len == 2 && available == 2) ? latin1Replacement(c, p[1]) : nullptr;
    put(replacement != nullptr ? replacement : "?");
    p += available;
  }
  out[written] = '\0';
  return written;
}

}  // namespace text
