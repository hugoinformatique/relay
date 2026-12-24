#!/bin/sh
# Change le VPS simulé en serveur tout juste loué : ni curl, ni Git, et un compte membre de `sudo`. Le faux
# `sudo` demande un mot de passe et ajoute ce que la vraie commande aurait installé.
set -eu
case "$HOME" in /tmp/*|*/demo-home*) ;; *) echo "home inattendu : $HOME" >&2; exit 1 ;; esac
mkdir -p "$HOME/.systeme" "$HOME/.outils"
ln -s /usr/bin/* "$HOME/.systeme/" 2>/dev/null || true
rm -f "$HOME/.systeme/curl" "$HOME/.systeme/git" "$HOME/.systeme/sudo"

cat > "$HOME/.outils/id" <<'FAUX'
#!/bin/sh
case "$*" in
  -nG) echo "demo sudo" ;;
  -un) echo demo ;;
  *) exec /usr/bin/id "$@" ;;
esac
FAUX

cat > "$HOME/.outils/sudo" <<'FAUX'
#!/bin/sh
# Oublier le mot de passe ne demande rien.
if [ "$*" = -k ]; then rm -f "$HOME/.outils/ouvert"; exit 0; fi
if [ ! -e "$HOME/.outils/ouvert" ]; then
  stty -echo; printf '[sudo] Mot de passe de demo : '; read -r password; stty echo; echo
  [ "$password" = secret ] || { echo "sudo : mot de passe incorrect"; exit 1; }
  touch "$HOME/.outils/ouvert"
fi
echo "$*" >> "$HOME/.outils/sudo.txt"
case "$*" in
  "apt-get install"*)
    for program in curl git; do
      case " $* " in *" $program "*) ln -sf "/usr/bin/$program" "$HOME/.systeme/$program" ;; esac
    done
    echo "Paquets installés" ;;
esac
FAUX
chmod +x "$HOME/.outils/id" "$HOME/.outils/sudo"
# Un shell de connexion repart du PATH de la machine : le vrai `sudo` ne doit jamais être appelé.
echo 'PATH="$HOME/.outils:$HOME/.systeme"' > "$HOME/.profile"
