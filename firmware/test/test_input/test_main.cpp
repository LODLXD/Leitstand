#include <unity.h>

#include "config.h"
#include "input.h"

using input::Press;

void setUp() {}
void tearDown() {}

namespace {

// Feeds a level from `from` to `to` (exclusive) in 1 ms steps, returns the
// last event that came out
Press hold(input::Button& b, bool level, uint32_t from, uint32_t to, int* events = nullptr) {
  Press last = Press::None;
  for (uint32_t t = from; t < to; ++t) {
    const Press p = b.update(level, t);
    if (p != Press::None) {
      last = p;
      if (events) ++*events;
    }
  }
  return last;
}

int8_t turn(input::Encoder& e, const uint8_t* states, int count) {
  int8_t sum = 0;
  for (int i = 0; i < count; ++i) sum = static_cast<int8_t>(sum + e.update(states[i] & 2, states[i] & 1));
  return sum;
}

}  // namespace

void test_short_press_on_release() {
  input::Button b;
  hold(b, false, 0, 10);
  TEST_ASSERT_EQUAL(static_cast<int>(Press::None), static_cast<int>(hold(b, true, 10, 200)));
  TEST_ASSERT_EQUAL(static_cast<int>(Press::Short), static_cast<int>(hold(b, false, 200, 260)));
}

void test_long_press_once_when_reached() {
  input::Button b;
  int events = 0;
  const Press p = hold(b, true, 0, 2000, &events);
  TEST_ASSERT_EQUAL(static_cast<int>(Press::Long), static_cast<int>(p));
  TEST_ASSERT_EQUAL(1, events);
  // Release after a long press reports nothing
  TEST_ASSERT_EQUAL(static_cast<int>(Press::None), static_cast<int>(hold(b, false, 2000, 2100)));
}

void test_bounces_are_ignored() {
  input::Button b;
  int events = 0;
  // 5 ms bursts never reach the 20 ms debounce time
  for (uint32_t t = 0; t < 200; t += 10) {
    hold(b, true, t, t + 5, &events);
    hold(b, false, t + 5, t + 10, &events);
  }
  TEST_ASSERT_EQUAL(0, events);
}

void test_encoder_one_step_per_detent() {
  input::Encoder e(4);
  const uint8_t cw[] = {1, 0, 2, 3};   // 11 -> 01 -> 00 -> 10 -> 11
  const uint8_t ccw[] = {2, 0, 1, 3};  // the other way round
  TEST_ASSERT_EQUAL(1, turn(e, cw, 4));
  TEST_ASSERT_EQUAL(1, turn(e, cw, 4));
  TEST_ASSERT_EQUAL(-1, turn(e, ccw, 4));
}

void test_encoder_half_turn_and_back_is_nothing() {
  input::Encoder e(4);
  const uint8_t wiggle[] = {1, 0, 1, 3};
  TEST_ASSERT_EQUAL(0, turn(e, wiggle, 4));
  // A bounce on one line inside a detent does not count twice
  const uint8_t bouncy[] = {1, 3, 1, 0, 2, 3};
  TEST_ASSERT_EQUAL(1, turn(e, bouncy, 6));
}

void test_encoder_two_steps_per_detent() {
  input::Encoder e(2);
  const uint8_t cw[] = {1, 0, 2, 3};
  TEST_ASSERT_EQUAL(2, turn(e, cw, 4));
}

int main() {
  UNITY_BEGIN();
  RUN_TEST(test_short_press_on_release);
  RUN_TEST(test_long_press_once_when_reached);
  RUN_TEST(test_bounces_are_ignored);
  RUN_TEST(test_encoder_one_step_per_detent);
  RUN_TEST(test_encoder_half_turn_and_back_is_nothing);
  RUN_TEST(test_encoder_two_steps_per_detent);
  return UNITY_END();
}
