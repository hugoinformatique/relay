#!/usr/bin/env bash
# Réglages de Tauri pour produire l'archive de mise à jour. Il lit la clé publique ici, et non dans l'app :
# laissée vide comme dans tauri.conf.json, elle arrête la compilation juste avant la signature.
set -euo pipefail
[[ "${RELAY_UPDATE_PUBKEY:-}" =~ ^[A-Za-z0-9+/]+=*$ ]] || { echo "RELAY_UPDATE_PUBKEY est vide ou illisible." >&2; exit 1; }
printf '{"bundle":{"createUpdaterArtifacts":true},"plugins":{"updater":{"pubkey":"%s"}}}\n' "$RELAY_UPDATE_PUBKEY"
