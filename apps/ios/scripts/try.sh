#!/bin/bash
# Essaie l'app compilée dans un simulateur, captures comprises. Après : bash apps/ios/scripts/build.sh simulateur
# Usage : try.sh [light|dark] [test à lancer…]
set -euo pipefail
cd "$(dirname "$0")/.."
look="${1:-light}"
shift || true
mkdir -p build/logs "build/captures/$look"
device="$(xcrun simctl list devices available | grep -E "^ +iPhone 17 Pro \(" | tail -1 | grep -oE "[0-9A-F-]{36}")"
xcrun simctl bootstatus "$device" -b > /dev/null
xcrun simctl ui "$device" appearance "$look"
# Le clavier d'un simulateur neuf s'ouvre sur une présentation qui masque les touches.
xcrun simctl spawn "$device" defaults write com.apple.keyboard.preferences DidShowContinuousPathIntroduction -bool YES || true
xcrun simctl status_bar "$device" override --time 9:41 --batteryState charged --batteryLevel 100 --cellularBars 4 --wifiBars 3 || true
# Une adresse comme celles de Tailscale : c'est elle que les règles réseau d'iOS doivent accepter.
sudo ifconfig lo0 alias 100.101.102.103 || true
rm -f build/link
node scripts/fake-agent.mjs 100.101.102.103 7410 build/link > "build/logs/faux-agent-$look.log" 2>&1 &
trap 'kill %1 2>/dev/null || true' EXIT
for _ in $(seq 50); do [ -s build/link ] && break; sleep 0.1; done
only=()
for name in "$@"; do only+=("-only-testing:RelayUITests/RelayUITests/$name"); done
status=0
rm -rf "build/$look.xcresult"
TEST_RUNNER_RELAY_LINK="$(cat build/link)" xcodebuild test-without-building -project Relay.xcodeproj -scheme Relay -destination "id=$device" -derivedDataPath build/derived \
  -resultBundlePath "build/$look.xcresult" ${only[@]+"${only[@]}"} > "build/logs/essai-$look.log" 2>&1 || status=$?
grep -E "^Test Case .*(passed|failed|skipped)|error: " "build/logs/essai-$look.log" | cut -c1-400 | sort -u | head -40 || true
xcrun xcresulttool export attachments --path "build/$look.xcresult" --output-path "build/captures/$look" > /dev/null || true
xcrun simctl spawn "$device" log show --last 8m --style compact --predicate 'process IN {"Relay", "RelayIsland", "RelayNotice"}' 2>/dev/null \
  | grep -iE " (E|F) |error|denied|ATS|Transport Security|crash" | grep -v "CoreHaptics\|hapticpatternlibrary" | tail -200 > "build/logs/app-$look.log" || true
exit "$status"
