#include <string.h>
#include <unity.h>

#include "protocol.h"

void setUp() {}
void tearDown() {}

using protocol::CommandType;
using config::KeyGroup;
using protocol::Input;

namespace {

const char* kExample =
    "{\"cmd\":\"state\",\"view\":\"main\","
    "\"header\":{\"title\":\"Kliqtape\",\"color\":\"#22c55e\",\"time\":\"1:42h\"},"
    "\"lines\":[{\"text\":\"Wochenbericht\",\"right\":\"0:55h\",\"style\":\"alert\",\"note\":\"Agent 1 wartet\"},"
    "{\"text\":\"Gartenplaner\",\"right\":\"0:20h\",\"style\":\"normal\",\"note\":\"\"}],"
    "\"footer\":\"Agent 1 wartet auf dich\",\"ring\":{\"color\":\"#22c55e\",\"mode\":\"solid\"},"
    "\"slots\":[{\"color\":\"#22c55e\",\"mode\":\"on\"},{\"color\":\"#22c55e\",\"mode\":\"dim\"}],"
    "\"agents\":[{\"color\":\"#3b82f6\",\"mode\":\"pulse\"},{\"color\":\"#a855f7\",\"mode\":\"on\"}],"
    "\"fkeys\":\"on\","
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
  TEST_ASSERT_EQUAL_HEX32(0x22C55E, state.slots[0].color);
  TEST_ASSERT_EQUAL(static_cast<int>(LightMode::On), static_cast<int>(state.slots[0].mode));
  TEST_ASSERT_EQUAL(static_cast<int>(LightMode::Dim), static_cast<int>(state.slots[1].mode));
  TEST_ASSERT_EQUAL(static_cast<int>(LightMode::Off), static_cast<int>(state.slots[5].mode));
  TEST_ASSERT_EQUAL_HEX32(0x3B82F6, state.agents[0].color);
  TEST_ASSERT_EQUAL(static_cast<int>(LightMode::Pulse), static_cast<int>(state.agents[0].mode));
  TEST_ASSERT_EQUAL(static_cast<int>(LightMode::On), static_cast<int>(state.agents[1].mode));
  TEST_ASSERT_EQUAL(static_cast<int>(LightMode::Off), static_cast<int>(state.agents[3].mode));
  TEST_ASSERT_TRUE(state.fkeys);
  TEST_ASSERT_TRUE(state.hasWindow);
  TEST_ASSERT_EQUAL_STRING("SSH Pi", state.windowLabel);
  TEST_ASSERT_EQUAL_STRING("12 min", state.windowRemaining);
}

void test_missing_fields_get_defaults_not_old_values() {
  State state;
  resetState(state);
  protocol::parseLine(kExample, state);
  protocol::parseLine("{\"cmd\":\"state\",\"view\":\"critical\"}", state);
  TEST_ASSERT_EQUAL(static_cast<int>(View::Critical), static_cast<int>(state.view));
  TEST_ASSERT_EQUAL_STRING("", state.title);
  TEST_ASSERT_EQUAL(0, state.lineCount);
  TEST_ASSERT_FALSE(state.hasWindow);
  TEST_ASSERT_FALSE(state.fkeys);
  TEST_ASSERT_EQUAL(static_cast<int>(LightMode::Off), static_cast<int>(state.slots[0].mode));
  TEST_ASSERT_EQUAL(static_cast<int>(LightMode::Off), static_cast<int>(state.agents[0].mode));
}

void test_fkeys_take_colours_or_on() {
  State state;
  resetState(state);
  protocol::parseLine("{\"cmd\":\"state\",\"fkeys\":{\"pause\":\"#123456\",\"cancel\":\"nope\"}}", state);
  TEST_ASSERT_TRUE(state.fkeys);
  TEST_ASSERT_EQUAL_HEX32(0x123456, state.fkeyColors[2]);
  TEST_ASSERT_EQUAL_HEX32(kFkeyDefaultColors[1], state.fkeyColors[1]);  // broken colour keeps the default
  protocol::parseLine("{\"cmd\":\"state\",\"fkeys\":\"on\"}", state);
  TEST_ASSERT_TRUE(state.fkeys);
  TEST_ASSERT_EQUAL_HEX32(kFkeyDefaultColors[2], state.fkeyColors[2]);  // a new state resets the colours
}

void test_invalid_lights_stay_off() {
  State state;
  resetState(state);
  protocol::parseLine(
      "{\"cmd\":\"state\",\"agents\":[\"working\",{\"mode\":\"on\"},{\"color\":\"blue\",\"mode\":\"on\"},"
      "{\"color\":\"#ffffff\",\"mode\":\"disco\"},{\"color\":\"#ffffff\",\"mode\":\"on\"}],"
      "\"slots\":[{\"color\":\"#ef4444\",\"mode\":\"blink\"}]}",
      state);
  // old string form, missing colour, broken colour, unknown mode
  for (size_t i = 0; i < kAgentCount; ++i)
    TEST_ASSERT_EQUAL(static_cast<int>(LightMode::Off), static_cast<int>(state.agents[i].mode));
  TEST_ASSERT_EQUAL(static_cast<int>(LightMode::Blink), static_cast<int>(state.slots[0].mode));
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
      "{},{},{},{\"text\":\"fifth\"}],\"view\":\"warp\",\"dock\":\"present\"}",
      state);
  TEST_ASSERT_EQUAL_STRING("Modell waehlen", state.title);
  TEST_ASSERT_EQUAL_STRING("", state.time);  // number instead of text
  TEST_ASSERT_EQUAL_STRING("0123456789012345678901234567890123456789", state.lines[0].text);
  TEST_ASSERT_EQUAL(100, state.lines[0].bar);
  TEST_ASSERT_FALSE(state.lines[0].hasColor);
  TEST_ASSERT_EQUAL(4, state.lineCount);
  TEST_ASSERT_EQUAL(static_cast<int>(View::Main), static_cast<int>(state.view));
  // "dock" was removed in 0.5.0; an older Mac app may still send it, it is ignored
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

void test_critical_only_lets_cancel_through() {
  for (const config::KeyDef& key : config::KEYS) {
    TEST_ASSERT_TRUE(protocol::eventAllowed(View::Main, Input::Key, key.group));
    TEST_ASSERT_EQUAL(key.group == KeyGroup::Cancel, protocol::eventAllowed(View::Critical, Input::Key, key.group));
  }
  TEST_ASSERT_FALSE(protocol::eventAllowed(View::Critical, Input::Knob, KeyGroup::Slot));
  TEST_ASSERT_FALSE(protocol::eventAllowed(View::Critical, Input::KnobPress, KeyGroup::Slot));
  // the key only counts for key events
  TEST_ASSERT_FALSE(protocol::eventAllowed(View::Critical, Input::Knob, KeyGroup::Cancel));
  TEST_ASSERT_TRUE(protocol::eventAllowed(View::Preview, Input::Knob, KeyGroup::Slot));
  TEST_ASSERT_TRUE(protocol::eventAllowed(View::Offline, Input::KnobPress, KeyGroup::Slot));
}

void test_key_table_matches_the_layout() {
  int counts[6] = {};
  for (const config::KeyDef& key : config::KEYS) {
    ++counts[static_cast<int>(key.group)];
    const bool grouped = key.group == KeyGroup::Slot || key.group == KeyGroup::Agent;
    TEST_ASSERT_TRUE(grouped ? key.n >= 1 : key.n == 0);
    // Pins that must never be used (config.h)
    TEST_ASSERT_FALSE(key.pin >= 26 && key.pin <= 37);
    TEST_ASSERT_FALSE(key.pin == 0 || key.pin == 3 || key.pin == 19 || key.pin == 20 || key.pin == 43 ||
                      key.pin == 44 || key.pin == 45 || key.pin == 46 || key.pin == 48);
  }
  TEST_ASSERT_EQUAL(6, counts[static_cast<int>(KeyGroup::Slot)]);
  TEST_ASSERT_EQUAL(4, counts[static_cast<int>(KeyGroup::Agent)]);
  for (int g = 2; g < 6; ++g) TEST_ASSERT_EQUAL(1, counts[g]);
  // No pin twice, and no group and number twice
  for (uint8_t i = 0; i < config::KEY_COUNT; ++i) {
    for (uint8_t j = i + 1; j < config::KEY_COUNT; ++j) {
      TEST_ASSERT_NOT_EQUAL(config::KEYS[i].pin, config::KEYS[j].pin);
      TEST_ASSERT_FALSE(config::KEYS[i].group == config::KEYS[j].group && config::KEYS[i].n == config::KEYS[j].n);
    }
  }
}

void test_pair_and_session_commands() {
  State state;
  resetState(state);
  protocol::Command c = protocol::parseLine("{\"cmd\":\"pair\",\"key\":\"abcd\"}", state);
  TEST_ASSERT_EQUAL(static_cast<int>(CommandType::Pair), static_cast<int>(c.type));
  TEST_ASSERT_EQUAL_STRING("abcd", c.hex);
  c = protocol::parseLine("{\"cmd\":\"session\",\"nonce\":\"00ff\"}", state);
  TEST_ASSERT_EQUAL(static_cast<int>(CommandType::Session), static_cast<int>(c.type));
  TEST_ASSERT_EQUAL_STRING("00ff", c.hex);
  // Missing, wrong type or too long: ignored
  TEST_ASSERT_EQUAL(static_cast<int>(CommandType::Unknown), static_cast<int>(parse("{\"cmd\":\"pair\"}")));
  TEST_ASSERT_EQUAL(static_cast<int>(CommandType::Unknown), static_cast<int>(parse("{\"cmd\":\"session\",\"nonce\":5}")));
  char longKey[120] = "{\"cmd\":\"pair\",\"key\":\"";
  for (int i = 0; i < 70; ++i) strcat(longKey, "a");
  strcat(longKey, "\"}");
  TEST_ASSERT_EQUAL(static_cast<int>(CommandType::Unknown), static_cast<int>(parse(longKey)));
}

void test_event_lines() {
  char line[96];
  protocol::formatHello(line, sizeof(line), "0.8.0", 3, true);
  TEST_ASSERT_EQUAL_STRING("{\"evt\":\"hello\",\"fw\":\"0.8.0\",\"proto\":3,\"display\":\"dwin480x272\",\"paired\":true}\n",
                           line);
  protocol::formatPaired(line, sizeof(line));
  TEST_ASSERT_EQUAL_STRING("{\"evt\":\"paired\"}\n", line);
  protocol::formatKey(line, sizeof(line), KeyGroup::Agent, 2, false);
  TEST_ASSERT_EQUAL_STRING("{\"evt\":\"key\",\"key\":\"agent\",\"n\":2,\"press\":\"short\"}\n", line);
  protocol::formatKey(line, sizeof(line), KeyGroup::Slot, 6, true);
  TEST_ASSERT_EQUAL_STRING("{\"evt\":\"key\",\"key\":\"slot\",\"n\":6,\"press\":\"long\"}\n", line);
  const char* singles[][2] = {{"confirm", "{\"evt\":\"key\",\"key\":\"confirm\",\"press\":\"short\"}\n"},
                              {"cancel", "{\"evt\":\"key\",\"key\":\"cancel\",\"press\":\"short\"}\n"},
                              {"pause", "{\"evt\":\"key\",\"key\":\"pause\",\"press\":\"short\"}\n"},
                              {"model", "{\"evt\":\"key\",\"key\":\"model\",\"press\":\"short\"}\n"}};
  const KeyGroup groups[] = {KeyGroup::Confirm, KeyGroup::Cancel, KeyGroup::Pause, KeyGroup::Model};
  for (int i = 0; i < 4; ++i) {
    TEST_ASSERT_EQUAL_STRING(singles[i][0], protocol::keyName(groups[i]));
    protocol::formatKey(line, sizeof(line), groups[i], 0, false);
    TEST_ASSERT_EQUAL_STRING(singles[i][1], line);
  }
  protocol::formatKnobTurn(line, sizeof(line), -1);
  TEST_ASSERT_EQUAL_STRING("{\"evt\":\"knob\",\"delta\":-1}\n", line);
  protocol::formatKnobPress(line, sizeof(line), true);
  TEST_ASSERT_EQUAL_STRING("{\"evt\":\"knob\",\"press\":\"long\"}\n", line);
  char tiny[8];
  TEST_ASSERT_EQUAL_size_t(0, protocol::formatKey(tiny, sizeof(tiny), KeyGroup::Slot, 3, false));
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
  RUN_TEST(test_fkeys_take_colours_or_on);
  RUN_TEST(test_invalid_lights_stay_off);
  RUN_TEST(test_critical_only_lets_cancel_through);
  RUN_TEST(test_key_table_matches_the_layout);
  RUN_TEST(test_pair_and_session_commands);
  RUN_TEST(test_event_lines);
  return UNITY_END();
}
