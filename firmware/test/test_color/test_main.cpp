#include <unity.h>

#include "color_util.h"

void setUp() {}
void tearDown() {}

void test_rgb565_primaries() {
  TEST_ASSERT_EQUAL_HEX16(0xFFFF, color::rgb565(0xFF, 0xFF, 0xFF));
  TEST_ASSERT_EQUAL_HEX16(0x0000, color::rgb565(0, 0, 0));
  TEST_ASSERT_EQUAL_HEX16(0xF800, color::rgb565(0xFF, 0, 0));
  TEST_ASSERT_EQUAL_HEX16(0x07E0, color::rgb565(0, 0xFF, 0));
  TEST_ASSERT_EQUAL_HEX16(0x001F, color::rgb565(0, 0, 0xFF));
}

void test_rgb565_from_packed_matches_channels() {
  // Background colour of all views
  TEST_ASSERT_EQUAL_HEX16(color::rgb565(0x0D, 0x10, 0x14), color::rgb565(0x0D1014u));
  TEST_ASSERT_EQUAL_HEX16(0x0882, color::rgb565(0x0D1014u));
}

void test_parse_hex_accepts_both_cases() {
  uint32_t value = 0;
  TEST_ASSERT_TRUE(color::parseHex("#22c55e", value));
  TEST_ASSERT_EQUAL_HEX32(0x22C55E, value);
  TEST_ASSERT_TRUE(color::parseHex("#7F77DD", value));
  TEST_ASSERT_EQUAL_HEX32(0x7F77DD, value);
}

void test_parse_hex_rejects_invalid_and_keeps_value() {
  const char* invalid[] = {nullptr, "", "#", "22c55e", "#22c55", "#22c55e0", "#22c55g", "#fff"};
  for (const char* text : invalid) {
    uint32_t value = 0x123456;
    TEST_ASSERT_FALSE(color::parseHex(text, value));
    TEST_ASSERT_EQUAL_HEX32(0x123456, value);
  }
}

int main() {
  UNITY_BEGIN();
  RUN_TEST(test_rgb565_primaries);
  RUN_TEST(test_rgb565_from_packed_matches_channels);
  RUN_TEST(test_parse_hex_accepts_both_cases);
  RUN_TEST(test_parse_hex_rejects_invalid_and_keeps_value);
  return UNITY_END();
}
