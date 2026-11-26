#include <string.h>
#include <unity.h>

#include "text.h"

void setUp() {}
void tearDown() {}

namespace {
char buffer[64];

const char* convert(const char* in, size_t size = sizeof(buffer)) {
  memset(buffer, 'X', sizeof(buffer));
  text::toDisplayAscii(in, buffer, size);
  return buffer;
}
}  // namespace

void test_plain_ascii_is_unchanged() {
  TEST_ASSERT_EQUAL_STRING("Website-Relaunch 0:55h", convert("Website-Relaunch 0:55h"));
}

void test_umlauts_and_sharp_s() {
  TEST_ASSERT_EQUAL_STRING("Modell waehlen", convert("Modell w\xC3\xA4hlen"));
  TEST_ASSERT_EQUAL_STRING("AeOeUe aeoeue ss", convert("\xC3\x84\xC3\x96\xC3\x9C \xC3\xA4\xC3\xB6\xC3\xBC \xC3\x9F"));
  TEST_ASSERT_EQUAL_STRING("Rad: waehlen - Druecken", convert("Rad: w\xC3\xA4hlen \xC2\xB7 Dr\xC3\xBC" "cken"));
}

void test_other_characters_become_question_marks() {
  // e acute, check mark (3 bytes), emoji (4 bytes), tab
  TEST_ASSERT_EQUAL_STRING("caf? ? ? a?b", convert("caf\xC3\xA9 \xE2\x9C\x93 \xF0\x9F\x98\x80 a\tb"));
}

void test_malformed_utf8_does_not_overrun() {
  TEST_ASSERT_EQUAL_STRING("a?", convert("a\xC3"));          // cut after lead byte
  TEST_ASSERT_EQUAL_STRING("?b", convert("\xE2\x9C" "b"));   // cut 3-byte sequence
  TEST_ASSERT_EQUAL_STRING("??", convert("\x80\xFF"));       // stray bytes
}

void test_truncates_and_terminates() {
  TEST_ASSERT_EQUAL(4u, text::toDisplayAscii("Leitstand", buffer, 5));
  TEST_ASSERT_EQUAL_STRING("Leit", buffer);
  // A replacement that does not fit is cut, never written past the end
  TEST_ASSERT_EQUAL_STRING("wa", convert("w\xC3\xA4hlen", 3));
  TEST_ASSERT_EQUAL('X', buffer[3]);
  TEST_ASSERT_EQUAL(0u, text::toDisplayAscii("abc", buffer, 1));
  TEST_ASSERT_EQUAL_STRING("", buffer);
  TEST_ASSERT_EQUAL_STRING("", convert(nullptr));
}

int main() {
  UNITY_BEGIN();
  RUN_TEST(test_plain_ascii_is_unchanged);
  RUN_TEST(test_umlauts_and_sharp_s);
  RUN_TEST(test_other_characters_become_question_marks);
  RUN_TEST(test_malformed_utf8_does_not_overrun);
  RUN_TEST(test_truncates_and_terminates);
  return UNITY_END();
}
