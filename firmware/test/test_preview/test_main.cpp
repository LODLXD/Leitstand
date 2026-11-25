// Renders every view with example states (all invented) into SVG files.
// Runs as a normal test; files are only written when PREVIEW_DIR is set:
//   PREVIEW_DIR=../docs/screenshots pio test -e native -f test_preview
// tools/preview.sh does that and converts the SVGs to PNG.

#include <stdio.h>
#include <stdlib.h>
#include <unity.h>

#include "../support/svg_canvas.h"
#include "device.h"
#include "version.h"

void setUp() {}
void tearDown() {}

namespace {

struct Example {
  const char* file;
  const char* json;  // nullptr: local view (boot or offline)
};

const Example kExamples[] = {
    {"ansicht-main",
     "{\"cmd\":\"state\",\"view\":\"main\",\"header\":{\"title\":\"Kliqtape\",\"color\":\"#22c55e\",\"time\":\"1:42h\"},"
     "\"lines\":[{\"text\":\"Wochenbericht\",\"right\":\"0:55h\",\"style\":\"alert\",\"note\":\"Agent 1 wartet\"},"
     "{\"text\":\"Gartenplaner\",\"right\":\"0:20h\",\"style\":\"normal\",\"note\":\"Agent 2 arbeitet\"},"
     "{\"text\":\"Reiseblog\",\"right\":\"0:05h\",\"style\":\"muted\",\"note\":\"\"}],"
     "\"footer\":\"Agent 1 wartet auf dich\",\"window\":{\"label\":\"SSH Pi\",\"remaining\":\"12 min\"}}"},
    {"ansicht-preview",
     "{\"cmd\":\"state\",\"view\":\"preview\",\"header\":{\"title\":\"Gartenplaner\",\"color\":\"#3b82f6\","
     "\"time\":\"0:20h\"},"
     "\"lines\":[{\"text\":\"Kliqtape\",\"right\":\"1:42h\",\"style\":\"normal\"},"
     "{\"text\":\"Gartenplaner\",\"right\":\"0:20h\",\"style\":\"active\",\"note\":\"Druecken: aktivieren\"},"
     "{\"text\":\"Wochenbericht\",\"right\":\"0:55h\",\"style\":\"normal\"},"
     "{\"text\":\"Reiseblog\",\"right\":\"0:05h\",\"style\":\"muted\"}],"
     "\"footer\":\"Rad: blaettern \xC2\xB7 Druecken: aktivieren\"}"},
    {"ansicht-overview",
     "{\"cmd\":\"state\",\"view\":\"overview\",\"header\":{\"title\":\"Woche\",\"color\":\"#22c55e\",\"time\":\"18:30h\"},"
     "\"lines\":[{\"text\":\"Kliqtape\",\"right\":\"8:10h\",\"bar\":100,\"color\":\"#22c55e\"},"
     "{\"text\":\"Wochenbericht\",\"right\":\"5:40h\",\"bar\":69,\"color\":\"#f59e0b\"},"
     "{\"text\":\"Gartenplaner\",\"right\":\"3:15h\",\"bar\":40,\"color\":\"#3b82f6\"},"
     "{\"text\":\"Reiseblog\",\"right\":\"1:25h\",\"bar\":17,\"color\":\"#a855f7\"}],"
     "\"footer\":\"Rad: Heute \xC2\xB7 Woche \xC2\xB7 Monat\"}"},
    {"ansicht-insights",
     "{\"cmd\":\"state\",\"view\":\"insights\",\"header\":{\"title\":\"Agent 1\",\"color\":\"#f59e0b\"},"
     "\"lines\":[{\"text\":\"Tests ausgefuehrt\",\"right\":\"14:02\"},"
     "{\"text\":\"README angepasst\",\"right\":\"13:58\"},"
     "{\"text\":\"Wartet auf Freigabe\",\"right\":\"14:05\",\"style\":\"alert\"}],"
     "\"footer\":\"Laufzeit 0:42h\"}"},
    {"ansicht-mode",
     "{\"cmd\":\"state\",\"view\":\"mode\",\"header\":{\"title\":\"Modell w\xC3\xA4hlen\",\"color\":\"#3b82f6\"},"
     "\"lines\":[{\"text\":\"Schnell\",\"style\":\"normal\"},{\"text\":\"Ausgewogen\",\"style\":\"active\"},"
     "{\"text\":\"Gruendlich\",\"style\":\"normal\"}],"
     "\"footer\":\"Rad: w\xC3\xA4hlen \xC2\xB7 Dr\xC3\xBC" "cken: \xC3\xBC" "bernehmen \xC2\xB7 Modell: abbrechen\"}"},
    {"ansicht-critical",
     "{\"cmd\":\"state\",\"view\":\"critical\",\"header\":{\"title\":\"Kritische Freigabe\"},"
     "\"lines\":[{\"text\":\"Kliqtape \xC2\xB7 Agent 2\"},{\"text\":\"git push\"},{\"text\":\"origin main\"}],"
     "\"footer\":\"Stick beruehren \xC2\xB7 Abbrechen zum Ablehnen\",\"dock\":\"touch\"}"},
    {"ansicht-boot", nullptr},
    {"ansicht-offline", nullptr},
};

}  // namespace

void test_render_all_views() {
  const char* dir = getenv("PREVIEW_DIR");
  for (const Example& example : kExamples) {
    Device device;
    device.begin(0);
    if (example.json != nullptr) {
      device.handleLine(example.json, 0);
    } else if (example.file[8] == 'o') {
      device.tick(10000);  // "ansicht-offline"
    }
    ui::Screen screen;
    device.takeScreen(screen, FW_VERSION);
    SvgCanvas canvas;
    ui::Renderer renderer;
    TEST_ASSERT_TRUE(renderer.render(screen, canvas));
    if (dir != nullptr) {
      char path[512];
      snprintf(path, sizeof(path), "%s/%s.svg", dir, example.file);
      TEST_ASSERT_TRUE_MESSAGE(canvas.save(path), path);
    }
  }
}

int main() {
  UNITY_BEGIN();
  RUN_TEST(test_render_all_views);
  return UNITY_END();
}
