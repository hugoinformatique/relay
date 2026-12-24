#!/usr/bin/env bash
# Version commune de l'app et de l'agent.
#   scripts/version.sh          l'affiche, échoue si les fichiers ne sont pas d'accord
#   scripts/version.sh 0.2.0    la change partout
set -euo pipefail
cd "$(dirname "$0")/.."
desktop=apps/desktop

current() { sed -n 's/^ *"\{0,1\}version"\{0,1\} *[:=] *"\([^"]*\)".*/\1/p' "$1" | head -1; }

if [ $# -gt 0 ]; then
    [[ "$1" =~ ^[0-9]+\.[0-9]+\.[0-9]+$ ]] || { echo "Version attendue : 1.2.3" >&2; exit 1; }
    before="$(current Cargo.toml)"
    for file in Cargo.toml $desktop/src-tauri/Cargo.toml $desktop/src-tauri/tauri.conf.json; do
        # Première occurrence seulement : les suivantes sont des dépendances.
        perl -0pi -e "s/(\"?version\"? *[:=] *\")\Q$before\E\"/\${1}$1\"/" "$file"
    done
    (cd $desktop && npm version "$1" --no-git-tag-version --allow-same-version >/dev/null)
    if [ -d .toolchain ]; then . scripts/env.sh; fi
    cargo update --quiet --offline --workspace
    (cd $desktop/src-tauri && cargo update --quiet --offline --workspace)
fi

version="$(current Cargo.toml)"
for file in $desktop/package.json $desktop/src-tauri/Cargo.toml $desktop/src-tauri/tauri.conf.json; do
    [ "$(current "$file")" = "$version" ] || { echo "$file : $(current "$file"), attendu $version" >&2; exit 1; }
done
echo "$version"
