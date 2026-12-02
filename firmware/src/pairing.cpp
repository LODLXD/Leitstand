#include "pairing.h"

#include <stdio.h>
#include <string.h>

#include "sha256.h"

namespace pairing {

uint32_t code(const uint8_t key[kKeySize]) {
  crypto::HmacSha256 mac;
  mac.begin(key, kKeySize);
  mac.update("leitstand-pairing-code");
  uint8_t digest[crypto::kDigestSize];
  mac.finish(digest);
  const uint32_t value = (static_cast<uint32_t>(digest[0]) << 24) | (static_cast<uint32_t>(digest[1]) << 16) |
                         (static_cast<uint32_t>(digest[2]) << 8) | digest[3];
  return value % 1000000;
}

void formatCode(uint32_t value, char* out, size_t size) {
  snprintf(out, size, "%03u %03u", static_cast<unsigned>(value / 1000 % 1000), static_cast<unsigned>(value % 1000));
}

void Signer::setKey(const uint8_t* key) {
  paired_ = key != nullptr;
  if (paired_) {
    memcpy(key_, key, kKeySize);
  } else {
    memset(key_, 0, kKeySize);
  }
  counter_ = 0;
}

bool Signer::startSession(const char* nonceHex) {
  uint8_t nonce[kNonceSize];
  if (!crypto::fromHex(nonceHex, nonce, kNonceSize)) return false;
  // Kept as lowercase hex: the Mac signs over the same text
  crypto::toHex(nonce, kNonceSize, nonce_);
  hasSession_ = true;
  counter_ = 0;
  return true;
}

size_t Signer::sign(char* line, size_t length, size_t size) {
  if (!paired_) return length;
  if (!hasSession_) return 0;
  // Expect exactly one object followed by '\n'
  if (length < 3 || line[length - 1] != '\n' || line[length - 2] != '}') return 0;
  size_t n = length - 2;  // drop "}\n"
  const int added = snprintf(line + n, size - n, ",\"ctr\":%lu", static_cast<unsigned long>(counter_ + 1));
  if (added <= 0 || n + static_cast<size_t>(added) >= size) return 0;
  n += static_cast<size_t>(added);

  crypto::HmacSha256 mac;
  mac.begin(key_, kKeySize);
  mac.update(nonce_);
  mac.update(reinterpret_cast<const uint8_t*>(line), n);
  uint8_t digest[crypto::kDigestSize];
  mac.finish(digest);
  char sig[2 * kSigBytes + 1];
  crypto::toHex(digest, kSigBytes, sig);

  const int tail = snprintf(line + n, size - n, ",\"sig\":\"%s\"}\n", sig);
  if (tail <= 0 || n + static_cast<size_t>(tail) >= size) return 0;
  ++counter_;
  return n + static_cast<size_t>(tail);
}

}  // namespace pairing
