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
  for (SlotState& slot : state.slots) slot = SlotState::Idle;
  state.fkeys = false;
  state.dock = Dock::Empty;
}
