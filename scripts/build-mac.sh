#!/bin/bash
# Compile Relay sur un Mac et produit l'app et son image disque.
#
#   ./scripts/build-mac.sh          compile, puis montre le résultat dans le Finder
#   ./scripts/build-mac.sh --check  vérifie seulement que le Mac a ce qu'il faut
#
# Sans certificat Apple (APPLE_SIGNING_IDENTITY), l'app reçoit une signature locale : elle s'ouvre
# sur le Mac qui l'a compilée, pas ailleurs.
#
# Variables facultatives :
#   RELAY_TARGET                aarch64-apple-darwin, x86_64-apple-darwin ou universal-apple-darwin ;
#                               par défaut, le processeur de ce Mac
#   RELAY_UPDATE_URL            adresse https de latest.json, inscrite dans l'app
#   RELAY_UPDATE_PUBKEY         clé publique qui vérifie les mises à jour, inscrite dans l'app
#   TAURI_SIGNING_PRIVATE_KEY   clé privée : produit aussi l'archive de mise à jour et latest.json
#   RELAY_DOWNLOAD_URL          dossier https où l'archive sera déposée, avec la clé privée
set -euo pipefail
cd "$(dirname "$0")/.."
root="$PWD"

missing=0
need() { printf '  à installer : %s\n    %s\n' "$1" "$2"; missing=1; }

[ "$(uname -s)" = Darwin ] || { echo "Ce script se lance sur un Mac."; exit 1; }
[ "$(sw_vers -productVersion | cut -d. -f1)" -ge 13 ] || { echo "macOS 13 ou plus récent est nécessaire."; exit 1; }

# Rust installé par rustup n'est pas toujours dans le PATH d'un terminal déjà ouvert.
[ -f "$HOME/.cargo/env" ] && . "$HOME/.cargo/env"

xcode-select -p >/dev/null 2>&1 || need "les outils de développement Apple" "xcode-select --install"
command -v rustup >/dev/null 2>&1 || need "Rust" "curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh"
if ! command -v node >/dev/null 2>&1 || [ "$(node -p 'process.versions.node.split(".")[0]')" -lt 22 ]; then
  need "Node.js 22 ou plus récent" "https://nodejs.org/fr/download"
fi
for arch in x86_64 aarch64; do
  [ -f "dist/agent/$arch" ] || need "l'agent Linux $arch (dist/agent/$arch)" "à compiler sous Linux : scripts/build-agent.sh"
done
[ "$missing" = 0 ] || { echo "Installez ces éléments, puis relancez la commande."; exit 1; }
[ "${1:-}" = --check ] && { echo "Tout est prêt."; exit 0; }

# Version de Rust fixée par rust-toolchain.toml.
rustup show active-toolchain >/dev/null 2>&1 || rustup toolchain install
target="${RELAY_TARGET:-$(rustc -vV | sed -n 's/^host: //p')}"
bundles=app,dmg
options=()
if [ -n "${TAURI_SIGNING_PRIVATE_KEY:-}" ]; then
  for name in RELAY_UPDATE_URL RELAY_UPDATE_PUBKEY RELAY_DOWNLOAD_URL; do
    [ -n "${!name:-}" ] || { echo "Clé de mise à jour présente, mais $name est vide."; exit 1; }
  done
  config="$(scripts/updater-config.sh)"
  options=(--config "$config")
elif [ -n "${RELAY_UPDATE_URL:-}" ] && [ -z "${RELAY_UPDATE_PUBKEY:-}" ]; then
  echo "RELAY_UPDATE_URL est renseignée sans RELAY_UPDATE_PUBKEY : l'app refuserait toute mise à jour."
  exit 1
fi
if [ "$target" = universal-apple-darwin ]; then
  rustup target add aarch64-apple-darwin x86_64-apple-darwin
else
  rustup target add "$target"
fi

cd apps/desktop
npm ci --no-audit --no-fund
export APPLE_SIGNING_IDENTITY="${APPLE_SIGNING_IDENTITY:--}"
# bash 3.2, livré avec macOS, refuse un tableau vide avec set -u.
npx tauri build --bundles "$bundles" --target "$target" ${options[@]+"${options[@]}"}

out="$PWD/src-tauri/target/$target/release/bundle"
if [ -n "${TAURI_SIGNING_PRIVATE_KEY:-}" ]; then
  version="$("$root/scripts/version.sh")"
  node "$root/scripts/update-manifest.mjs" --archive "$out/macos/Relay.app.tar.gz" --version "$version" \
    --url "${RELAY_DOWNLOAD_URL%/}/Relay_$version.app.tar.gz" --arch "${target%%-*}" --out "$out/macos/latest.json" \
    --notes "$(node "$root/scripts/notes.mjs" manifest "$version")"
  cp "$out/macos/Relay.app.tar.gz" "$out/macos/Relay_$version.app.tar.gz"
fi
echo
echo "App    : $out/macos/Relay.app"
echo "Image  : $(ls "$out"/dmg/*.dmg)"
[ -n "${CI:-}" ] || open -R "$out/macos/Relay.app"
