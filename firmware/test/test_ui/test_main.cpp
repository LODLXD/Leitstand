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

const char* kMain =
    "{\"cmd\":\"state\",\"view\":\"main\",\"header\":{\"title\":\"Kliqtape\",\"color\":\"#22c55e\",\"time\":\"1:42h\"},"
    "\"lines\":[{\"text\":\"Wochenbericht\",\"right\":\"0:55h\",\"style\":\"alert\",\"note\":\"Agent 1 wartet\"},"
    "{\"text\":\"Gartenplaner\",\"right\":\"0:20h\",\"style\":\"normal\"}],\"footer\":\"Agent 1 wartet auf dich\"}";

ui::Screen screenFor(const State& state) {
  static ui::Screen screen;
  ui::layoutState(state, screen);
  return screen;
}

}  // namespace

void test_main_view_positions_follow_the_spec() {
  RecordingCanvas canvas;
  ui::Renderer renderer;
  renderer.render(screenFor(stateFrom(kMain)), canvas);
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
  const ui::Screen screen = screenFor(stateFrom(kMain));
  renderer.render(screen, canvas);
  canvas.reset();
  TEST_ASSERT_FALSE(renderer.render(screen, canvas));
  TEST_ASSERT_EQUAL_size_t(0, canvas.ops.size());
}

void test_timer_update_is_one_text_command() {
  RecordingCanvas canvas;
  ui::Renderer renderer;
  State state = stateFrom(kMain);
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
  State state = stateFrom(kMain);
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
  State state = stateFrom(kMain);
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
      "{\"cmd\":\"state\",\"footer\":\"Bereit\",\"window\":{\"label\":\"SSH Pi\",\"remaining\":\"12 min\"}}");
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
      "{\"cmd\":\"state\",\"footer\":\"Bereit\",\"window\":{\"label\":\"SSH Pi\",\"remaining\":\"12 min\"}}");
  renderer.render(screenFor(state), canvas);
  canvas.reset();
  strcpy(state.windowRemaining, "11 min");
  renderer.render(screenFor(state), canvas);
  TEST_ASSERT_EQUAL_STRING("text 356,248 f1 15D4/0882 [SSH Pi 11 min]", canvas.ops[0].c_str());
  TEST_ASSERT_EQUAL_size_t(2, canvas.ops.size());
}

void test_preview_highlights_the_active_line() {
  RecordingCanvas canvas;
  ui::Renderer renderer;
  renderer.render(screenFor(stateFrom("{\"cmd\":\"state\",\"view\":\"preview\",\"header\":{\"color\":\"#3b82f6\"},"
                                      "\"lines\":[{\"text\":\"A\"},{\"text\":\"B\",\"style\":\"active\"}]}")),
                  canvas);
  const uint16_t highlight = color::rgb565(0x1B2229u);
  char expected[64];
  snprintf(expected, sizeof(expected), "text 20,124 f2 FFFF/%04X [B]", highlight);
  TEST_ASSERT_TRUE(canvas.contains(expected));
  snprintf(expected, sizeof(expected), "rect 0,117-479,239 %04X", highlight);
  TEST_ASSERT_TRUE(canvas.contains(expected));
  TEST_ASSERT_TRUE(canvas.contains("rect 0,117-7,239 3C1E"));  // accent bar in project colour
  TEST_ASSERT_TRUE(canvas.contains("text 20,70 f2 C639/0882 [A]"));
}

void test_four_lines_fit_above_the_footer() {
  ui::Screen screen = screenFor(stateFrom(
      "{\"cmd\":\"state\",\"lines\":[{\"text\":\"1\",\"note\":\"n\"},{\"text\":\"2\",\"note\":\"n\"},"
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
  State state = stateFrom(kMain);
  renderer.render(screenFor(state), canvas);
  canvas.reset();
  state.lineCount = 1;
  renderer.render(screenFor(state), canvas);
  TEST_ASSERT_EQUAL_STRING("clear 0882", canvas.ops.front().c_str());
  TEST_ASSERT_FALSE(canvas.contains("Gartenplaner"));
}

void test_long_title_never_runs_into_the_time() {
  ui::Screen screen = screenFor(stateFrom(
      "{\"cmd\":\"state\",\"header\":{\"title\":\"Ein sehr langer Projektname\",\"time\":\"12:34h\"}}"));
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
  const ui::Screen screen = screenFor(stateFrom(kMain));
  renderer.render(screen, canvas);
  renderer.invalidate();
  canvas.reset();
  TEST_ASSERT_TRUE(renderer.render(screen, canvas));
  TEST_ASSERT_EQUAL_STRING("clear 0882", canvas.ops.front().c_str());
}

int main() {
  UNITY_BEGIN();
  RUN_TEST(test_main_view_positions_follow_the_spec);
  RUN_TEST(test_unchanged_screen_draws_nothing);
  RUN_TEST(test_timer_update_is_one_text_command);
  RUN_TEST(test_two_changes_in_one_line_redraw_the_line);
  RUN_TEST(test_shorter_right_text_is_padded_on_the_left);
  RUN_TEST(test_window_in_footer_and_cleared_when_missing);
  RUN_TEST(test_window_countdown_only_redraws_the_footer);
  RUN_TEST(test_preview_highlights_the_active_line);
  RUN_TEST(test_four_lines_fit_above_the_footer);
  RUN_TEST(test_changing_line_count_redraws_everything);
  RUN_TEST(test_long_title_never_runs_into_the_time);
  RUN_TEST(test_overview_bar_is_proportional);
  RUN_TEST(test_critical_view);
  RUN_TEST(test_boot_and_offline);
  RUN_TEST(test_invalidate_forces_full_redraw);
  return UNITY_END();
}
