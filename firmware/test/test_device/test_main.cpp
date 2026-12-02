#include <string.h>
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

namespace {
// 32 bytes 00..1f and 16 bytes 00..0f, as in test_pairing
const char* kPair = "{\"cmd\":\"pair\",\"key\":\"000102030405060708090a0b0c0d0e0f101112131415161718191a1b1c1d1e1f\"}";
const char* kSession = "{\"cmd\":\"session\",\"nonce\":\"000102030405060708090a0b0c0d0e0f\"}";
}  // namespace

void test_pairing_needs_both_keys_held_on_the_device() {
  Device device;
  device.begin(0);
  device.handleLine(kMain, 0);
  device.handleLine(kSession, 0);
  TEST_ASSERT_FALSE(device.paired());
  device.handleLine(kPair, 100);
  TEST_ASSERT_EQUAL(static_cast<int>(View::Pairing), static_cast<int>(device.shownView()));
  TEST_ASSERT_FALSE_MESSAGE(device.eventAllowed(Input::Key, KeyGroup::Confirm), "keys belong to the request");
  ui::Screen screen;
  device.takeScreen(screen, "0.8.0");
  TEST_ASSERT_EQUAL_STRING("811 702", screen.regions[0].texts[0].text);

  // Let go too early: nothing
  device.pairingKeys(true, 200);
  device.pairingKeys(true, 3100);
  device.pairingKeys(false, 3150);
  device.pairingKeys(true, 3200);
  device.pairingKeys(true, 6100);
  TEST_ASSERT_FALSE(device.paired());
  uint8_t key[pairing::kKeySize];
  TEST_ASSERT_FALSE(device.takeNewKey(key));

  device.pairingKeys(true, 6200);
  TEST_ASSERT_TRUE(device.paired());
  TEST_ASSERT_EQUAL(static_cast<int>(View::Main), static_cast<int>(device.shownView()));
  TEST_ASSERT_TRUE(device.takeNewKey(key));
  TEST_ASSERT_EQUAL_HEX8(0x1f, key[31]);
  TEST_ASSERT_FALSE_MESSAGE(device.takeNewKey(key), "taken once");
  char line[192];
  TEST_ASSERT_TRUE(device.takeEvent(line, sizeof(line)) > 0);
  TEST_ASSERT_EQUAL_STRING("{\"evt\":\"paired\",\"ctr\":1,\"sig\":\"465b8ca7b7b933b37dea782384359a89\"}\n", line);
  TEST_ASSERT_EQUAL(0, device.takeEvent(line, sizeof(line)));

  // From now on events are signed
  strcpy(line, "{\"evt\":\"knob\",\"delta\":1}\n");
  TEST_ASSERT_TRUE(device.signEvent(line, strlen(line), sizeof(line)) > 0);
  TEST_ASSERT_NOT_NULL(strstr(line, "\"ctr\":2,\"sig\":\""));
}

void test_an_unconfirmed_pairing_request_expires() {
  Device device;
  device.begin(0);
  device.handleLine(kMain, 0);
  device.handleLine(kPair, 0);
  for (uint32_t t = 1000; t <= pairing::kRequestTimeoutMs; t += 1000) device.handleLine(kMain, t);  // Mac keeps sending
  device.tick(pairing::kRequestTimeoutMs);
  TEST_ASSERT_EQUAL(static_cast<int>(View::Main), static_cast<int>(device.shownView()));
  device.pairingKeys(true, pairing::kRequestTimeoutMs + 1);
  device.pairingKeys(true, pairing::kRequestTimeoutMs + 5000);
  TEST_ASSERT_FALSE(device.paired());
  // A broken key is not even shown
  device.handleLine("{\"cmd\":\"pair\",\"key\":\"xyz\"}", 70000);
  TEST_ASSERT_EQUAL(static_cast<int>(View::Main), static_cast<int>(device.shownView()));
}

void test_a_stored_key_signs_after_the_session_starts() {
  uint8_t key[pairing::kKeySize];
  for (size_t i = 0; i < sizeof(key); ++i) key[i] = static_cast<uint8_t>(i);
  Device device;
  device.begin(0);
  device.setStoredKey(key);
  TEST_ASSERT_TRUE(device.paired());
  char line[192] = "{\"evt\":\"key\",\"key\":\"confirm\",\"press\":\"short\"}\n";
  TEST_ASSERT_EQUAL_MESSAGE(0, device.signEvent(line, strlen(line), sizeof(line)), "no nonce yet");
  device.handleLine(kSession, 10);
  strcpy(line, "{\"evt\":\"key\",\"key\":\"confirm\",\"press\":\"short\"}\n");
  device.signEvent(line, strlen(line), sizeof(line));
  TEST_ASSERT_EQUAL_STRING(
      "{\"evt\":\"key\",\"key\":\"confirm\",\"press\":\"short\",\"ctr\":1,\"sig\":\"3d711ee21822bfb17e5c6130646ed2b9\"}\n", line);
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
  RUN_TEST(test_pairing_needs_both_keys_held_on_the_device);
  RUN_TEST(test_an_unconfirmed_pairing_request_expires);
  RUN_TEST(test_a_stored_key_signs_after_the_session_starts);
  return UNITY_END();
}
