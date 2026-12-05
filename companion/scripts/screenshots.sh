#!/usr/bin/env bash
# Screenshots of the Mac app window with made-up data, for the README.
# Runs the UI in a browser with the demo stand-in for the Rust core
# (src/demo.ts), so no device, no database and no real projects are involved.
#
#   CHROME_PATH  Chrome or Chromium binary (default: macOS Google Chrome)
#   OUT_DIR      target folder (default: ../docs/screenshots)
set -euo pipefail

cd "$(dirname "$0")/.."
chrome="${CHROME_PATH:-/Applications/Google Chrome.app/Contents/MacOS/Google Chrome}"
out="${OUT_DIR:-../docs/screenshots}"
port=1421
mkdir -p "$out"

npx vite --port "$port" --strictPort >/dev/null 2>&1 &
vite=$!
trap 'kill $vite 2>/dev/null' EXIT
for _ in $(seq 1 50); do
  curl -fsS "http://127.0.0.1:$port/" >/dev/null 2>&1 && break
  sleep 0.2
done

shot() { # name, url suffix, extra chrome flags, window size
  "$chrome" --headless=new --disable-gpu --hide-scrollbars --force-device-scale-factor=2 \
    --window-size="${4:-1100,760}" --virtual-time-budget=4000 ${3:-} \
    --screenshot="$out/$1.png" "http://127.0.0.1:$port/?demo$2" >/dev/null 2>&1
  echo "$out/$1.png"
}

# Dark like the device; one light shot to show the other theme
dark="--blink-settings=preferredColorScheme=0"
shot app-heute "#today" "$dark"
shot app-kalender "#calendar" "$dark"
shot app-statistik "#stats" "$dark"
shot app-projekte "#projects" "$dark"
shot app-tasten "#keys" "$dark"
shot app-einstellungen "#settings" "$dark"
# Tall enough to reach the Versionen section at the end of the settings
shot app-versionen "#settings" "$dark" 1100,1000
shot app-heute-hell "#today" "--blink-settings=preferredColorScheme=1"
