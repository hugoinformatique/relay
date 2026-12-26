#!/usr/bin/env bash
# Vérifie les scripts de livraison avec des valeurs factices : aucune clé réelle, rien n'est publié.
set -euo pipefail
cd "$(dirname "$0")/.."
root="$PWD"
work="$(mktemp -d)"
trap 'rm -rf "$work"' EXIT
failures=0
check() { # nom, résultat attendu, résultat obtenu
    if [ "$2" = "$3" ]; then echo "ok  $1"; else echo "KO  $1 : attendu « $2 », obtenu « $3 »"; failures=1; fi
}

apple=(APPLE_CERTIFICATE=x APPLE_CERTIFICATE_PASSWORD=x APPLE_SIGNING_IDENTITY=x
    APPLE_API_ISSUER=x APPLE_API_KEY=x APPLE_API_PRIVATE_KEY=x)
mode() { env -i PATH="$PATH" "$@" scripts/signing-mode.sh 2>&1 || true; }
check "aucun secret Apple" adhoc "$(mode)"
check "secrets vides, comme les donne GitHub" adhoc "$(mode APPLE_CERTIFICATE= APPLE_API_KEY=)"
check "tous les secrets Apple" apple "$(mode "${apple[@]}")"
check "un secret manquant" "Signature Apple incomplète, secrets manquants : APPLE_API_PRIVATE_KEY" \
    "$(mode "${apple[@]:0:5}")"

# Sans cette section, le plugin de mise à jour empêche l'app de démarrer.
check "configuration de l'updater" "string true" "$(node -p "
    const { updater } = JSON.parse(fs.readFileSync('apps/desktop/src-tauri/tauri.conf.json')).plugins;
    typeof updater.pubkey + ' ' + updater.requireSignedVersion")"

check "versions d'accord" "$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)" "$(scripts/version.sh)"

node scripts/notes.mjs release "$(scripts/version.sh)" >"$work/notes.md"
check "notes de la Release, texte commun compris" "2" "$(grep -cE '^## (Nouveautés|Installer)$' "$work/notes.md")"
check "notes du manifeste" "$(scripts/version.sh)" \
    "$(node scripts/notes.mjs manifest "$(scripts/version.sh)" | node -p "JSON.parse(fs.readFileSync(0)).version")"
printf '[{"version":"0.0.1","date":"2026-01-01","title":"Essai","items":[{"kind":"new","on":["mac"],"title":"Essai","body":"Essai."}]}]' >"$work/notes.json"
check "version courante sans notes" "$work/notes.json ne décrit pas la version $(scripts/version.sh)." \
    "$(RELAY_NOTES="$work/notes.json" node scripts/notes.mjs check 2>&1 || true)"
sed -i.bak 's/"title":"Essai"/"title":"Essai."/' "$work/notes.json"
check "titre ponctué refusé" "0.0.1, titre : pas de point final" \
    "$(RELAY_NOTES="$work/notes.json" node scripts/notes.mjs check 2>&1 | head -1 || true)"

tauri="$root/apps/desktop/node_modules/.bin/tauri"
for name in mine other; do
    "$tauri" signer generate --ci -p essai -w "$work/$name" >/dev/null 2>&1
done
head -c 300000 /dev/urandom >"$work/Relay.app.tar.gz"
TAURI_SIGNING_PRIVATE_KEY="$(cat "$work/mine")" TAURI_SIGNING_PRIVATE_KEY_PASSWORD=essai \
    "$tauri" signer sign --app-version 0.2.0 "$work/Relay.app.tar.gz" >/dev/null 2>&1
check "clé publique donnée à Tauri pour signer" "true $(cat "$work/mine.pub")" "$(
    RELAY_UPDATE_PUBKEY="$(cat "$work/mine.pub")" scripts/updater-config.sh | node -p "
        const { bundle, plugins } = JSON.parse(fs.readFileSync(0));
        bundle.createUpdaterArtifacts + ' ' + plugins.updater.pubkey")"
check "clé publique absente" "RELAY_UPDATE_PUBKEY est vide ou illisible." \
    "$(RELAY_UPDATE_PUBKEY= scripts/updater-config.sh 2>&1 || true)"
manifest() { # clé publique, options
    local key="$1"; shift
    RELAY_UPDATE_PUBKEY="$(cat "$work/$key.pub")" node scripts/update-manifest.mjs --version 0.2.0 \
        --archive "$work/Relay.app.tar.gz" --url https://example.com/r.tar.gz --out "$work/latest.json" "$@" 2>&1 || true
}
check "archive signée" "$work/latest.json : version 0.2.0, signature vérifiée" "$(manifest mine --arch universal)"
check "manifeste pour les deux architectures" "darwin-aarch64,darwin-x86_64" \
    "$(node -p "Object.keys(JSON.parse(fs.readFileSync('$work/latest.json')).platforms).join()")"
check "adresse non chiffrée" "L'app n'accepte que des adresses https." "$(manifest mine --url http://example.com/r)"
check "autre version que celle signée" "L'archive n'a pas été signée pour la version 0.3.0. L'app la refuserait." \
    "$(manifest mine --version 0.3.0)"
check "autre clé" "L'archive est signée par une autre clé que celle inscrite dans l'app." "$(manifest other)"
printf x >>"$work/Relay.app.tar.gz"
check "archive modifiée" "Signature invalide : l'archive a changé depuis sa signature." "$(manifest mine)"
exit $failures
