#include <string.h>
#include <unity.h>

#include "../support/recording_canvas.h"
#include "color_util.h"
#include "protocol.h"
#include "ui.h"

void setUp() {}
void tearDown() {}

namespace {

State stateFrom(const char* json) {
  State state;
  resetState(state);
  protocol::parseLine(json, state);
  return state;
}

const char* kList =
    "{\"cmd\":\"state\",\"view\":\"insights\",\"header\":{\"title\":\"Kliqtape\",\"color\":\"#22c55e\",\"time\":\"1:42h\"},"
    "\"lines\":[{\"text\":\"Wochenbericht\",\"right\":\"0:55h\",\"style\":\"alert\",\"note\":\"Agent 1 wartet\"},"
    "{\"text\":\"Gartenplaner\",\"right\":\"0:20h\",\"style\":\"normal\"}],\"footer\":\"Agent 1 wartet auf dich\"}";

ui::Screen screenFor(const State& state) {
  static ui::Screen screen;
  ui::layoutState(state, screen);
  return screen;
}

}  // namespace

void test_list_view_positions_follow_the_spec() {
  RecordingCanvas canvas;
  ui::Renderer renderer;
  renderer.render(screenFor(stateFrom(kList)), canvas);
  TEST_ASSERT_EQUAL_STRING("clear 0882", canvas.ops.front().c_str());
  TEST_ASSERT_EQUAL_STRING("update", canvas.ops.back().c_str());
  TEST_ASSERT_EQUAL_size_t(1, canvas.count("update"));
  // Header: accent bar 8 px in the project colour, title 16x32 at (20, 14),
  // time right-aligned: x = 480 - 20 - 5 * 16 = 380
  TEST_ASSERT_TRUE(canvas.contains("rect 0,0-7,59 262B"));
  TEST_ASSERT_TRUE(canvas.contains("text 20,14 f5 FFFF/0882 [Kliqtape]"));
  TEST_ASSERT_TRUE(canvas.contains("text 380,14 f5 FFFF/0882 [1:42h]"));
  // Line 1 at y=70 in orange (alert), note 8x16 at y=94, line 2 at y=124
  TEST_ASSERT_TRUE(canvas.contains("text 20,70 f2 F4E1/0882 [Wochenbericht]"));
  TEST_ASSERT_TRUE(canvas.contains("text 410,70 f2 F4E1/0882 [0:55h]"));
  TEST_ASSERT_TRUE(canvas.contains("text 20,94 f1 6B8F/0882 [Agent 1 wartet]"));
  TEST_ASSERT_TRUE(canvas.contains("text 20,124 f2 C639/0882 [Gartenplaner]"));
  // Footer 8x16 at y=248
  TEST_ASSERT_TRUE(canvas.contains("text 20,248 f1 C639/0882 [Agent 1 wartet auf dich]"));
}

void test_unchanged_screen_draws_nothing() {
  RecordingCanvas canvas;
  ui::Renderer renderer;
  const ui::Screen screen = screenFor(stateFrom(kList));
  renderer.render(screen, canvas);
  canvas.reset();
  TEST_ASSERT_FALSE(renderer.render(screen, canvas));
  TEST_ASSERT_EQUAL_size_t(0, canvas.ops.size());
}

void test_timer_update_is_one_text_command() {
  RecordingCanvas canvas;
  ui::Renderer renderer;
  State state = stateFrom(kList);
  renderer.render(screenFor(state), canvas);
  canvas.reset();
  strcpy(state.time, "1:43h");
  TEST_ASSERT_TRUE(renderer.render(screenFor(state), canvas));
  TEST_ASSERT_EQUAL_size_t(2, canvas.ops.size());
  TEST_ASSERT_EQUAL_STRING("text 380,14 f5 FFFF/0882 [1:43h]", canvas.ops[0].c_str());
  TEST_ASSERT_EQUAL_STRING("update", canvas.ops[1].c_str());
}

void test_two_changes_in_one_line_redraw_the_line() {
  RecordingCanvas canvas;
  ui::Renderer renderer;
  State state = stateFrom(kList);
  renderer.render(screenFor(state), canvas);
  canvas.reset();
  strcpy(state.lines[0].text, "Ein viel laengerer Projektname");
  strcpy(state.lines[0].right, "5m");
  renderer.render(screenFor(state), canvas);
  TEST_ASSERT_TRUE(canvas.contains("rect 0,61-479,116 0882"));
  TEST_ASSERT_TRUE(canvas.contains("[Ein viel laengerer Projektname]"));
  TEST_ASSERT_TRUE(canvas.contains("text 440,70 f2 F4E1/0882 [5m]"));
}

void test_shorter_right_text_is_padded_on_the_left() {
  RecordingCanvas canvas;
  ui::Renderer renderer;
  State state = stateFrom(kList);
  renderer.render(screenFor(state), canvas);
  canvas.reset();
  strcpy(state.lines[0].right, "5m");
  renderer.render(screenFor(state), canvas);
  // Same five cells as "0:55h", so nothing of the old value remains
  TEST_ASSERT_TRUE(canvas.contains("text 410,70 f2 F4E1/0882 [   5m]"));
  TEST_ASSERT_EQUAL_size_t(0, canvas.count("rect"));
  TEST_ASSERT_EQUAL_size_t(0, canvas.count("clear"));
}

void test_window_in_footer_and_cleared_when_missing() {
  RecordingCanvas canvas;
  ui::Renderer renderer;
  State state = stateFrom(
      "{\"cmd\":\"state\",\"view\":\"insights\",\"footer\":\"Bereit\",\"window\":{\"label\":\"SSH Pi\",\"remaining\":\"12 min\"}}");
  renderer.render(screenFor(state), canvas);
  // Teal, right-aligned: x = 460 - 13 * 8 = 356
  TEST_ASSERT_TRUE(canvas.contains("text 356,248 f1 15D4/0882 [SSH Pi 12 min]"));

  canvas.reset();
  state.hasWindow = false;
  renderer.render(screenFor(state), canvas);
  // Only the window text changed: painted over with spaces in place
  TEST_ASSERT_EQUAL_STRING("text 356,248 f1 15D4/0882 [             ]", canvas.ops[0].c_str());
  TEST_ASSERT_EQUAL_size_t(2, canvas.ops.size());
}

void test_window_countdown_only_redraws_the_footer() {
  RecordingCanvas canvas;
  ui::Renderer renderer;
  State state = stateFrom(
      "{\"cmd\":\"state\",\"view\":\"insights\",\"footer\":\"Bereit\",\"window\":{\"label\":\"SSH Pi\",\"remaining\":\"12 min\"}}");
  renderer.render(screenFor(state), canvas);
  canvas.reset();
  strcpy(state.windowRemaining, "11 min");
  renderer.render(screenFor(state), canvas);
  TEST_ASSERT_EQUAL_STRING("text 356,248 f1 15D4/0882 [SSH Pi 11 min]", canvas.ops[0].c_str());
  TEST_ASSERT_EQUAL_size_t(2, canvas.ops.size());
}

const char* kSplit =
    "{\"cmd\":\"state\",\"view\":\"main\",\"header\":{\"title\":\"Kliqtape\",\"color\":\"#22c55e\",\"time\":\"1:42:07\"},"
    "\"side\":[{\"text\":\"heute\",\"right\":\"4:15h\"},{\"text\":\"Woche\",\"right\":\"18:40h\"},"
    "{\"text\":\"Modell\",\"right\":\"Opus 5.5\"}],"
    "\"lines\":[{\"text\":\"Tests schreiben\",\"right\":\"1\",\"note\":\"arbeitet\",\"color\":\"#3b82f6\"},"
    "{\"text\":\"Frage zur API\",\"right\":\"2\",\"note\":\"braucht dich\",\"color\":\"#a855f7\",\"style\":\"alert\"}],"
    "\"notice\":{\"text\":\"Gartenplaner braucht etwas\",\"color\":\"#f97316\"},"
    "\"window\":{\"label\":\"SSH\",\"remaining\":\"12 min\"}}";

void test_split_view_positions() {
  RecordingCanvas canvas;
  ui::Renderer renderer;
  renderer.render(screenFor(stateFrom(kSplit)), canvas);
  // Left column on the lifted panel, accent bar in the project colour
  TEST_ASSERT_TRUE(canvas.contains("rect 0,0-151,91 10C4"));
  TEST_ASSERT_TRUE(canvas.contains("rect 0,0-5,91 262B"));
  TEST_ASSERT_TRUE(canvas.contains("text 18,14 f2 FFFF/10C4 [Kliqtape]"));
  TEST_ASSERT_TRUE(canvas.contains("text 18,50 f5 FFFF/10C4 [1:42:07]"));
  // Value right-aligned at x = 146: 146 - 5 * 8 = 106
  TEST_ASSERT_TRUE(canvas.contains("text 106,98 f1 C639/10C4 [4:15h]"));
  TEST_ASSERT_TRUE(canvas.contains("text 18,194 f1 C639/10C4 [Opus 5.5]"));
  // Column separator, 2 px
  TEST_ASSERT_TRUE(canvas.contains("rect 152,0-153,235 3A09"));
  // Agent 1: colour bar, note in the agent colour
  TEST_ASSERT_TRUE(canvas.contains("rect 154,0-159,56 3C1E"));
  TEST_ASSERT_TRUE(canvas.contains("text 172,9 f1 C639/0882 [Tests schreiben]"));
  TEST_ASSERT_TRUE(canvas.contains("text 172,31 f1 3C1E/0882 [arbeitet]"));
  // Agent 2 needs something: row filled with its colour, white text
  const uint16_t purple = color::rgb565(0xA855F7u);
  char expected[64];
  snprintf(expected, sizeof(expected), "rect 154,59-479,115 %04X", purple);
  TEST_ASSERT_TRUE(canvas.contains(expected));
  snprintf(expected, sizeof(expected), "text 172,90 f1 FFFF/%04X [braucht dich]", purple);
  TEST_ASSERT_TRUE(canvas.contains(expected));
  // Footer: notice with colour square, window on the right (464 - 10 * 8 = 384)
  snprintf(expected, sizeof(expected), "rect 18,250-27,259 %04X", color::rgb565(0xF97316u));
  TEST_ASSERT_TRUE(canvas.contains(expected));
  TEST_ASSERT_TRUE(canvas.contains("text 36,247 f1 C639/0882 [Gartenplaner braucht etwas]"));
  TEST_ASSERT_TRUE(canvas.contains("text 384,247 f1 15D4/0882 [SSH 12 min]"));
}

void test_split_timer_update_is_one_text_command() {
  RecordingCanvas canvas;
  ui::Renderer renderer;
  State state = stateFrom(kSplit);
  renderer.render(screenFor(state), canvas);
  canvas.reset();
  strcpy(state.time, "1:42:08");
  renderer.render(screenFor(state), canvas);
  TEST_ASSERT_EQUAL_size_t(2, canvas.ops.size());
  TEST_ASSERT_EQUAL_STRING("text 18,50 f5 FFFF/10C4 [1:42:08]", canvas.ops[0].c_str());
}

void test_split_texts_stay_in_their_column() {
  ui::Screen screen = screenFor(stateFrom(
      "{\"cmd\":\"state\",\"view\":\"main\",\"header\":{\"title\":\"Ein sehr langer Projektname\",\"time\":\"123:45:67\"},"
      "\"side\":[{\"text\":\"ein langes Etikett\",\"right\":\"123:45h\"}],"
      "\"lines\":[{\"text\":\"Eine sehr lange Aufgabe fuer den Agent\",\"right\":\"1\"}]}"));
  for (size_t r = 0; r < 3; ++r) {
    for (const ui::TextSlot& slot : screen.regions[r].texts) {
      if (!slot.used) continue;
      const int w = gfx::width(slot.font);
      const int start = slot.align == ui::Align::Left ? slot.x : slot.x - slot.maxChars * w;
      const int end = slot.align == ui::Align::Left ? slot.x + slot.maxChars * w : slot.x;
      TEST_ASSERT_GREATER_OR_EQUAL(0, start);
      TEST_ASSERT_LESS_OR_EQUAL(152, end);  // even a padded redraw stays left of the separator
    }
  }
  const ui::TextSlot& task = screen.regions[3].texts[0];
  const ui::TextSlot& number = screen.regions[3].texts[1];
  TEST_ASSERT_LESS_THAN(number.x - 8, task.x + static_cast<int>(strlen(task.text)) * 8);
}

void test_split_long_title_wraps_at_a_space() {
  ui::Screen screen = screenFor(stateFrom(
      "{\"cmd\":\"state\",\"view\":\"main\",\"header\":{\"title\":\"Kliqtape Branding\",\"time\":\"0:42:10\"}}"));
  const ui::Region& top = screen.regions[0];
  TEST_ASSERT_EQUAL_STRING("Kliqtape", top.texts[0].text);
  TEST_ASSERT_EQUAL_STRING("Branding", top.texts[2].text);
  TEST_ASSERT_EQUAL(8, top.texts[0].y);
  TEST_ASSERT_EQUAL(56, top.texts[1].y);  // time moved down
  TEST_ASSERT_LESS_OR_EQUAL(91, top.texts[1].y + 32 - 1);
  screen = screenFor(stateFrom("{\"cmd\":\"state\",\"view\":\"main\",\"header\":{\"title\":\"Libsignal\"}}"));
  TEST_ASSERT_EQUAL_STRING("Libsignal", screen.regions[0].texts[0].text);
  TEST_ASSERT_EQUAL_STRING("", screen.regions[0].texts[2].text);
  TEST_ASSERT_EQUAL(14, screen.regions[0].texts[0].y);
}

void test_split_preview_selection_has_a_frame() {
  ui::Screen screen = screenFor(stateFrom(
      "{\"cmd\":\"state\",\"view\":\"preview\",\"lines\":[{\"text\":\"A\",\"color\":\"#22c55e\"},"
      "{\"text\":\"B\",\"color\":\"#f97316\",\"style\":\"active\"}]}"));
  const ui::Region& selected = screen.regions[4];
  TEST_ASSERT_EQUAL_HEX16(color::rgb565(0x1B2229u), selected.area.color);
  TEST_ASSERT_EQUAL(3, selected.rectCount);  // colour bar and two white lines
  TEST_ASSERT_EQUAL_HEX16(0xFFFF, selected.rects[1].color);
  TEST_ASSERT_FALSE(screen.regions[5].texts[0].used);  // missing rows stay empty
}

void test_four_lines_fit_above_the_footer() {
  ui::Screen screen = screenFor(stateFrom(
      "{\"cmd\":\"state\",\"view\":\"insights\",\"lines\":[{\"text\":\"1\",\"note\":\"n\"},{\"text\":\"2\",\"note\":\"n\"},"
      "{\"text\":\"3\",\"note\":\"n\"},{\"text\":\"4\",\"note\":\"n\"}]}"));
  for (size_t i = 1; i <= 4; ++i) {
    const ui::Region& region = screen.regions[i];
    TEST_ASSERT_TRUE(region.used);
    const ui::TextSlot& note = region.texts[2];
    TEST_ASSERT_LESS_OR_EQUAL(239, note.y + 16 - 1);  // note ends above the separator
    TEST_ASSERT_GREATER_OR_EQUAL(region.area.y0, region.texts[0].y);
    TEST_ASSERT_LESS_OR_EQUAL(region.area.y1, note.y + 16 - 1);
  }
}

void test_changing_line_count_redraws_everything() {
  RecordingCanvas canvas;
  ui::Renderer renderer;
  State state = stateFrom(kList);
  renderer.render(screenFor(state), canvas);
  canvas.reset();
  state.lineCount = 1;
  renderer.render(screenFor(state), canvas);
  TEST_ASSERT_EQUAL_STRING("clear 0882", canvas.ops.front().c_str());
  TEST_ASSERT_FALSE(canvas.contains("Gartenplaner"));
}

void test_long_title_never_runs_into_the_time() {
  ui::Screen screen = screenFor(stateFrom(
      "{\"cmd\":\"state\",\"view\":\"insights\",\"header\":{\"title\":\"Ein sehr langer Projektname\",\"time\":\"12:34h\"}}"));
  const ui::TextSlot& title = screen.regions[0].texts[0];
  const ui::TextSlot& time = screen.regions[0].texts[1];
  const int titleEnd = title.x + static_cast<int>(strlen(title.text)) * 16;
  const int timeStart = time.x - static_cast<int>(strlen(time.text)) * 16;
  TEST_ASSERT_LESS_THAN(timeStart, titleEnd);
}

void test_overview_bar_is_proportional() {
  ui::Screen screen = screenFor(stateFrom(
      "{\"cmd\":\"state\",\"view\":\"overview\",\"header\":{\"title\":\"Woche\"},"
      "\"lines\":[{\"text\":\"Kliqtape\",\"right\":\"4:10h\",\"bar\":80,\"color\":\"#22c55e\"}]}"));
  const ui::Region& line = screen.regions[1];
  TEST_ASSERT_EQUAL(2, line.rectCount);
  TEST_ASSERT_EQUAL(20, line.rects[0].x0);
  TEST_ASSERT_EQUAL(20 + 352 - 1, line.rects[0].x1);  // 80 % of 440 px
  TEST_ASSERT_EQUAL_HEX16(color::rgb565(0x22C55Eu), line.rects[0].color);
  TEST_ASSERT_FALSE(line.texts[2].used);  // no note when there is a bar
}

void test_critical_view() {
  RecordingCanvas canvas;
  ui::Renderer renderer;
  renderer.render(screenFor(stateFrom("{\"cmd\":\"state\",\"view\":\"critical\","
                                      "\"lines\":[{\"text\":\"Kliqtape - Agent 2\"},{\"text\":\"git push\"},"
                                      "{\"text\":\"origin main\"}],\"footer\":\"Stick beruehren - Ablehnen mit X\"}")),
                  canvas);
  const uint16_t purple = color::rgb565(0x7F77DDu);
  char expected[80];
  snprintf(expected, sizeof(expected), "rect 0,0-479,5 %04X", purple);
  TEST_ASSERT_TRUE(canvas.contains(expected));
  snprintf(expected, sizeof(expected), "text 20,14 f5 %04X/0882 [Kritische Freigabe]", purple);
  TEST_ASSERT_TRUE(canvas.contains(expected));
  TEST_ASSERT_TRUE(canvas.contains("text 20,72 f2 C639/0882 [Kliqtape - Agent 2]"));
  TEST_ASSERT_TRUE(canvas.contains("text 20,108 f5 FFFF/0882 [git push]"));
  TEST_ASSERT_TRUE(canvas.contains("text 20,156 f5 FFFF/0882 [origin main]"));
  // Nothing may paint over the frame
  const ui::Screen screen = screenFor(stateFrom("{\"cmd\":\"state\",\"view\":\"critical\"}"));
  for (const ui::Region& region : screen.regions) {
    if (!region.used) continue;
    TEST_ASSERT_GREATER_OR_EQUAL(6, region.area.x0);
    TEST_ASSERT_LESS_OR_EQUAL(473, region.area.x1);
    TEST_ASSERT_GREATER_OR_EQUAL(6, region.area.y0);
    TEST_ASSERT_LESS_OR_EQUAL(265, region.area.y1);
  }
}

void test_boot_and_offline() {
  RecordingCanvas canvas;
  ui::Renderer renderer;
  ui::Screen screen;
  ui::layoutBoot("0.2.0", screen);
  renderer.render(screen, canvas);
  TEST_ASSERT_TRUE(canvas.contains("text 96,80 f9 FFFF/0882 [LEITSTAND]"));
  TEST_ASSERT_TRUE(canvas.contains("[v0.2.0]"));
  canvas.reset();
  ui::layoutOffline(screen);
  renderer.render(screen, canvas);
  TEST_ASSERT_EQUAL_STRING("clear 0882", canvas.ops.front().c_str());
  TEST_ASSERT_TRUE(canvas.contains("text 120,120 f5 FFFF/0882 [Nicht verbunden]"));
}

void test_invalidate_forces_full_redraw() {
  RecordingCanvas canvas;
  ui::Renderer renderer;
  const ui::Screen screen = screenFor(stateFrom(kList));
  renderer.render(screen, canvas);
  renderer.invalidate();
  canvas.reset();
  TEST_ASSERT_TRUE(renderer.render(screen, canvas));
  TEST_ASSERT_EQUAL_STRING("clear 0882", canvas.ops.front().c_str());
}

int main() {
  UNITY_BEGIN();
  RUN_TEST(test_list_view_positions_follow_the_spec);
  RUN_TEST(test_unchanged_screen_draws_nothing);
  RUN_TEST(test_timer_update_is_one_text_command);
  RUN_TEST(test_two_changes_in_one_line_redraw_the_line);
  RUN_TEST(test_shorter_right_text_is_padded_on_the_left);
  RUN_TEST(test_window_in_footer_and_cleared_when_missing);
  RUN_TEST(test_window_countdown_only_redraws_the_footer);
  RUN_TEST(test_split_view_positions);
  RUN_TEST(test_split_timer_update_is_one_text_command);
  RUN_TEST(test_split_texts_stay_in_their_column);
  RUN_TEST(test_split_long_title_wraps_at_a_space);
  RUN_TEST(test_split_preview_selection_has_a_frame);
  RUN_TEST(test_four_lines_fit_above_the_footer);
  RUN_TEST(test_changing_line_count_redraws_everything);
  RUN_TEST(test_long_title_never_runs_into_the_time);
  RUN_TEST(test_overview_bar_is_proportional);
  RUN_TEST(test_critical_view);
  RUN_TEST(test_boot_and_offline);
  RUN_TEST(test_invalidate_forces_full_redraw);
  return UNITY_END();
}
