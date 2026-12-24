#!/bin/sh
# Ajoute au home jetable du VPS simulé deux banques de skills, à la place de GitHub. Les noms et les
# dossiers sont ceux du catalogue ; tout le contenu est inventé. Lancé avec HOME sur ce dossier.
set -eu
case "$HOME" in /tmp/*|*/demo-home*) ;; *) echo "home inattendu : $HOME" >&2; exit 1 ;; esac
work="$HOME/.banques/travail"

skill() { # dossier, description, reste de l'en-tête
  mkdir -p "$work/$1"
  printf -- '---\nname: %s\ndescription: %s\n%s---\n\n# %s\n\nContenu de démonstration.\n' \
    "$(basename "$1")" "$2" "${3:-}" "$(basename "$1")" > "$work/$1/SKILL.md"
}

publish() { # auteur/dépôt
  git -C "$work" init -q -b main
  git -C "$work" add -A
  git -C "$work" -c user.name=demo -c user.email=demo@example.com commit -qm "Démonstration"
  mkdir -p "$HOME/.banques/$(dirname "$1")"
  git clone -q --bare "$work" "$HOME/.banques/$1.git"
  git -C "$HOME/.banques/$1.git" config uploadpack.allowFilter true
  git -C "$HOME/.banques/$1.git" config uploadpack.allowAnySHA1InWant true
  rm -rf "$work"
}

mkdir -p "$work"
printf 'Apache License\nVersion 2.0, January 2004\n' > "$work/LICENSE"
skill skills/frontend-design "Demonstration skill. Create distinctive interfaces with a clear point of view, real content and careful typography."
skill skills/theme-factory "Demonstration skill. Apply a consistent theme to slides, documents and pages."
skill skills/webapp-testing "Demonstration skill. Drive a real browser to check a local web application." 'allowed-tools: Bash(python3 *)
'
mkdir -p "$work/skills/webapp-testing/scripts"
printf '#!/usr/bin/env python3\nprint("demonstration")\n' > "$work/skills/webapp-testing/scripts/serveur.py"
for name in algorithmic-art brand-guidelines canvas-design docx internal-comms mcp-builder pdf pptx skill-creator xlsx; do
  skill "skills/$name" "Demonstration skill for $name."
done
publish anthropics/skills

mkdir -p "$work"
skill devis "Demonstration skill. Rédige un devis clair à partir d'une demande de client."
publish acme/skills
