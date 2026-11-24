#include <string.h>
#include <unity.h>

#include <string>
#include <vector>

#include "line_reader.h"

void setUp() {}
void tearDown() {}

namespace {
template <size_t N>
std::vector<std::string> feedAll(LineReader<N>& reader, const char* input) {
  std::vector<std::string> lines;
  for (const char* p = input; *p != '\0'; ++p) {
    const char* line = reader.feed(*p);
    if (line != nullptr) lines.push_back(line);
  }
  return lines;
}
}  // namespace

void test_splits_lines_and_ignores_carriage_return() {
  LineReader<32> reader;
  const auto lines = feedAll(reader, "{\"cmd\":\"ping\"}\r\nabc\n\n");
  TEST_ASSERT_EQUAL_size_t(3, lines.size());
  TEST_ASSERT_EQUAL_STRING("{\"cmd\":\"ping\"}", lines[0].c_str());
  TEST_ASSERT_EQUAL_STRING("abc", lines[1].c_str());
  TEST_ASSERT_EQUAL_STRING("", lines[2].c_str());
}

void test_overlong_line_is_dropped_whole() {
  LineReader<8> reader;
  const auto lines = feedAll(reader, "0123456789ABCDEF\nok\n");
  TEST_ASSERT_EQUAL_size_t(1, lines.size());
  TEST_ASSERT_EQUAL_STRING("ok", lines[0].c_str());
  TEST_ASSERT_EQUAL_size_t(1, reader.droppedLines());
}

void test_line_of_exact_capacity_minus_one_fits() {
  LineReader<8> reader;
  const auto lines = feedAll(reader, "1234567\n");
  TEST_ASSERT_EQUAL_size_t(1, lines.size());
  TEST_ASSERT_EQUAL_STRING("1234567", lines[0].c_str());
}

int main() {
  UNITY_BEGIN();
  RUN_TEST(test_splits_lines_and_ignores_carriage_return);
  RUN_TEST(test_overlong_line_is_dropped_whole);
  RUN_TEST(test_line_of_exact_capacity_minus_one_fits);
  return UNITY_END();
}
