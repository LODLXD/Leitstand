#pragma once

#include <stddef.h>

// Collects bytes from USB into lines. A line longer than the buffer is
// dropped completely (up to its '\n') instead of being cut, because half a
// JSON object is never useful. Hardware independent.
template <size_t Capacity>
class LineReader {
 public:
  // Returns the finished line (valid until the next call) or nullptr.
  const char* feed(char c) {
    if (c == '\n') {
      const bool dropped = overflow_;
      overflow_ = false;
      buffer_[length_] = '\0';
      length_ = 0;
      if (dropped) {
        ++droppedLines_;
        return nullptr;
      }
      return buffer_;
    }
    if (c == '\r' || overflow_) return nullptr;
    if (length_ >= Capacity - 1) {
      overflow_ = true;
      length_ = 0;
      return nullptr;
    }
    buffer_[length_++] = c;
    return nullptr;
  }

  size_t droppedLines() const { return droppedLines_; }

 private:
  char buffer_[Capacity];
  size_t length_ = 0;
  bool overflow_ = false;
  size_t droppedLines_ = 0;
};
