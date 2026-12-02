#pragma once

#include <stddef.h>
#include <stdint.h>

// SHA-256 and HMAC-SHA256 (FIPS 180-4, RFC 2104), own and hardware
// independent, so signing key presses is tested in env:native as well. Only
// used to sign events for the paired Mac (docs/SECURITY.md); speed does not
// matter at a few events per second.

namespace crypto {

constexpr size_t kDigestSize = 32;
constexpr size_t kBlockSize = 64;

class Sha256 {
 public:
  Sha256() { reset(); }
  void reset();
  void update(const uint8_t* data, size_t len);
  void update(const char* text);
  void finish(uint8_t out[kDigestSize]);

 private:
  void block(const uint8_t* data);
  uint32_t h_[8];
  uint8_t buffer_[kBlockSize];
  size_t used_;
  uint64_t bits_;
};

class HmacSha256 {
 public:
  void begin(const uint8_t* key, size_t keyLen);
  void update(const uint8_t* data, size_t len) { inner_.update(data, len); }
  void update(const char* text) { inner_.update(text); }
  void finish(uint8_t out[kDigestSize]);

 private:
  Sha256 inner_;
  uint8_t outerPad_[kBlockSize];
};

// Lowercase hex of `len` bytes into `out` (2 * len + 1 chars incl. '\0').
void toHex(const uint8_t* data, size_t len, char* out);
// Exactly 2 * len hex digits (either case) into `out`; false otherwise.
bool fromHex(const char* hex, uint8_t* out, size_t len);

}  // namespace crypto
