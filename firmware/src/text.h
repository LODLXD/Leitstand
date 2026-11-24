#pragma once

#include <stddef.h>

// The DWIN fonts live in the display and only cover ASCII. Text from the host
// is UTF-8, so it is converted before sending. Hardware independent, tested in
// env:native.

namespace text {

// Converts UTF-8 `in` to display-safe ASCII in `out`:
//   ä ö ü -> ae oe ue, Ä Ö Ü -> Ae Oe Ue, ß -> ss, middle dot -> '-',
//   any other non-ASCII character or control character -> '?'.
// Always NUL-terminates `out` (if outSize > 0) and never writes past it, even
// for truncated or malformed UTF-8. Returns the number of characters written
// without the terminator.
size_t toDisplayAscii(const char* in, char* out, size_t outSize);

}  // namespace text
