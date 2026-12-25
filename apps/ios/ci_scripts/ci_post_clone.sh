#!/bin/sh
# Lancé par Xcode Cloud après le clonage, jamais ailleurs : une machine jetable, sans personne pour répondre.
set -eu
[ -n "${CI_XCODE_CLOUD:-}" ] || { echo "Ce script ne sert qu'à Xcode Cloud." >&2; exit 1; }
cd "$(dirname "$0")"

# L'équipe Apple n'est pas dans le dépôt : elle vient du compte qui lance la compilation.
printf 'DEVELOPMENT_TEAM = %s\n' "$CI_TEAM_ID" > ../Config/Local.xcconfig

# SwiftTerm génère un fichier avec un petit programme, que Xcode fait approuver d'un clic. Sa version est figée dans
# Package.resolved. La faute de frappe dans le nom du réglage est d'Apple.
defaults write com.apple.dt.Xcode IDESkipPackagePluginFingerprintValidatation -bool YES
