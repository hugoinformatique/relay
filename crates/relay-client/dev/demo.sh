#!/bin/sh
# Remplit le home jetable du VPS simulé : projets Git et faux outils IA. Données inventées, réservées au
# développement et aux captures. Lancé avec HOME pointant sur ce dossier.
set -eu
case "$HOME" in /tmp/*|*/demo-home*) ;; *) echo "home inattendu : $HOME" >&2; exit 1 ;; esac
export GIT_AUTHOR_NAME="Camille" GIT_AUTHOR_EMAIL="camille@example.com"
export GIT_COMMITTER_NAME="$GIT_AUTHOR_NAME" GIT_COMMITTER_EMAIL="$GIT_AUTHOR_EMAIL"

dated() { # heures, puis la commande git
  date="$(($(date +%s) - $1 * 3600 - 4200)) +0100"; shift
  GIT_AUTHOR_DATE="$date" GIT_COMMITTER_DATE="$date" git "$@"
}
commit() { # dossier, heures, sujet
  git -C "$1" add -A
  dated "$2" -C "$1" commit -qm "$3"
}

mkdir -p "$HOME/projets"
p="$HOME/projets/atelier-velo"
git init -qb main "$p"
mkdir -p "$p/src/pages" "$p/src/components"
echo '# Atelier vélo' > "$p/README.md"; commit "$p" 216 "Premier commit"
printf 'export const heures = ["9h", "18h"];\n' > "$p/src/horaires.ts"; commit "$p" 144 "Ajouter les horaires d'ouverture"
# Une branche revenue dans main, une ouverte ailleurs par un agent, et celle du dossier.
git -C "$p" switch -qc photos-atelier
echo '<img alt="L’atelier">' > "$p/src/components/Photos.astro"; commit "$p" 120 "Photos de l'atelier"
git -C "$p" switch -q main
mkdir -p "$p/src/components" # Git retire un dossier devenu vide.
echo '<form></form>' > "$p/src/components/Reservation.astro"; commit "$p" 96 "Formulaire de réservation d'une révision"
dated 80 -C "$p" merge -q --no-ff -m "Fusion des photos de l'atelier" photos-atelier
git -C "$p" branch -qd photos-atelier
w="$HOME/copies/entretien-hiver"
git -C "$p" worktree add -q -b entretien-hiver "$w"
mkdir -p "$w/src/pages"
echo '<h1>Entretien d’hiver</h1>' > "$w/src/pages/hiver.astro"; commit "$w" 30 "Page de l'entretien d'hiver"
echo 'export const rappel = 14;' > "$w/src/rappel.ts"; commit "$w" 2 "Rappel avant les premières gelées"
echo '<h1>Tarifs</h1>' > "$p/src/pages/tarifs.astro"; commit "$p" 24 "Page des tarifs"
git -C "$p" switch -qc reservation-en-ligne
echo '<select></select>' > "$p/src/components/Velo.astro"; commit "$p" 6 "Choix du vélo à réviser"
printf 'export const heures = ["8h30", "18h"];\nexport const samedi = ["9h", "12h"];\n' > "$p/src/horaires.ts"
git -C "$p" add src/horaires.ts
echo '<form method="post"></form>' > "$p/src/components/Reservation.astro"
echo 'export const creneaux = [];' > "$p/src/creneaux.ts"
git -C "$p" remote add origin https://github.com/exemple/atelier-velo.git

p="$HOME/projets/facturation"
git init -qb main "$p"
echo 'fn main() {}' > "$p/main.rs"; commit "$p" 480 "Squelette du service"
echo 'fn total() {}' > "$p/total.rs"; commit "$p" 288 "Calculer le total d'une facture"

p="$HOME/projets/notes"
git init -qb main "$p"
echo 'Idées' > "$p/idees.md"; commit "$p" 1080 "Premières notes"

mkdir -p "$HOME/.local/bin"
# Faux Claude Code : fichier à part, qui joue aussi le mode chat.
cp "$(dirname "$0")/claude.js" "$HOME/.local/bin/claude"
cat > "$HOME/.local/bin/codex" <<'FAUX'
#!/bin/bash
case "${1:-}" in
  --version) echo "codex-cli 0.150.0"; exit ;;
  login) [ "${2:-}" = status ] && { echo "Not logged in" >&2; exit 1; } ;;
esac
echo "Faux Codex pour la démonstration"; exec bash --norc
FAUX
# Faux gh : pull requests inventées, sans compte ni réseau.
cp "$(dirname "$0")/gh.js" "$HOME/.local/bin/gh"
chmod +x "$HOME/.local/bin/claude" "$HOME/.local/bin/codex" "$HOME/.local/bin/gh"
