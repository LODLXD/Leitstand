#include "state.h"

#include <string.h>

void resetState(State& state) {
  memset(&state, 0, sizeof(state));
  state.view = View::Main;
  state.headerColor = 0xC2C6CC;
  for (Line& line : state.lines) {
    line.style = Style::Normal;
    line.bar = -1;
  }
  state.ringMode = RingMode::Off;
  for (Light& light : state.slots) light = {0, LightMode::Off};
  for (Light& light : state.agents) light = {0, LightMode::Off};
  state.fkeys = false;
  for (size_t i = 0; i < kFkeyCount; ++i) state.fkeyColors[i] = kFkeyDefaultColors[i];
}
