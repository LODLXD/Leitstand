#pragma once

#include <stddef.h>
#include <stdint.h>

// Pin map and tuning constants, see docs/FIRMWARE.md sections 3, 5 and 9.
//
// Never use: GPIO 19/20 (native USB), 26..37 (flash and PSRAM on the N16R8,
// using them crashes the chip), 0/3/45/46 (strapping pins), 43/44 (UART0,
// receives boot messages), 48 and possibly 38 (onboard RGB LED).

namespace config {

// Encoder and its push button on the display board, all INPUT_PULLUP
constexpr uint8_t PIN_ENC_A = 4;
constexpr uint8_t PIN_ENC_B = 5;
constexpr uint8_t PIN_ENC_BUTTON = 6;  // active LOW

constexpr uint8_t PIN_BEEPER = 7;

// DWIN display on UART1. TX and RX are crossed: ESP TX -> display RX.
constexpr uint8_t PIN_DWIN_TX = 8;
constexpr uint8_t PIN_DWIN_RX = 9;
constexpr uint32_t DWIN_BAUD = 115200;

// Keys against GND, INPUT_PULLUP, active LOW. Index + 1 = key id in the
// protocol: 1..6 slots, 7 confirm, 8 reject, 9 correct, 10 MODE.
constexpr uint8_t KEY_COUNT = 10;
constexpr uint8_t PIN_KEYS[KEY_COUNT] = {13, 14, 15, 16, 17, 18, 21, 39, 40, 41};

// WS2812B chain via 74AHCT125 level shifter and 330 ohm
constexpr uint8_t PIN_LED_DATA = 47;
constexpr uint8_t LED_COUNT = 24;
constexpr uint8_t LED_RING_FIRST = 0;   // 12 LEDs around the knob
constexpr uint8_t LED_SLOT_FIRST = 12;  // slots 1..6
constexpr uint8_t LED_FKEY_FIRST = 18;  // confirm, reject, correct, MODE
constexpr uint8_t LED_DOCK_FIRST = 22;  // 2 dock LEDs

// Hard cap for LED brightness (20 % of 255) to stay within the USB power
// budget, regardless of what the host asks for.
constexpr uint8_t LED_MAX_BRIGHTNESS = 51;

// Input timing
constexpr uint32_t DEBOUNCE_MS = 20;
constexpr uint32_t LONG_PRESS_MS = 500;

// Show the "offline" view when no command arrived for this long.
constexpr uint32_t OFFLINE_TIMEOUT_MS = 5000;
// Retry interval when the display does not answer the handshake.
constexpr uint32_t DWIN_HANDSHAKE_RETRY_MS = 1000;
// Full brightness draws 200..300 mA, so start at roughly half.
constexpr uint8_t DWIN_DEFAULT_BACKLIGHT = 0x80;
// The DMT48270 panel is natively landscape (480x272). In the Ender 3 V2
// Marlin turned it upright with 1 (272x480), which cuts our layout off on the
// right. 0 is landscape; 2 is landscape upside down, if the display is
// mounted the other way round.
constexpr uint8_t DWIN_ROTATION = 0;
// UART1 TX buffer: large enough for a full redraw (about 1 KB), so drawing
// never waits for the 115200 baud line.
constexpr size_t DWIN_TX_BUFFER = 4096;
// Only start a redraw when this much TX space is free; otherwise try again on
// the next loop pass.
constexpr size_t DWIN_TX_RESERVE = 2048;

// Longest accepted JSON line from the Mac; longer lines are dropped whole.
constexpr size_t LINE_BUFFER = 2048;
// USB receive queue. The core's default of 256 bytes is smaller than one
// state line (about 700 bytes); when it is full the USB interrupt drops the
// rest of the packet, the JSON breaks and the device falls back to
// "offline". Room for two full lines keeps a slow loop pass harmless.
constexpr size_t USB_RX_BUFFER = 2 * LINE_BUFFER;

// Beeper type is unknown until tested (docs/FIRMWARE.md 3): an active beeper
// sounds with a plain HIGH, a passive one only clicks and needs a tone.
constexpr bool BEEPER_PASSIVE = false;
constexpr uint32_t BEEPER_TONE_HZ = 2700;

}  // namespace config
