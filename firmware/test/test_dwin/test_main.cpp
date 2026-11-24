#include <string.h>
#include <unity.h>

#include <vector>

#include "color_util.h"
#include "dwin.h"

void setUp() {}
void tearDown() {}

namespace {

struct BufferSink : dwin::ByteSink {
  std::vector<uint8_t> bytes;
  void write(const uint8_t* data, size_t len) override { bytes.insert(bytes.end(), data, data + len); }
};

void expectBytes(const std::vector<uint8_t>& expected, const std::vector<uint8_t>& actual) {
  TEST_ASSERT_EQUAL_size_t(expected.size(), actual.size());
  TEST_ASSERT_EQUAL_HEX8_ARRAY(expected.data(), actual.data(), expected.size());
}

}  // namespace

void test_text_matches_spec_example() {
  // docs/FIRMWARE.md 4.2: "Hallo" white on black, 8x16, at (10, 20)
  BufferSink sink;
  dwin::Encoder dwin(sink);
  dwin.text(10, 20, gfx::Font::F8x16, 0xFFFF, 0x0000, "Hallo");
  expectBytes({0xAA, 0x11, 0x41, 0xFF, 0xFF, 0x00, 0x00, 0x00, 0x0A, 0x00, 0x14, 0x48, 0x61, 0x6C, 0x6C, 0x6F, 0xCC,
               0x33, 0xC3, 0x3C},
              sink.bytes);
}

void test_simple_commands() {
  BufferSink sink;
  dwin::Encoder dwin(sink);
  dwin.handshake();
  expectBytes({0xAA, 0x00, 0xCC, 0x33, 0xC3, 0x3C}, sink.bytes);
  sink.bytes.clear();
  dwin.update();
  expectBytes({0xAA, 0x3D, 0xCC, 0x33, 0xC3, 0x3C}, sink.bytes);
  sink.bytes.clear();
  dwin.backlight(0x80);
  expectBytes({0xAA, 0x30, 0x80, 0xCC, 0x33, 0xC3, 0x3C}, sink.bytes);
  sink.bytes.clear();
  dwin.rotation(dwin::Rotation::Deg90);
  expectBytes({0xAA, 0x34, 0x5A, 0xA5, 0x01, 0xCC, 0x33, 0xC3, 0x3C}, sink.bytes);
  sink.bytes.clear();
  dwin.clear(color::rgb565(0x0D1014));
  expectBytes({0xAA, 0x01, 0x08, 0x82, 0xCC, 0x33, 0xC3, 0x3C}, sink.bytes);
}

void test_filled_rect_with_big_endian_coordinates() {
  BufferSink sink;
  dwin::Encoder dwin(sink);
  dwin.fillRect(0, 60, 479, 271, 0xF800);
  expectBytes({0xAA, 0x05, 0x01, 0xF8, 0x00, 0x00, 0x00, 0x00, 0x3C, 0x01, 0xDF, 0x01, 0x0F, 0xCC, 0x33, 0xC3, 0x3C},
              sink.bytes);
}

void test_negative_coordinates_are_clamped() {
  BufferSink sink;
  dwin::Encoder dwin(sink);
  dwin.fillRect(-5, -1, 3, 3, 0);
  TEST_ASSERT_EQUAL_HEX8(0x00, sink.bytes[5]);
  TEST_ASSERT_EQUAL_HEX8(0x00, sink.bytes[6]);
  TEST_ASSERT_EQUAL_HEX8(0x00, sink.bytes[8]);
}

void test_long_text_is_cut() {
  BufferSink sink;
  dwin::Encoder dwin(sink);
  char text[100];
  memset(text, 'x', sizeof(text) - 1);
  text[sizeof(text) - 1] = '\0';
  dwin.text(0, 0, gfx::Font::F6x12, 0, 0, text);
  TEST_ASSERT_EQUAL_size_t(11 + dwin::kMaxTextChars + 4, sink.bytes.size());
  TEST_ASSERT_EQUAL_HEX8(0x3C, sink.bytes.back());
}

void test_handshake_matcher_finds_answer_in_noise() {
  dwin::HandshakeMatcher matcher;
  const uint8_t stream[] = {0x12, 0xAA, 0xAA, 0x00, 0x4F, 0x4B, 0xCC, 0x33, 0xC3, 0x3C};
  int matches = 0;
  for (uint8_t b : stream) matches += matcher.feed(b) ? 1 : 0;
  TEST_ASSERT_EQUAL(1, matches);
}

void test_handshake_matcher_rejects_partial_answer() {
  dwin::HandshakeMatcher matcher;
  const uint8_t stream[] = {0xAA, 0x00, 0x4F, 0x4C, 0xCC, 0x33, 0xC3, 0x3C};
  for (uint8_t b : stream) TEST_ASSERT_FALSE(matcher.feed(b));
}

int main() {
  UNITY_BEGIN();
  RUN_TEST(test_text_matches_spec_example);
  RUN_TEST(test_simple_commands);
  RUN_TEST(test_filled_rect_with_big_endian_coordinates);
  RUN_TEST(test_negative_coordinates_are_clamped);
  RUN_TEST(test_long_text_is_cut);
  RUN_TEST(test_handshake_matcher_finds_answer_in_noise);
  RUN_TEST(test_handshake_matcher_rejects_partial_answer);
  return UNITY_END();
}
