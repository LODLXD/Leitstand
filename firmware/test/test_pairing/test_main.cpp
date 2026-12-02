#include <string.h>
#include <unity.h>

#include "pairing.h"
#include "sha256.h"

void setUp() {}
void tearDown() {}

namespace {

// Same vectors as the Mac app's tests (companion/core/src/pairing.rs), so
// both sides provably compute the same signature.
uint8_t kKey[pairing::kKeySize];
const char* kNonce = "000102030405060708090a0b0c0d0e0f";

void fillKey() {
  for (size_t i = 0; i < sizeof(kKey); ++i) kKey[i] = static_cast<uint8_t>(i);
}

void digestHex(crypto::Sha256& sha, char* out) {
  uint8_t digest[crypto::kDigestSize];
  sha.finish(digest);
  crypto::toHex(digest, sizeof(digest), out);
}

}  // namespace

void test_sha256_known_values() {
  char hex[65];
  crypto::Sha256 sha;
  sha.update("abc");
  digestHex(sha, hex);
  TEST_ASSERT_EQUAL_STRING("ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad", hex);
  // More than one block, fed in uneven pieces
  for (int i = 0; i < 1000; i += 7) sha.update(reinterpret_cast<const uint8_t*>("aaaaaaa"), i + 7 <= 1000 ? 7 : 1000 - i);
  digestHex(sha, hex);
  TEST_ASSERT_EQUAL_STRING("41edece42d63e8d9bf515a9ba6932e1c20cbc9f5a5d134645adb5db1b9737ea3", hex);
}

void test_hmac_rfc4231_case_2() {
  crypto::HmacSha256 mac;
  mac.begin(reinterpret_cast<const uint8_t*>("Jefe"), 4);
  mac.update("what do ya want for nothing?");
  uint8_t digest[crypto::kDigestSize];
  mac.finish(digest);
  char hex[65];
  crypto::toHex(digest, sizeof(digest), hex);
  TEST_ASSERT_EQUAL_STRING("5bdcc146bf60754e6a042426089575c75a003f089d2739839dec58b964ec3843", hex);
}

void test_hex_is_strict() {
  uint8_t out[2];
  TEST_ASSERT_TRUE(crypto::fromHex("aB01", out, 2));
  TEST_ASSERT_EQUAL_HEX8(0xab, out[0]);
  TEST_ASSERT_FALSE(crypto::fromHex("ab0", out, 2));
  TEST_ASSERT_FALSE(crypto::fromHex("ab0g", out, 2));
  TEST_ASSERT_FALSE(crypto::fromHex(nullptr, out, 2));
}

void test_pairing_code() {
  fillKey();
  TEST_ASSERT_EQUAL_UINT32(811702, pairing::code(kKey));
  char text[16];
  pairing::formatCode(811702, text, sizeof(text));
  TEST_ASSERT_EQUAL_STRING("811 702", text);
  pairing::formatCode(5, text, sizeof(text));
  TEST_ASSERT_EQUAL_STRING("000 005", text);
}

void test_unpaired_lines_stay_as_they_are() {
  pairing::Signer signer;
  char line[192] = "{\"evt\":\"key\",\"key\":\"confirm\",\"press\":\"short\"}\n";
  const size_t length = strlen(line);
  TEST_ASSERT_EQUAL(length, signer.sign(line, length, sizeof(line)));
  TEST_ASSERT_EQUAL_STRING("{\"evt\":\"key\",\"key\":\"confirm\",\"press\":\"short\"}\n", line);
}

void test_paired_lines_are_signed_with_a_rising_counter() {
  fillKey();
  pairing::Signer signer;
  signer.setKey(kKey);
  char line[192] = "{\"evt\":\"key\",\"key\":\"confirm\",\"press\":\"short\"}\n";
  TEST_ASSERT_EQUAL_MESSAGE(0, signer.sign(line, strlen(line), sizeof(line)), "no session, nothing to send");

  TEST_ASSERT_FALSE(signer.startSession("00"));
  TEST_ASSERT_TRUE(signer.startSession("000102030405060708090A0B0C0D0E0F"));
  strcpy(line, "{\"evt\":\"key\",\"key\":\"confirm\",\"press\":\"short\"}\n");
  const size_t length = signer.sign(line, strlen(line), sizeof(line));
  TEST_ASSERT_EQUAL_STRING(
      "{\"evt\":\"key\",\"key\":\"confirm\",\"press\":\"short\",\"ctr\":1,\"sig\":\"3d711ee21822bfb17e5c6130646ed2b9\"}\n", line);
  TEST_ASSERT_EQUAL(strlen(line), length);

  strcpy(line, "{\"evt\":\"knob\",\"delta\":1}\n");
  signer.sign(line, strlen(line), sizeof(line));
  TEST_ASSERT_NOT_NULL(strstr(line, "\"ctr\":2,"));

  // A new connection starts over
  signer.startSession(kNonce);
  strcpy(line, "{\"evt\":\"knob\",\"delta\":1}\n");
  signer.sign(line, strlen(line), sizeof(line));
  TEST_ASSERT_NOT_NULL(strstr(line, "\"ctr\":1,"));
}

void test_too_small_buffers_send_nothing() {
  fillKey();
  pairing::Signer signer;
  signer.setKey(kKey);
  signer.startSession(kNonce);
  char line[64] = "{\"evt\":\"key\",\"key\":\"confirm\",\"press\":\"short\"}\n";
  TEST_ASSERT_EQUAL(0, signer.sign(line, strlen(line), sizeof(line)));
  char broken[64] = "not json\n";
  TEST_ASSERT_EQUAL(0, signer.sign(broken, strlen(broken), sizeof(broken)));
}

int main() {
  UNITY_BEGIN();
  RUN_TEST(test_sha256_known_values);
  RUN_TEST(test_hmac_rfc4231_case_2);
  RUN_TEST(test_hex_is_strict);
  RUN_TEST(test_pairing_code);
  RUN_TEST(test_unpaired_lines_stay_as_they_are);
  RUN_TEST(test_paired_lines_are_signed_with_a_rising_counter);
  RUN_TEST(test_too_small_buffers_send_nothing);
  return UNITY_END();
}
