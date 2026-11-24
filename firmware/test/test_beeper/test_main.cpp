#include <unity.h>

#include "beeper.h"

void setUp() {}
void tearDown() {}

void test_click_is_15_ms() {
  beeper::Sequencer s;
  s.play(beeper::Pattern::Click, 1000);
  TEST_ASSERT_TRUE(s.isOn(1000));
  TEST_ASSERT_TRUE(s.isOn(1014));
  TEST_ASSERT_FALSE(s.isOn(1015));
  TEST_ASSERT_FALSE(s.isOn(2000));
}

void test_double_is_two_beeps_with_pause() {
  beeper::Sequencer s;
  s.play(beeper::Pattern::Double, 0);
  TEST_ASSERT_TRUE(s.isOn(59));
  TEST_ASSERT_FALSE(s.isOn(60));
  TEST_ASSERT_FALSE(s.isOn(139));
  TEST_ASSERT_TRUE(s.isOn(140));
  TEST_ASSERT_TRUE(s.isOn(199));
  TEST_ASSERT_FALSE(s.isOn(200));
}

void test_long_is_400_ms_and_survives_millis_overflow() {
  beeper::Sequencer s;
  s.play(beeper::Pattern::Long, 0xFFFFFF00u);
  TEST_ASSERT_TRUE(s.isOn(0xFFFFFF00u + 399));
  TEST_ASSERT_TRUE(s.isOn(0x00000080u));  // wrapped, 384 ms in
  TEST_ASSERT_FALSE(s.isOn(0x00000090u));  // 400 ms in
}

void test_sound_off_silences_and_blocks() {
  beeper::Sequencer s;
  s.play(beeper::Pattern::Long, 0);
  s.setEnabled(false);
  TEST_ASSERT_FALSE(s.isOn(10));
  s.play(beeper::Pattern::Click, 20);
  TEST_ASSERT_FALSE(s.isOn(21));
  s.setEnabled(true);
  s.play(beeper::Pattern::Click, 30);
  TEST_ASSERT_TRUE(s.isOn(31));
}

void test_parse_pattern() {
  beeper::Pattern p = beeper::Pattern::None;
  TEST_ASSERT_TRUE(beeper::parsePattern("double", p));
  TEST_ASSERT_EQUAL(static_cast<int>(beeper::Pattern::Double), static_cast<int>(p));
  TEST_ASSERT_FALSE(beeper::parsePattern("siren", p));
  TEST_ASSERT_FALSE(beeper::parsePattern(nullptr, p));
}

int main() {
  UNITY_BEGIN();
  RUN_TEST(test_click_is_15_ms);
  RUN_TEST(test_double_is_two_beeps_with_pause);
  RUN_TEST(test_long_is_400_ms_and_survives_millis_overflow);
  RUN_TEST(test_sound_off_silences_and_blocks);
  RUN_TEST(test_parse_pattern);
  return UNITY_END();
}
