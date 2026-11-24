#include <string.h>
#include <unity.h>

#include "protocol.h"

void setUp() {}
void tearDown() {}

using protocol::CommandType;
using protocol::Input;

namespace {

const char* kExample =
    "{\"cmd\":\"state\",\"view\":\"main\","
    "\"header\":{\"title\":\"Kliqtape\",\"color\":\"#22c55e\",\"time\":\"1:42h\"},"
    "\"lines\":[{\"text\":\"Wochenbericht\",\"right\":\"0:55h\",\"style\":\"alert\",\"note\":\"Agent 1 wartet\"},"
    "{\"text\":\"Gartenplaner\",\"right\":\"0:20h\",\"style\":\"normal\",\"note\":\"\"}],"
    "\"footer\":\"Agent 1 wartet auf dich\",\"ring\":{\"color\":\"#22c55e\",\"mode\":\"solid\"},"
    "\"slots\":[\"waiting\",\"working\",\"open\",\"open\",\"idle\",\"idle\"],\"fkeys\":\"on\",\"dock\":\"present\","
    "\"window\":{\"label\":\"SSH Pi\",\"remaining\":\"12 min\"}}";

CommandType parse(const char* line) {
  State state;
  resetState(state);
  return protocol::parseLine(line, state).type;
}

}  // namespace

void test_invalid_lines_are_dropped() {
  TEST_ASSERT_EQUAL(static_cast<int>(CommandType::Invalid), static_cast<int>(parse("")));
  TEST_ASSERT_EQUAL(static_cast<int>(CommandType::Invalid), static_cast<int>(parse("{\"cmd\":\"state\"")));
  TEST_ASSERT_EQUAL(static_cast<int>(CommandType::Invalid), static_cast<int>(parse("[1,2]")));
  TEST_ASSERT_EQUAL(static_cast<int>(CommandType::Invalid), static_cast<int>(parse("{\"evt\":\"key\"}")));
  TEST_ASSERT_EQUAL(static_cast<int>(CommandType::Invalid), static_cast<int>(parse("{\"cmd\":5}")));
  State unused;
  TEST_ASSERT_EQUAL(static_cast<int>(CommandType::Invalid), static_cast<int>(protocol::parseLine(nullptr, unused).type));
  // Nesting deeper than our messages
  TEST_ASSERT_EQUAL(static_cast<int>(CommandType::Invalid),
                    static_cast<int>(parse("{\"cmd\":\"ping\",\"a\":{\"b\":{\"c\":{\"d\":{}}}}}")));
}

void test_unknown_command_and_fields_are_ignored() {
  TEST_ASSERT_EQUAL(static_cast<int>(CommandType::Unknown), static_cast<int>(parse("{\"cmd\":\"reboot\"}")));
  TEST_ASSERT_EQUAL(static_cast<int>(CommandType::Ping), static_cast<int>(parse("{\"cmd\":\"ping\",\"extra\":[1]}")));
}

void test_full_state_example() {
  State state;
  resetState(state);
  const protocol::Command c = protocol::parseLine(kExample, state);
  TEST_ASSERT_EQUAL(static_cast<int>(CommandType::State), static_cast<int>(c.type));
  TEST_ASSERT_EQUAL(static_cast<int>(View::Main), static_cast<int>(state.view));
  TEST_ASSERT_EQUAL_STRING("Kliqtape", state.title);
  TEST_ASSERT_EQUAL_STRING("1:42h", state.time);
  TEST_ASSERT_EQUAL_HEX32(0x22C55E, state.headerColor);
  TEST_ASSERT_EQUAL(2, state.lineCount);
  TEST_ASSERT_EQUAL_STRING("Wochenbericht", state.lines[0].text);
  TEST_ASSERT_EQUAL_STRING("0:55h", state.lines[0].right);
  TEST_ASSERT_EQUAL_STRING("Agent 1 wartet", state.lines[0].note);
  TEST_ASSERT_EQUAL(static_cast<int>(Style::Alert), static_cast<int>(state.lines[0].style));
  TEST_ASSERT_EQUAL(-1, state.lines[0].bar);
  TEST_ASSERT_EQUAL_STRING("Agent 1 wartet auf dich", state.footer);
  TEST_ASSERT_EQUAL(static_cast<int>(RingMode::Solid), static_cast<int>(state.ringMode));
  TEST_ASSERT_EQUAL(static_cast<int>(SlotState::Waiting), static_cast<int>(state.slots[0]));
  TEST_ASSERT_EQUAL(static_cast<int>(SlotState::Idle), static_cast<int>(state.slots[5]));
  TEST_ASSERT_TRUE(state.fkeys);
  TEST_ASSERT_EQUAL(static_cast<int>(Dock::Present), static_cast<int>(state.dock));
  TEST_ASSERT_TRUE(state.hasWindow);
  TEST_ASSERT_EQUAL_STRING("SSH Pi", state.windowLabel);
  TEST_ASSERT_EQUAL_STRING("12 min", state.windowRemaining);
}

void test_missing_fields_get_defaults_not_old_values() {
  State state;
  resetState(state);
  protocol::parseLine(kExample, state);
  protocol::parseLine("{\"cmd\":\"state\",\"view\":\"critical\",\"dock\":\"window\"}", state);
  TEST_ASSERT_EQUAL(static_cast<int>(View::Critical), static_cast<int>(state.view));
  TEST_ASSERT_EQUAL_STRING("", state.title);
  TEST_ASSERT_EQUAL(0, state.lineCount);
  TEST_ASSERT_FALSE(state.hasWindow);
  TEST_ASSERT_FALSE(state.fkeys);
  TEST_ASSERT_EQUAL(static_cast<int>(Dock::Window), static_cast<int>(state.dock));
}

void test_other_commands_leave_state_untouched() {
  State state;
  resetState(state);
  protocol::parseLine(kExample, state);
  protocol::parseLine("{\"cmd\":\"beep\",\"pattern\":\"click\"}", state);
  TEST_ASSERT_EQUAL_STRING("Kliqtape", state.title);
}

void test_texts_are_converted_and_cut() {
  State state;
  resetState(state);
  protocol::parseLine(
      "{\"cmd\":\"state\",\"header\":{\"title\":\"Modell w\xC3\xA4hlen\",\"time\":42},"
      "\"lines\":[{\"text\":\"0123456789012345678901234567890123456789ABCDEF\",\"bar\":150,\"color\":\"nope\"},"
      "{},{},{},{\"text\":\"fifth\"}],\"view\":\"warp\",\"dock\":\"rocket\"}",
      state);
  TEST_ASSERT_EQUAL_STRING("Modell waehlen", state.title);
  TEST_ASSERT_EQUAL_STRING("", state.time);  // number instead of text
  TEST_ASSERT_EQUAL_STRING("0123456789012345678901234567890123456789", state.lines[0].text);
  TEST_ASSERT_EQUAL(100, state.lines[0].bar);
  TEST_ASSERT_FALSE(state.lines[0].hasColor);
  TEST_ASSERT_EQUAL(4, state.lineCount);
  TEST_ASSERT_EQUAL(static_cast<int>(View::Main), static_cast<int>(state.view));
  TEST_ASSERT_EQUAL(static_cast<int>(Dock::Empty), static_cast<int>(state.dock));
}

void test_beep_brightness_sound() {
  State state;
  resetState(state);
  protocol::Command c = protocol::parseLine("{\"cmd\":\"beep\",\"pattern\":\"double\"}", state);
  TEST_ASSERT_EQUAL(static_cast<int>(CommandType::Beep), static_cast<int>(c.type));
  TEST_ASSERT_EQUAL(static_cast<int>(beeper::Pattern::Double), static_cast<int>(c.pattern));
  c = protocol::parseLine("{\"cmd\":\"beep\",\"pattern\":\"siren\"}", state);
  TEST_ASSERT_EQUAL(static_cast<int>(CommandType::Unknown), static_cast<int>(c.type));

  c = protocol::parseLine("{\"cmd\":\"brightness\",\"display\":160,\"leds\":-3}", state);
  TEST_ASSERT_EQUAL(static_cast<int>(CommandType::Brightness), static_cast<int>(c.type));
  TEST_ASSERT_TRUE(c.hasDisplay);
  TEST_ASSERT_EQUAL(100, c.displayPercent);
  TEST_ASSERT_TRUE(c.hasLeds);
  TEST_ASSERT_EQUAL(0, c.ledsPercent);

  c = protocol::parseLine("{\"cmd\":\"sound\",\"on\":false}", state);
  TEST_ASSERT_EQUAL(static_cast<int>(CommandType::Sound), static_cast<int>(c.type));
  TEST_ASSERT_FALSE(c.soundOn);
}

void test_critical_only_lets_reject_through() {
  for (uint8_t id = 1; id <= 10; ++id) {
    TEST_ASSERT_TRUE(protocol::eventAllowed(View::Main, Input::Key, id));
    TEST_ASSERT_EQUAL(id == 8, protocol::eventAllowed(View::Critical, Input::Key, id));
  }
  TEST_ASSERT_FALSE(protocol::eventAllowed(View::Critical, Input::Knob, 0));
  TEST_ASSERT_FALSE(protocol::eventAllowed(View::Critical, Input::KnobPress, 0));
  TEST_ASSERT_FALSE(protocol::eventAllowed(View::Critical, Input::Knob, 8));  // id only counts for keys
  TEST_ASSERT_TRUE(protocol::eventAllowed(View::Preview, Input::Knob, 0));
  TEST_ASSERT_TRUE(protocol::eventAllowed(View::Offline, Input::KnobPress, 0));
}

void test_event_lines() {
  char line[96];
  protocol::formatHello(line, sizeof(line), "0.2.0", 1);
  TEST_ASSERT_EQUAL_STRING("{\"evt\":\"hello\",\"fw\":\"0.2.0\",\"proto\":1,\"display\":\"dwin480x272\"}\n", line);
  protocol::formatKey(line, sizeof(line), 3, false);
  TEST_ASSERT_EQUAL_STRING("{\"evt\":\"key\",\"id\":3,\"press\":\"short\"}\n", line);
  protocol::formatKnobTurn(line, sizeof(line), -1);
  TEST_ASSERT_EQUAL_STRING("{\"evt\":\"knob\",\"delta\":-1}\n", line);
  protocol::formatKnobPress(line, sizeof(line), true);
  TEST_ASSERT_EQUAL_STRING("{\"evt\":\"knob\",\"press\":\"long\"}\n", line);
  char tiny[8];
  TEST_ASSERT_EQUAL_size_t(0, protocol::formatKey(tiny, sizeof(tiny), 3, false));
}

int main() {
  UNITY_BEGIN();
  RUN_TEST(test_invalid_lines_are_dropped);
  RUN_TEST(test_unknown_command_and_fields_are_ignored);
  RUN_TEST(test_full_state_example);
  RUN_TEST(test_missing_fields_get_defaults_not_old_values);
  RUN_TEST(test_other_commands_leave_state_untouched);
  RUN_TEST(test_texts_are_converted_and_cut);
  RUN_TEST(test_beep_brightness_sound);
  RUN_TEST(test_critical_only_lets_reject_through);
  RUN_TEST(test_event_lines);
  return UNITY_END();
}
