#!/usr/bin/env bash
# Builds the Mac app and installs it to /Applications.
#
# macOS ties the Accessibility permission to the app's signature. Ad-hoc
# signed builds look like a new app every time, so the permission is lost on
# each update. With a local code signing certificate named
# "Leitstand Local Signing" in the login keychain (docs/COMPANION.md), every
# build keeps the same identity and the permission stays. Without it, the
# build is ad-hoc signed as before.
set -euo pipefail

cd "$(dirname "$0")/.."
identity=$(security find-identity 2>/dev/null | awk '/"Leitstand Local Signing"/ {print $2; exit}')
if [ -n "$identity" ]; then
  export APPLE_SIGNING_IDENTITY="$identity"
  echo "Signing with Leitstand Local Signing ($identity)"
else
  echo "No local certificate: ad-hoc signature, Accessibility must be granted again after installing"
fi

# The AppleScripts only fail at run time and CI (Linux) cannot check them
cargo test -p leitstand --locked

npx tauri build --bundles app
osascript -e 'quit app "Leitstand"' 2>/dev/null || true
sleep 1
rm -rf /Applications/Leitstand.app
cp -R target/release/bundle/macos/Leitstand.app /Applications/
open -a Leitstand
echo "Installed /Applications/Leitstand.app"

# The VS Code extension that lets the keys pick tabs (vscode/README.md)
if command -v code >/dev/null; then
  (cd ../vscode && npm ci --no-fund --no-audit && npm run package && code --install-extension leitstand-vscode.vsix --force)
  echo "Installed the Leitstand extension; reload open VS Code windows once"
fi
