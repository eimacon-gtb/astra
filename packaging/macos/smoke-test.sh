#!/bin/bash
# Open dist/Astra.app, check that it stays up and quits cleanly, and save a
# screenshot to dist/smoke-test.png.
set -euo pipefail
cd "$(dirname "$0")/../.."

running() { pgrep -f "dist/Astra.app/Contents/MacOS/Astra" >/dev/null; }

open "$PWD/dist/Astra.app"
sleep 8
running || { echo "Astra did not stay open"; exit 1; }
screencapture -x dist/smoke-test.png || echo "No screenshot: screen recording is not allowed here"

test -s "$HOME/Library/Application Support/Astra/config.astra" || { echo "No config file was written"; exit 1; }

osascript -e 'tell application id "com.eimacon.astra" to quit'
for _ in $(seq 20); do
  running || { echo "Opened and quit cleanly"; exit 0; }
  sleep 0.5
done
echo "Astra did not quit"
exit 1
