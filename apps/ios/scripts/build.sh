#!/bin/bash
# Compile l'app sans compte Apple. Sur un Mac : bash apps/ios/scripts/build.sh simulateur|iphone|montre [REGLAGE=valeur…]
# La montre est embarquée dans l'app : « simulateur » et « iphone » la compilent aussi. « montre » ne compile
# qu'elle, pour ses captures.
set -euo pipefail
cd "$(dirname "$0")/.."
mkdir -p build/logs
scheme=Relay
mode="${1:-simulateur}"
# La suite de la ligne va à xcodebuild : RELAY_CARPLAY=1 par exemple.
shift $(($# > 0 ? 1 : 0))
case "$mode" in
  # Signature locale : le groupe d'apps n'existe dans le simulateur qu'avec les droits de l'app.
  simulateur) options=(build-for-testing -configuration Debug -destination "generic/platform=iOS Simulator" ARCHS=arm64 CODE_SIGN_IDENTITY=-) ;;
  iphone) options=(build -configuration Release -destination "generic/platform=iOS" CODE_SIGNING_ALLOWED=NO) ;;
  montre) scheme=RelayWatch; options=(build -configuration Debug -destination "generic/platform=watchOS Simulator" ARCHS=arm64 CODE_SIGN_IDENTITY=-) ;;
  *) echo "simulateur, iphone ou montre" >&2; exit 2 ;;
esac
options+=("$@")
log="build/logs/$mode${1:+-$1}.log"
status=0
# Toutes les erreurs d'un coup, plutôt que la première seulement.
xcodebuild -project Relay.xcodeproj -scheme "$scheme" -derivedDataPath build/derived -skipPackagePluginValidation -skipMacroValidation \
  -IDEBuildingContinueBuildingAfterErrors=YES "${options[@]}" > "$log" 2>&1 || status=$?
grep -E "(error|warning): " "$log" | grep -v "SourcePackages/\|couldn’t be opened\|nable to resolve module" | sed "s#$PWD/##" | sort -u | head -150 || true
# Un arrêt du compilateur ne se présente pas comme une erreur.
grep -E "^[0-9]+\.\s+(While|for)|Program crashed" "$log" | sort -u | cut -c1-400 | head -10 || true
if [ "$status" -ne 0 ]; then tail -20 "$log"; exit "$status"; fi

# Une app iPhone qui part sans sa montre ne se remarque qu'une fois installée.
if [ "$mode" = iphone ]; then
  app=build/derived/Build/Products/Release-iphoneos/Relay.app
  watch="$app/Watch/RelayWatch.app"
  [ -d "$watch" ] || { echo "La montre n'est pas dans l'app : $watch" >&2; exit 1; }
  key() { /usr/libexec/PlistBuddy -c "Print :$2" "$1/Info.plist"; }
  same() { [ "$1" = "$2" ] || { echo "Montre : $1, attendu $2" >&2; exit 1; }; }
  same "$(key "$watch" CFBundleIdentifier)" "$(key "$app" CFBundleIdentifier).watchkitapp"
  same "$(key "$watch" WKCompanionAppBundleIdentifier)" "$(key "$app" CFBundleIdentifier)"
  same "$(key "$watch" CFBundleShortVersionString)" "$(key "$app" CFBundleShortVersionString)"
  same "$(key "$watch" CFBundleVersion)" "$(key "$app" CFBundleVersion)"
  # Les montres d'avant la Series 9 sont en arm64_32.
  archs="$(lipo -archs "$watch/RelayWatch")"
  [[ " $archs " == *" arm64_32 "* ]] || { echo "La montre n'est compilée que pour : $archs" >&2; exit 1; }
  echo "Montre embarquée : $(key "$watch" CFBundleIdentifier) $(key "$watch" CFBundleShortVersionString), $archs"
fi
echo "Compilé pour : $mode $*"
