#include <unity.h>

#include "config.h"
#include "leds.h"
#include "protocol.h"

void setUp() {}
void tearDown() {}

namespace {

State stateFrom(const char* json) {
  State state;
  resetState(state);
  protocol::parseLine(json, state);
  return state;
}

leds::Rgb at(const leds::Animator& a, uint32_t now, uint8_t index) {
  leds::Rgb out[config::LED_COUNT];
  a.compute(now, out);
  return out[index];
}

void expectRgb(uint8_t r, uint8_t g, uint8_t b, leds::Rgb actual) {
  TEST_ASSERT_EQUAL_UINT8(r, actual.r);
  TEST_ASSERT_EQUAL_UINT8(g, actual.g);
  TEST_ASSERT_EQUAL_UINT8(b, actual.b);
}

}  // namespace

void test_all_dark_before_first_state() {
  leds::Animator a;
  for (uint8_t i = 0; i < config::LED_COUNT; ++i) expectRgb(0, 0, 0, at(a, 0, i));
}

void test_brightness_is_capped_at_20_percent() {
  leds::Animator a;
  a.setBrightnessPercent(100);
  a.apply(stateFrom("{\"cmd\":\"state\",\"ring\":{\"color\":\"#ffffff\",\"mode\":\"pulse\"},"
                    "\"slots\":[\"working\",\"waiting\",\"done\",\"open\",\"error\",\"idle\"],"
                    "\"fkeys\":\"on\",\"dock\":\"touch\"}"),
          0);
  for (uint32_t t = 0; t < 1500; t += 50) {
    leds::Rgb out[config::LED_COUNT];
    a.compute(t, out);
    for (const leds::Rgb& c : out) {
      TEST_ASSERT_LESS_OR_EQUAL(config::LED_MAX_BRIGHTNESS, c.r);
      TEST_ASSERT_LESS_OR_EQUAL(config::LED_MAX_BRIGHTNESS, c.g);
      TEST_ASSERT_LESS_OR_EQUAL(config::LED_MAX_BRIGHTNESS, c.b);
    }
  }
  // Solid white at the cap
  a.apply(stateFrom("{\"cmd\":\"state\",\"ring\":{\"color\":\"#ffffff\",\"mode\":\"solid\"}}"), 0);
  expectRgb(51, 51, 51, at(a, 0, 0));
  expectRgb(51, 51, 51, at(a, 0, 11));
}

void test_slot_colors() {
  leds::Animator a;
  a.apply(stateFrom("{\"cmd\":\"state\",\"slots\":[\"working\",\"waiting\",\"done\",\"open\",\"error\",\"idle\"]}"),
          0);
  expectRgb(0x3B * 51 / 255, 0x82 * 51 / 255, 0xF6 * 51 / 255, at(a, 0, 12));  // blue
  expectRgb(0xF5 * 51 / 255, 0x9E * 51 / 255, 0x0B * 51 / 255, at(a, 0, 13));  // orange
  expectRgb(0x22 * 51 / 255, 0xC5 * 51 / 255, 0x5E * 51 / 255, at(a, 0, 14));  // green
  expectRgb(0x22 * 51 / 255, 0xC5 * 51 / 255, 0x5E * 51 / 255, at(a, 0, 15));  // green
  expectRgb(0xEF * 51 / 255, 0x44 * 51 / 255, 0x44 * 51 / 255, at(a, 0, 16));  // red
  expectRgb(0, 0, 0, at(a, 0, 17));
}

void test_dock_states() {
  leds::Animator a;
  a.apply(stateFrom("{\"cmd\":\"state\",\"dock\":\"window\"}"), 0);
  // Teal #14B8A6, steady
  expectRgb(0x14 * 51 / 255, 0xB8 * 51 / 255, 0xA6 * 51 / 255, at(a, 0, 22));
  expectRgb(0x14 * 51 / 255, 0xB8 * 51 / 255, 0xA6 * 51 / 255, at(a, 777, 23));
  a.apply(stateFrom("{\"cmd\":\"state\",\"dock\":\"touch\"}"), 0);
  // Purple pulse: dim at the start of the period, bright in the middle
  TEST_ASSERT_LESS_THAN(at(a, 750, 22).b, at(a, 0, 22).b);
  a.apply(stateFrom("{\"cmd\":\"state\",\"dock\":\"empty\"}"), 0);
  expectRgb(0, 0, 0, at(a, 0, 22));
}

void test_flash_returns_to_previous_ring() {
  leds::Animator a;
  a.apply(stateFrom("{\"cmd\":\"state\",\"ring\":{\"color\":\"#0000ff\",\"mode\":\"solid\"}}"), 0);
  a.apply(stateFrom("{\"cmd\":\"state\",\"ring\":{\"color\":\"#ff0000\",\"mode\":\"flash\"}}"), 1000);
  expectRgb(51, 0, 0, at(a, 1000, 0));
  expectRgb(51, 0, 0, at(a, 1299, 0));
  expectRgb(0, 0, 51, at(a, 1300, 0));
  // A repeated flash state does not start a new flash
  a.apply(stateFrom("{\"cmd\":\"state\",\"ring\":{\"color\":\"#ff0000\",\"mode\":\"flash\"}}"), 2000);
  expectRgb(0, 0, 51, at(a, 2000, 0));
}

void test_offline_dims_ring_and_hides_the_rest() {
  leds::Animator a;
  a.apply(stateFrom("{\"cmd\":\"state\",\"ring\":{\"color\":\"#22c55e\",\"mode\":\"solid\"},"
                    "\"slots\":[\"waiting\"],\"dock\":\"present\"}"),
          0);
  a.setOffline(true);
  expectRgb(13, 13, 13, at(a, 0, 0));
  expectRgb(0, 0, 0, at(a, 0, 12));
  expectRgb(0, 0, 0, at(a, 0, 22));
  a.setOffline(false);
  expectRgb(0xF5 * 51 / 255, 0x9E * 51 / 255, 0x0B * 51 / 255, at(a, 0, 12));  // slot 1 waiting again
}

void test_lower_brightness_setting() {
  leds::Animator a;
  a.setBrightnessPercent(10);
  a.apply(stateFrom("{\"cmd\":\"state\",\"ring\":{\"color\":\"#ffffff\",\"mode\":\"solid\"}}"), 0);
  expectRgb(25, 25, 25, at(a, 0, 0));
}

int main() {
  UNITY_BEGIN();
  RUN_TEST(test_all_dark_before_first_state);
  RUN_TEST(test_brightness_is_capped_at_20_percent);
  RUN_TEST(test_slot_colors);
  RUN_TEST(test_dock_states);
  RUN_TEST(test_flash_returns_to_previous_ring);
  RUN_TEST(test_offline_dims_ring_and_hides_the_rest);
  RUN_TEST(test_lower_brightness_setting);
  return UNITY_END();
}
