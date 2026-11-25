#include <unity.h>

#include "device.h"

void setUp() {}
void tearDown() {}

using config::KeyGroup;
using protocol::Input;

namespace {
const char* kMain = "{\"cmd\":\"state\",\"view\":\"main\"}";
const char* kCritical = "{\"cmd\":\"state\",\"view\":\"critical\"}";
}  // namespace

void test_boot_until_first_state() {
  Device device;
  device.begin(0);
  TEST_ASSERT_EQUAL(static_cast<int>(View::Boot), static_cast<int>(device.shownView()));
  device.handleLine("{\"cmd\":\"ping\"}", 100);
  TEST_ASSERT_EQUAL(static_cast<int>(View::Boot), static_cast<int>(device.shownView()));
  device.handleLine(kMain, 200);
  TEST_ASSERT_EQUAL(static_cast<int>(View::Main), static_cast<int>(device.shownView()));
}

void test_offline_after_five_seconds_and_back() {
  Device device;
  device.begin(0);
  device.handleLine(kMain, 1000);
  device.tick(5999);
  TEST_ASSERT_EQUAL(static_cast<int>(View::Main), static_cast<int>(device.shownView()));
  device.tick(6000);
  TEST_ASSERT_EQUAL(static_cast<int>(View::Offline), static_cast<int>(device.shownView()));
  // Garbage is no sign of life
  device.handleLine("not json", 7000);
  TEST_ASSERT_EQUAL(static_cast<int>(View::Offline), static_cast<int>(device.shownView()));
  // Any valid command is, even an unknown one
  device.handleLine("{\"cmd\":\"future\"}", 8000);
  TEST_ASSERT_EQUAL(static_cast<int>(View::Main), static_cast<int>(device.shownView()));
  TEST_ASSERT_TRUE(device.screenChanged());
}

void test_offline_also_without_any_state() {
  Device device;
  device.begin(0);
  device.tick(5000);
  TEST_ASSERT_EQUAL(static_cast<int>(View::Offline), static_cast<int>(device.shownView()));
}

void test_entering_critical_beeps_long_once() {
  Device device;
  device.begin(0);
  device.handleLine(kMain, 0);
  TEST_ASSERT_FALSE(device.beeper().isOn(1));
  device.handleLine(kCritical, 1000);
  TEST_ASSERT_TRUE(device.beeper().isOn(1001));
  TEST_ASSERT_TRUE(device.beeper().isOn(1399));
  TEST_ASSERT_FALSE(device.beeper().isOn(1400));
  // Further critical states (e.g. a ticking time) do not beep again
  device.handleLine(kCritical, 2000);
  TEST_ASSERT_FALSE(device.beeper().isOn(2001));
  // Leaving and coming back does
  device.handleLine(kMain, 3000);
  device.handleLine(kCritical, 4000);
  TEST_ASSERT_TRUE(device.beeper().isOn(4001));
}

void test_critical_beep_respects_sound_off() {
  Device device;
  device.begin(0);
  device.handleLine("{\"cmd\":\"sound\",\"on\":false}", 0);
  device.handleLine(kCritical, 100);
  TEST_ASSERT_FALSE(device.beeper().isOn(101));
}

void test_input_filter_follows_the_shown_view() {
  Device device;
  device.begin(0);
  device.handleLine(kCritical, 0);
  TEST_ASSERT_FALSE(device.eventAllowed(Input::Knob, KeyGroup::Slot));
  TEST_ASSERT_FALSE(device.eventAllowed(Input::KnobPress, KeyGroup::Slot));
  TEST_ASSERT_FALSE(device.eventAllowed(Input::Key, KeyGroup::Confirm));
  TEST_ASSERT_TRUE(device.eventAllowed(Input::Key, KeyGroup::Cancel));
  device.handleLine(kMain, 100);
  TEST_ASSERT_TRUE(device.eventAllowed(Input::Key, KeyGroup::Confirm));
  TEST_ASSERT_TRUE(device.eventAllowed(Input::Knob, KeyGroup::Slot));
}

void test_backlight_from_brightness() {
  Device device;
  device.begin(0);
  uint8_t level = 0;
  TEST_ASSERT_FALSE(device.takeBacklight(level));
  device.handleLine("{\"cmd\":\"brightness\",\"display\":100}", 0);
  TEST_ASSERT_TRUE(device.takeBacklight(level));
  TEST_ASSERT_EQUAL_HEX8(0xFF, level);
  TEST_ASSERT_FALSE(device.takeBacklight(level));
  device.handleLine("{\"cmd\":\"brightness\",\"display\":0}", 0);
  TEST_ASSERT_TRUE(device.takeBacklight(level));
  TEST_ASSERT_EQUAL_HEX8(0x1F, level);
  device.handleLine("{\"cmd\":\"brightness\",\"leds\":50}", 0);
  TEST_ASSERT_FALSE(device.takeBacklight(level));
}

void test_take_screen_clears_changed_flag() {
  Device device;
  device.begin(0);
  ui::Screen screen;
  TEST_ASSERT_TRUE(device.screenChanged());
  device.takeScreen(screen, "0.2.0");
  TEST_ASSERT_EQUAL(static_cast<int>(View::Boot), static_cast<int>(screen.view));
  TEST_ASSERT_FALSE(device.screenChanged());
  device.handleLine("{\"cmd\":\"ping\"}", 10);
  TEST_ASSERT_FALSE(device.screenChanged());
  device.handleLine(kMain, 20);
  TEST_ASSERT_TRUE(device.screenChanged());
}

int main() {
  UNITY_BEGIN();
  RUN_TEST(test_boot_until_first_state);
  RUN_TEST(test_offline_after_five_seconds_and_back);
  RUN_TEST(test_offline_also_without_any_state);
  RUN_TEST(test_entering_critical_beeps_long_once);
  RUN_TEST(test_critical_beep_respects_sound_off);
  RUN_TEST(test_input_filter_follows_the_shown_view);
  RUN_TEST(test_backlight_from_brightness);
  RUN_TEST(test_take_screen_clears_changed_flag);
  return UNITY_END();
}
