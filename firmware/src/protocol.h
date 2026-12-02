#pragma once

#include <stddef.h>
#include <stdint.h>

#include "beeper.h"
#include "config.h"
#include "state.h"

// JSON lines between device and Mac (docs/PROTOCOL.md). Hardware independent.

namespace protocol {

enum class CommandType : uint8_t {
  Invalid,  // not JSON, not an object or no "cmd": dropped silently
  Unknown,  // valid, but a command this firmware does not know: ignored
  State,
  Beep,
  Brightness,
  Sound,
  Ping,
  Pair,     // new key from the Mac, waits for both keys on the device
  Session,  // nonce for signing the events of this connection
};

struct Command {
  CommandType type = CommandType::Invalid;
  beeper::Pattern pattern = beeper::Pattern::None;
  bool hasDisplay = false;
  int displayPercent = 0;
  bool hasLeds = false;
  int ledsPercent = 0;
  bool soundOn = true;
  // Pair: the key, Session: the nonce, both as hex as sent (checked later)
  char hex[65] = "";
};

// Parses one line. For a "state" command the result is written to `state`
// (complete, with defaults for missing fields); for anything else `state`
// stays untouched.
Command parseLine(const char* line, State& state);

// Inputs the firmware reports to the Mac.
enum class Input : uint8_t { Key, Knob, KnobPress };

// Safety filter (docs/SECURITY.md): while "critical" is shown only the cancel
// key is sent. Knob, knob press, confirm and all other keys are not. `key`
// only counts for Input::Key.
bool eventAllowed(View shown, Input input, config::KeyGroup key);

const char* keyName(config::KeyGroup key);

// Event lines, each ends with '\n'. Return the length written (0 if the
// buffer is too small).
size_t formatHello(char* out, size_t size, const char* firmwareVersion, int protocolVersion, bool paired);
// Sent (signed with the new key) once both keys accepted it.
size_t formatPaired(char* out, size_t size);
size_t formatKey(char* out, size_t size, config::KeyGroup key, uint8_t n, bool longPress);
size_t formatKnobTurn(char* out, size_t size, int delta);
size_t formatKnobPress(char* out, size_t size, bool longPress);

}  // namespace protocol
