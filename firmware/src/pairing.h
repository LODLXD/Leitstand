#pragma once

#include <stddef.h>
#include <stdint.h>

// Pairing with one Mac and signed events (docs/PROTOCOL.md, docs/SECURITY.md).
// Hardware independent: main.cpp keeps the key in NVS and passes it in.
//
// Key presses travel unsigned over USB and anyone on the line could send
// them. After pairing, the device signs every event with a key only it and
// the Mac know, over a random nonce the Mac sends per connection and a
// counter, so the Mac can tell real presses from forged or replayed ones.

namespace pairing {

constexpr size_t kKeySize = 32;
constexpr size_t kNonceSize = 16;
// Both keys (Bestätigen and Abbrechen) held this long accept a new key
constexpr uint32_t kHoldMs = 3000;
// A pairing request nobody confirms on the device expires
constexpr uint32_t kRequestTimeoutMs = 60000;
// Signature: the first 16 bytes of HMAC-SHA256, as 32 hex digits
constexpr size_t kSigBytes = 16;

// The six digits both sides show while pairing, to compare by eye.
uint32_t code(const uint8_t key[kKeySize]);
// "123 456"
void formatCode(uint32_t code, char* out, size_t size);

class Signer {
 public:
  // The key from NVS at boot (nullptr: not paired).
  void setKey(const uint8_t* key);
  bool paired() const { return paired_; }
  const uint8_t* key() const { return key_; }

  // New connection: a fresh nonce from the Mac, the counter starts over.
  // Without one, a paired device sends nothing (the Mac would drop it).
  bool startSession(const char* nonceHex);
  bool hasSession() const { return hasSession_; }

  // Signs an event line in place: `{"evt":...}\n` becomes
  // `{"evt":...,"ctr":N,"sig":"<hex>"}\n`. The signature covers the nonce
  // (as hex text) and the line exactly up to the counter, so the Mac checks
  // the bytes it received without rebuilding JSON. Unpaired: line unchanged.
  // Returns the new length, 0 if it must not be sent (paired without a
  // session, or the buffer is too small).
  size_t sign(char* line, size_t length, size_t size);

 private:
  bool paired_ = false;
  uint8_t key_[kKeySize] = {};
  bool hasSession_ = false;
  char nonce_[2 * kNonceSize + 1] = {};
  uint32_t counter_ = 0;
};

}  // namespace pairing
