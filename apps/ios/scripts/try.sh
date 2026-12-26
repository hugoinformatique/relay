#!/bin/bash
# Essaie l'app compilée dans un simulateur, captures comprises. Après : bash apps/ios/scripts/build.sh simulateur
# Usage : try.sh [light|dark] [test à lancer…]
#         try.sh montre   captures de l'app de la montre, après : build.sh montre
set -euo pipefail
cd "$(dirname "$0")/.."
look="${1:-light}"
shift || true
mkdir -p build/logs "build/captures/$look"

# La montre n'a pas de parcours : chaque écran se demande à l'ouverture, avec des données inventées.
if [ "$look" = montre ]; then
  app=build/derived/Build/Products/Debug-watchsimulator/RelayWatch.app
  bundle="$(/usr/libexec/PlistBuddy -c "Print :CFBundleIdentifier" "$app/Info.plist")"
  # La plus petite et la plus grande montre du Mac : ce qui tient sur la première tient partout.
  sizes="$(xcrun simctl list devices available | sed -nE 's/^ +Apple Watch.*\(([0-9]+)mm\) \(([0-9A-F-]{36})\).*/\1 \2/p' | sort -n)"
  [ -n "$sizes" ] || { echo "Aucune montre simulée" >&2; xcrun simctl list devices available >&2; exit 1; }
  for size in "$(head -1 <<< "$sizes")" "$(tail -1 <<< "$sizes")"; do
    read -r mm device <<< "$size"
    xcrun simctl bootstatus "$device" -b > /dev/null
    xcrun simctl install "$device" "$app"
    for screen in accueil autres session question demande envoi attente injoignable; do
      xcrun simctl terminate "$device" "$bundle" > /dev/null 2>&1 || true
      xcrun simctl launch "$device" "$bundle" -relayDemo "$screen" -AppleLanguages "(fr)" -AppleLocale fr_FR > /dev/null
      # Le premier lancement d'une montre simulée neuve est lent.
      sleep "$([ "$screen" = accueil ] && echo 20 || echo 6)"
      xcrun simctl io "$device" screenshot "build/captures/$look/${mm}mm-$screen.png" > /dev/null
    done
    xcrun simctl spawn "$device" log show --last 4m --style compact --predicate 'process == "RelayWatch"' 2>/dev/null \
      | grep -iE " (E|F) |crash|fault" | tail -50 > "build/logs/montre-$mm.log" || true
    xcrun simctl shutdown "$device"
  done
  ls "build/captures/$look"
  exit
fi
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
# Un bouton de l'île ou d'un widget que iOS refuse d'exécuter ne laisse rien dans l'app : seuls ses journaux le disent.
xcrun simctl spawn "$device" log show --last 30m --style compact --predicate 'process IN {"chronod", "linkd"} AND (eventMessage CONTAINS "Failed to execute LNAction" OR eventMessage CONTAINS "is missing")' 2>/dev/null \
  | cut -c1-500 | tail -50 > "build/logs/boutons-$look.log" || true
exit "$status"
