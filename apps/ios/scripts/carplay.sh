#!/bin/bash
# Après build.sh iphone : l'app compilée porte CarPlay (1), ou n'en porte rien (0, le défaut).
# Usage : carplay.sh 0|1
set -euo pipefail
cd "$(dirname "$0")/.."
want="${1:?0 ou 1}"
options=()
[ "$want" = 1 ] && options=(RELAY_CARPLAY=1)
# Sans signature, aucun droit n'est écrit dans l'app : on lit le fichier avec lequel elle serait signée.
entitlements="$(xcodebuild -project Relay.xcodeproj -scheme Relay -configuration Release -destination "generic/platform=iOS" \
  -derivedDataPath build/derived -skipPackagePluginValidation -skipMacroValidation -showBuildSettings -json ${options[@]+"${options[@]}"} 2>/dev/null \
  | python3 -c 'import json,sys; print(next(t["buildSettings"]["CODE_SIGN_ENTITLEMENTS"] for t in json.load(sys.stdin) if t["target"] == "Relay"))')"
python3 - "$want" build/derived/Build/Products/Release-iphoneos/Relay.app/Info.plist "$entitlements" <<'PY'
import plistlib, sys

want, info, used = sys.argv[1] == "1", sys.argv[2], sys.argv[3]
read = lambda path: plistlib.load(open(path, "rb"))
app, rights = read(info), read(used)
key = "com.apple.developer.carplay-voice-based-conversation"
role = "CPTemplateApplicationSceneSessionRoleApplication"
scenes = app.get("UIApplicationSceneManifest", {}).get("UISceneConfigurations", {})
problems = []
if want:
    if rights.pop(key, False) is not True:
        problems.append(f"{used} ne porte pas le droit CarPlay")
    if rights != read("Config/App.entitlements"):
        problems.append(f"{used} et Config/App.entitlements ont divergé")
    if [s.get("UISceneDelegateClassName") for s in scenes.get(role, [])] != ["Relay.CarPlaySceneDelegate"]:
        problems.append(f"la scène CarPlay manque dans Info.plist, qui déclare : {app.get('UIApplicationSceneManifest')}")
else:
    if any("carplay" in name.lower() for name in rights):
        problems.append(f"l'app par défaut serait signée avec un droit CarPlay ({used})")
    if "carplay" in str(app).lower():
        problems.append("l'app par défaut déclare CarPlay dans Info.plist")
# Le prétraitement ne doit rien avoir mangé du reste.
if app.get("NSAppTransportSecurity") != {
    "NSAllowsLocalNetworking": True,
    "NSExceptionDomains": {net: {"NSExceptionAllowsInsecureHTTPLoads": True} for net in ("100.64.0.0/10", "fd7a:115c:a1e0::/48")},
}:
    problems.append("Info.plist a perdu ses règles réseau")
if problems:
    sys.exit("\n".join(problems))
print(f"CarPlay {'actif' if want else 'absent'} : conforme")
PY
