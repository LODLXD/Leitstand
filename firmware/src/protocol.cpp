#include "protocol.h"

#include <ArduinoJson.h>
#include <stdio.h>
#include <string.h>

#include "color_util.h"
#include "text.h"

namespace protocol {

namespace {

template <size_t N>
void copyText(JsonVariantConst value, char (&out)[N]) {
  // Numbers or objects where text is expected end up empty, not as garbage
  text::toDisplayAscii(value.is<const char*>() ? value.as<const char*>() : "", out, N);
}

void copyColor(JsonVariantConst value, uint32_t& out) {
  if (value.is<const char*>()) color::parseHex(value.as<const char*>(), out);
}

bool equals(JsonVariantConst value, const char* expected) {
  const char* s = value.is<const char*>() ? value.as<const char*>() : nullptr;
  return s != nullptr && strcmp(s, expected) == 0;
}

View parseView(JsonVariantConst value) {
  if (equals(value, "preview")) return View::Preview;
  if (equals(value, "overview")) return View::Overview;
  if (equals(value, "insights")) return View::Insights;
  if (equals(value, "mode")) return View::Mode;
  if (equals(value, "critical")) return View::Critical;
  return View::Main;  // also for missing or unknown values
}

Style parseStyle(JsonVariantConst value) {
  if (equals(value, "active")) return Style::Active;
  if (equals(value, "alert")) return Style::Alert;
  if (equals(value, "muted")) return Style::Muted;
  return Style::Normal;
}

RingMode parseRingMode(JsonVariantConst value) {
  if (equals(value, "solid")) return RingMode::Solid;
  if (equals(value, "pulse")) return RingMode::Pulse;
  if (equals(value, "flash")) return RingMode::Flash;
  return RingMode::Off;
}

LightMode parseLightMode(JsonVariantConst value) {
  if (equals(value, "dim")) return LightMode::Dim;
  if (equals(value, "on")) return LightMode::On;
  if (equals(value, "pulse")) return LightMode::Pulse;
  if (equals(value, "blink")) return LightMode::Blink;
  return LightMode::Off;
}

// Entries that are not objects, or have no valid colour, stay off
template <size_t N>
void parseLights(JsonArrayConst values, Light (&out)[N]) {
  size_t i = 0;
  for (JsonVariantConst value : values) {
    if (i >= N) break;
    Light& light = out[i++];
    JsonObjectConst obj = value.as<JsonObjectConst>();
    if (obj.isNull() || !obj["color"].is<const char*>() ||
        !color::parseHex(obj["color"].as<const char*>(), light.color)) {
      light = {0, LightMode::Off};
      continue;
    }
    light.mode = parseLightMode(obj["mode"]);
  }
}

int clampPercent(int value) { return value < 0 ? 0 : (value > 100 ? 100 : value); }

void parseState(JsonObjectConst obj, State& out) {
  resetState(out);
  out.view = parseView(obj["view"]);

  JsonObjectConst header = obj["header"];
  copyText(header["title"], out.title);
  copyText(header["time"], out.time);
  copyColor(header["color"], out.headerColor);

  JsonArrayConst lines = obj["lines"];
  for (JsonObjectConst line : lines) {
    if (out.lineCount >= kMaxLines) break;  // more lines do not fit
    Line& l = out.lines[out.lineCount++];
    copyText(line["text"], l.text);
    copyText(line["right"], l.right);
    copyText(line["note"], l.note);
    l.style = parseStyle(line["style"]);
    if (line["bar"].is<int>()) l.bar = static_cast<int8_t>(clampPercent(line["bar"].as<int>()));
    if (line["color"].is<const char*>()) l.hasColor = color::parseHex(line["color"].as<const char*>(), l.color);
  }

  copyText(obj["footer"], out.footer);

  JsonArrayConst side = obj["side"];
  for (JsonObjectConst entry : side) {
    if (out.sideCount >= kMaxSide) break;
    SideEntry& e = out.side[out.sideCount++];
    copyText(entry["text"], e.text);
    copyText(entry["right"], e.right);
  }

  JsonObjectConst notice = obj["notice"];
  if (!notice.isNull() && notice["text"].is<const char*>()) {
    out.hasNotice = true;
    copyText(notice["text"], out.noticeText);
    out.noticeColor = 0xF59E0B;  // orange unless the Mac sends the project colour
    copyColor(notice["color"], out.noticeColor);
  }

  JsonObjectConst window = obj["window"];
  if (!window.isNull()) {
    out.hasWindow = true;
    copyText(window["label"], out.windowLabel);
    copyText(window["remaining"], out.windowRemaining);
  }

  JsonObjectConst ring = obj["ring"];
  copyColor(ring["color"], out.ringColor);
  out.ringMode = parseRingMode(ring["mode"]);

  parseLights(obj["slots"], out.slots);
  parseLights(obj["agents"], out.agents);

  // "on" keeps the default colours; an object sets them per key, so the Mac
  // can let the user choose (keys left out keep their default)
  JsonVariantConst fkeys = obj["fkeys"];
  if (fkeys.is<JsonObjectConst>()) {
    out.fkeys = true;
    static const char* const kNames[kFkeyCount] = {"confirm", "cancel", "pause", "model"};
    for (size_t i = 0; i < kFkeyCount; ++i) copyColor(fkeys[kNames[i]], out.fkeyColors[i]);
  } else {
    out.fkeys = equals(fkeys, "on");
  }
}

}  // namespace

Command parseLine(const char* line, State& state) {
  Command command;
  if (line == nullptr) return command;

  JsonDocument doc;
  // Our messages are at most three levels deep; deeper input is rejected
  // early instead of using up memory.
  const DeserializationError error = deserializeJson(doc, line, DeserializationOption::NestingLimit(4));
  if (error || !doc.is<JsonObjectConst>()) return command;
  JsonObjectConst obj = doc.as<JsonObjectConst>();
  JsonVariantConst cmd = obj["cmd"];
  if (!cmd.is<const char*>()) return command;

  if (equals(cmd, "state")) {
    // Parse into a copy, so `state` changes in one step
    static State parsed;
    parseState(obj, parsed);
    state = parsed;
    command.type = CommandType::State;
  } else if (equals(cmd, "beep")) {
    command.type = beeper::parsePattern(obj["pattern"].as<const char*>(), command.pattern) ? CommandType::Beep
                                                                                          : CommandType::Unknown;
  } else if (equals(cmd, "brightness")) {
    command.type = CommandType::Brightness;
    if (obj["display"].is<int>()) {
      command.hasDisplay = true;
      command.displayPercent = clampPercent(obj["display"].as<int>());
    }
    if (obj["leds"].is<int>()) {
      command.hasLeds = true;
      command.ledsPercent = clampPercent(obj["leds"].as<int>());
    }
  } else if (equals(cmd, "sound")) {
    if (obj["on"].is<bool>()) {
      command.type = CommandType::Sound;
      command.soundOn = obj["on"].as<bool>();
    } else {
      command.type = CommandType::Unknown;
    }
  } else if (equals(cmd, "ping")) {
    command.type = CommandType::Ping;
  } else if (equals(cmd, "pair") || equals(cmd, "session")) {
    const char* field = equals(cmd, "pair") ? "key" : "nonce";
    const char* hex = obj[field].is<const char*>() ? obj[field].as<const char*>() : nullptr;
    if (hex != nullptr && strlen(hex) < sizeof(command.hex)) {
      strcpy(command.hex, hex);
      command.type = equals(cmd, "pair") ? CommandType::Pair : CommandType::Session;
    } else {
      command.type = CommandType::Unknown;
    }
  } else {
    command.type = CommandType::Unknown;
  }
  return command;
}

bool eventAllowed(View shown, Input input, config::KeyGroup key) {
  if (shown != View::Critical) return true;
  return input == Input::Key && key == config::KeyGroup::Cancel;
}

namespace {

size_t finish(int written, size_t size) {
  return (written > 0 && static_cast<size_t>(written) < size) ? static_cast<size_t>(written) : 0;
}

}  // namespace

size_t formatHello(char* out, size_t size, const char* firmwareVersion, int protocolVersion, bool paired) {
  return finish(
      snprintf(out, size, "{\"evt\":\"hello\",\"fw\":\"%s\",\"proto\":%d,\"display\":\"dwin480x272\",\"paired\":%s}\n",
               firmwareVersion, protocolVersion, paired ? "true" : "false"),
      size);
}

size_t formatPaired(char* out, size_t size) { return finish(snprintf(out, size, "{\"evt\":\"paired\"}\n"), size); }

const char* keyName(config::KeyGroup key) {
  switch (key) {
    case config::KeyGroup::Slot: return "slot";
    case config::KeyGroup::Agent: return "agent";
    case config::KeyGroup::Confirm: return "confirm";
    case config::KeyGroup::Cancel: return "cancel";
    case config::KeyGroup::Pause: return "pause";
    case config::KeyGroup::Model: return "model";
  }
  return "";
}

size_t formatKey(char* out, size_t size, config::KeyGroup key, uint8_t n, bool longPress) {
  const char* press = longPress ? "long" : "short";
  // Only grouped keys carry a number
  if (key == config::KeyGroup::Slot || key == config::KeyGroup::Agent) {
    return finish(snprintf(out, size, "{\"evt\":\"key\",\"key\":\"%s\",\"n\":%u,\"press\":\"%s\"}\n", keyName(key),
                           static_cast<unsigned>(n), press),
                  size);
  }
  return finish(snprintf(out, size, "{\"evt\":\"key\",\"key\":\"%s\",\"press\":\"%s\"}\n", keyName(key), press), size);
}

size_t formatKnobTurn(char* out, size_t size, int delta) {
  return finish(snprintf(out, size, "{\"evt\":\"knob\",\"delta\":%d}\n", delta), size);
}

size_t formatKnobPress(char* out, size_t size, bool longPress) {
  return finish(snprintf(out, size, "{\"evt\":\"knob\",\"press\":\"%s\"}\n", longPress ? "long" : "short"), size);
}

}  // namespace protocol
