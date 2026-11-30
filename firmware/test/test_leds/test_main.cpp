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

constexpr uint8_t kMax = config::LED_MAX_BRIGHTNESS;
constexpr uint8_t kDim = kMax * 40 / 100;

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

void test_brightness_never_exceeds_the_cap() {
  leds::Animator a;
  a.setBrightnessPercent(100);
  a.apply(stateFrom("{\"cmd\":\"state\",\"ring\":{\"color\":\"#ffffff\",\"mode\":\"pulse\"},"
                    "\"slots\":[{\"color\":\"#ffffff\",\"mode\":\"on\"},{\"color\":\"#ffffff\",\"mode\":\"blink\"}],"
                    "\"agents\":[{\"color\":\"#ffffff\",\"mode\":\"pulse\"},{\"color\":\"#ffffff\",\"mode\":\"on\"}],"
                    "\"fkeys\":\"on\"}"),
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
  expectRgb(kMax, kMax, kMax, at(a, 0, config::LED_RING_FIRST));
  expectRgb(kMax, kMax, kMax, at(a, 0, config::LED_RING_FIRST + 11));
}

void test_light_modes_for_slots() {
  leds::Animator a;
  a.apply(stateFrom("{\"cmd\":\"state\",\"slots\":["
                    "{\"color\":\"#ffffff\",\"mode\":\"on\"},{\"color\":\"#ffffff\",\"mode\":\"dim\"},"
                    "{\"color\":\"#ffffff\",\"mode\":\"pulse\"},{\"color\":\"#ffffff\",\"mode\":\"blink\"},"
                    "{\"color\":\"#ffffff\",\"mode\":\"off\"}]}"),
          0);
  expectRgb(kMax, kMax, kMax, at(a, 0, config::LED_SLOT[0]));  // on: full allowed level
  expectRgb(kDim, kDim, kDim, at(a, 0, config::LED_SLOT[1]));  // dim: 40 %
  // pulse: dim at the start of the period, bright in the middle
  TEST_ASSERT_LESS_THAN(at(a, 750, config::LED_SLOT[2]).r, at(a, 0, config::LED_SLOT[2]).r);
  // blink: on for the first half of 500 ms, then off
  expectRgb(kMax, kMax, kMax, at(a, 0, config::LED_SLOT[3]));
  expectRgb(kMax, kMax, kMax, at(a, 249, config::LED_SLOT[3]));
  expectRgb(0, 0, 0, at(a, 250, config::LED_SLOT[3]));
  expectRgb(kMax, kMax, kMax, at(a, 500, config::LED_SLOT[3]));
  expectRgb(0, 0, 0, at(a, 0, config::LED_SLOT[4]));  // off
  expectRgb(0, 0, 0, at(a, 0, config::LED_SLOT[5]));  // missing
}

void test_agent_leds_use_their_colour() {
  leds::Animator a;
  a.apply(stateFrom("{\"cmd\":\"state\",\"agents\":["
                    "{\"color\":\"#ff0000\",\"mode\":\"on\"},{\"color\":\"#00ff00\",\"mode\":\"on\"},"
                    "{\"color\":\"#0000ff\",\"mode\":\"dim\"}]}"),
          0);
  expectRgb(kMax, 0, 0, at(a, 0, config::LED_AGENT[0]));
  expectRgb(0, kMax, 0, at(a, 0, config::LED_AGENT[1]));
  expectRgb(0, 0, kDim, at(a, 0, config::LED_AGENT[2]));
  expectRgb(0, 0, 0, at(a, 0, config::LED_AGENT[3]));
  // Agents do not touch the slot LEDs
  expectRgb(0, 0, 0, at(a, 0, config::LED_SLOT[0]));
}

void test_every_led_has_exactly_one_place() {
  // A typo in the wiring table would light two keys at once or leave one dark
  uint8_t uses[config::LED_COUNT] = {};
  for (uint8_t i : config::LED_AGENT) ++uses[i];
  for (uint8_t i : config::LED_SLOT) ++uses[i];
  for (uint8_t i : config::LED_FKEY) ++uses[i];
  for (uint8_t i = 0; i < config::LED_RING_COUNT; ++i) ++uses[config::LED_RING_FIRST + i];
  for (uint8_t i = 0; i < config::LED_COUNT; ++i) TEST_ASSERT_EQUAL_UINT8_MESSAGE(1, uses[i], "LED index used not exactly once");
}

void test_bottom_keys_follow_the_wiring() {
  leds::Animator a;
  a.apply(stateFrom("{\"cmd\":\"state\",\"fkeys\":\"on\"}"), 0);
  // Chain 10..13 runs left to right: confirm green, pause yellow, cancel red,
  // model blue, each at 70 % of the cap
  const auto dim = [](uint32_t rgb, uint8_t shift) { return static_cast<uint8_t>(((rgb >> shift) & 0xFF) * (kMax * 70 / 100) / 255); };
  const uint32_t expected[] = {0x00FF00, 0xFFA000, 0xFF0000, 0x0000FF};
  for (uint8_t i = 0; i < 4; ++i)
    expectRgb(dim(expected[i], 16), dim(expected[i], 8), dim(expected[i], 0), at(a, 0, 10 + i));
}

void test_bottom_key_colours_from_the_mac() {
  leds::Animator a;
  a.apply(stateFrom("{\"cmd\":\"state\",\"fkeys\":{\"confirm\":\"#ffffff\",\"model\":\"#ff00ff\"}}"), 0);
  const uint8_t level = kMax * 70 / 100;
  expectRgb(level, level, level, at(a, 0, config::LED_FKEY[0]));  // confirm as sent
  expectRgb(level, 0, 0, at(a, 0, config::LED_FKEY[1]));          // cancel left out: default red
  expectRgb(level, 0, level, at(a, 0, config::LED_FKEY[3]));      // model as sent
}

void test_flash_returns_to_previous_ring() {
  leds::Animator a;
  a.apply(stateFrom("{\"cmd\":\"state\",\"ring\":{\"color\":\"#0000ff\",\"mode\":\"solid\"}}"), 0);
  a.apply(stateFrom("{\"cmd\":\"state\",\"ring\":{\"color\":\"#ff0000\",\"mode\":\"flash\"}}"), 1000);
  expectRgb(kMax, 0, 0, at(a, 1000, config::LED_RING_FIRST));
  expectRgb(kMax, 0, 0, at(a, 1299, config::LED_RING_FIRST));
  expectRgb(0, 0, kMax, at(a, 1300, config::LED_RING_FIRST));
  // A repeated flash state does not start a new flash
  a.apply(stateFrom("{\"cmd\":\"state\",\"ring\":{\"color\":\"#ff0000\",\"mode\":\"flash\"}}"), 2000);
  expectRgb(0, 0, kMax, at(a, 2000, config::LED_RING_FIRST));
}

void test_offline_dims_ring_and_hides_the_rest() {
  leds::Animator a;
  a.apply(stateFrom("{\"cmd\":\"state\",\"ring\":{\"color\":\"#22c55e\",\"mode\":\"solid\"},"
                    "\"slots\":[{\"color\":\"#f59e0b\",\"mode\":\"on\"}],"
                    "\"agents\":[{\"color\":\"#f59e0b\",\"mode\":\"on\"}]}"),
          0);
  a.setOffline(true);
  expectRgb(13, 13, 13, at(a, 0, config::LED_RING_FIRST));
  expectRgb(0, 0, 0, at(a, 0, config::LED_SLOT[0]));
  expectRgb(0, 0, 0, at(a, 0, config::LED_AGENT[0]));
  a.setOffline(false);
  expectRgb(0xF5 * kMax / 255, 0x9E * kMax / 255, 0x0B * kMax / 255, at(a, 0, config::LED_SLOT[0]));  // slot 1 back
}

void test_lower_brightness_setting() {
  leds::Animator a;
  a.setBrightnessPercent(10);
  a.apply(stateFrom("{\"cmd\":\"state\",\"ring\":{\"color\":\"#ffffff\",\"mode\":\"solid\"}}"), 0);
  expectRgb(kMax * 10 / 100, kMax * 10 / 100, kMax * 10 / 100, at(a, 0, config::LED_RING_FIRST));  // 10 % of the cap
}

int main() {
  UNITY_BEGIN();
  RUN_TEST(test_all_dark_before_first_state);
  RUN_TEST(test_brightness_never_exceeds_the_cap);
  RUN_TEST(test_light_modes_for_slots);
  RUN_TEST(test_agent_leds_use_their_colour);
  RUN_TEST(test_every_led_has_exactly_one_place);
  RUN_TEST(test_bottom_keys_follow_the_wiring);
  RUN_TEST(test_bottom_key_colours_from_the_mac);
  RUN_TEST(test_flash_returns_to_previous_ring);
  RUN_TEST(test_offline_dims_ring_and_hides_the_rest);
  RUN_TEST(test_lower_brightness_setting);
  return UNITY_END();
}
