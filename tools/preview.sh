#!/usr/bin/env bash
# Renders every display view with invented example states into
# docs/screenshots/ansicht-*.png, without hardware: the native test
# test_preview writes SVGs, headless Chrome turns them into PNGs.
#
# Usage: tools/preview.sh
#   CHROME_PATH  Chrome or Chromium binary (default: macOS Google Chrome)
#   OUT_DIR      target folder (default: docs/screenshots)
set -euo pipefail

root="$(cd "$(dirname "$0")/.." && pwd)"
out="${OUT_DIR:-$root/docs/screenshots}"
chrome="${CHROME_PATH:-/Applications/Google Chrome.app/Contents/MacOS/Google Chrome}"
pio="$root/firmware/.venv/bin/pio"

mkdir -p "$out"
tmp="$(mktemp -d)"
trap 'rm -rf "$tmp"' EXIT

(cd "$root/firmware" && PREVIEW_DIR="$tmp" "$pio" test -e native -f test_preview >/dev/null)

for svg in "$tmp"/*.svg; do
  name="$(basename "$svg" .svg)"
  # Display is 480x272; rendered at 2x for sharp README images
  "$chrome" --headless=new --disable-gpu --hide-scrollbars --force-device-scale-factor=1 \
    --window-size=960,544 --screenshot="$out/$name.png" "file://$svg" >/dev/null 2>&1
  echo "$out/$name.png"
done
