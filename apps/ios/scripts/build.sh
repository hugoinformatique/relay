#!/bin/bash
# Compile l'app sans compte Apple. Sur un Mac : bash apps/ios/scripts/build.sh simulateur|iphone [REGLAGE=valeur…]
set -euo pipefail
cd "$(dirname "$0")/.."
mkdir -p build/logs
mode="${1:-simulateur}"
# La suite de la ligne va à xcodebuild : RELAY_CARPLAY=1 par exemple.
shift $(($# > 0 ? 1 : 0))
case "$mode" in
  # Signature locale : le groupe d'apps n'existe dans le simulateur qu'avec les droits de l'app.
  simulateur) options=(build-for-testing -configuration Debug -destination "generic/platform=iOS Simulator" ARCHS=arm64 CODE_SIGN_IDENTITY=-) ;;
  iphone) options=(build -configuration Release -destination "generic/platform=iOS" CODE_SIGNING_ALLOWED=NO) ;;
  *) echo "simulateur ou iphone" >&2; exit 2 ;;
esac
options+=("$@")
log="build/logs/$mode${1:+-$1}.log"
status=0
# Toutes les erreurs d'un coup, plutôt que la première seulement.
xcodebuild -project Relay.xcodeproj -scheme Relay -derivedDataPath build/derived -skipPackagePluginValidation -skipMacroValidation \
  -IDEBuildingContinueBuildingAfterErrors=YES "${options[@]}" > "$log" 2>&1 || status=$?
grep -E "(error|warning): " "$log" | grep -v "SourcePackages/\|couldn’t be opened\|nable to resolve module" | sed "s#$PWD/##" | sort -u | head -150 || true
# Un arrêt du compilateur ne se présente pas comme une erreur.
grep -E "^[0-9]+\.\s+(While|for)|Program crashed" "$log" | sort -u | cut -c1-400 | head -10 || true
if [ "$status" -ne 0 ]; then tail -20 "$log"; exit "$status"; fi
echo "Compilé pour : $mode $*"
