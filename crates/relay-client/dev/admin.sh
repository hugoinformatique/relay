#!/bin/sh
# Change le VPS simulé en Debian administrable : un compte membre de `sudo` (mot de passe `secret`) et de
# faux outils système qui n'écrivent que dans `~/.machine`. Rien ne touche à la vraie machine.
set -eu
case "$HOME" in /tmp/*|*/demo-home*) ;; *) echo "home inattendu : $HOME" >&2; exit 1 ;; esac
machine=$HOME/.machine
tools=$HOME/.outils
mkdir -p "$tools" "$machine/run/systemd/system" "$machine/etc/ssh/sshd_config.d" "$machine/etc/default" \
  "$machine/etc/ufw" "$machine/etc/systemd/system" "$machine/etc/apt/apt.conf.d" "$machine/etc/fail2ban/jail.d" "$machine/proc/net" \
  "$machine/units"

echo 'Include /etc/ssh/sshd_config.d/*.conf' > "$machine/etc/ssh/sshd_config"
echo 'ENABLED=no' > "$machine/etc/ufw/ufw.conf"
echo 'DEFAULT_INPUT_POLICY="ACCEPT"' > "$machine/etc/default/ufw"
echo '# aucune règle' > "$machine/etc/ufw/user.rules"
printf 'root:x:0:0:root:/root:/bin/bash\ndemo:x:1000:1000::/home/demo:/bin/bash\n' > "$machine/etc/passwd"
# SSH, un site, une base de données et un VPN, ouverts à tous.
line() { echo "   $1: 00000000:$2 00000000:0000 $3 00000000:00000000 00:00000000 00000000     0        0 $1 1 0 100 0 0 10 0"; }
{ line 1 0016 0A; line 2 0050 0A; line 3 01BB 0A; line 4 1538 0A; } > "$machine/proc/net/tcp"
line 5 CA6C 07 > "$machine/proc/net/udp"

fake() { printf '#!/bin/sh\nmachine=$HOME/.machine\n' > "$tools/$1"; cat >> "$tools/$1"; chmod +x "$tools/$1"; }
fake id <<'FAUX'
case "$*" in
  -nG) echo "demo sudo" ;;
  -un) echo demo ;;
  *) exec /usr/bin/id "$@" ;;
esac
FAUX
fake sudo <<'FAUX'
if [ ! -e "$HOME/.outils/ouvert" ]; then
  stty -echo; printf '[sudo] Mot de passe de demo : '; read -r password; stty echo; echo
  [ "$password" = secret ] || { echo "sudo : mot de passe incorrect"; exit 1; }
  touch "$HOME/.outils/ouvert"
fi
# Délai avant le retour arrière, raccourci par certains essais.
if [ -e "$machine/delai" ]; then RELAY_UNDO_DELAY=$(cat "$machine/delai"); export RELAY_UNDO_DELAY; fi
[ "$1" = -k ] && shift
exec "$@"
FAUX
fake apt-get <<'FAUX'
case "$*" in
  *install*)
    sleep "${RELAY_DEMO_PAUSE:-0}"
    case "$*" in *unattended-upgrades*) printf '#!/bin/sh\n' > "$HOME/.outils/unattended-upgrade"; chmod +x "$HOME/.outils/unattended-upgrade" ;; esac
    echo "Paquets installés" ;;
  *) echo "Listes à jour" ;;
esac
FAUX
fake dpkg <<'FAUX'
exit 1
FAUX
fake apt-config <<'FAUX'
cat "$machine/etc/apt/apt.conf.d/"* 2>/dev/null | grep Unattended-Upgrade
FAUX
fake ufw <<'FAUX'
case "$*" in
  status) grep -q ENABLED=yes "$machine/etc/ufw/ufw.conf" && echo "Status: active" || echo "Status: inactive" ;;
  "--force enable") echo ENABLED=yes > "$machine/etc/ufw/ufw.conf"; echo "Firewall is active and enabled on system startup" ;;
  "default deny incoming") echo "$*" >> "$machine/etc/ufw/user.rules"; echo 'DEFAULT_INPUT_POLICY="DROP"' > "$machine/etc/default/ufw" ;;
  "--force disable") echo ENABLED=no > "$machine/etc/ufw/ufw.conf"; echo "Firewall stopped" ;;
  *) echo "$*" >> "$machine/etc/ufw/user.rules"; echo "Rule added" ;;
esac
FAUX
fake systemctl <<'FAUX'
case "$1 ${2:-}" in
  "is-active --quiet") [ -e "$machine/units/$3" ] ;;
  "is-active "*) shift; for unit; do [ -e "$machine/units/$unit" ] && echo active || echo inactive; done; exit 3 ;;
  "restart fail2ban") if [ -e "$machine/etc/fail2ban/jail.d/relay.local" ]; then touch "$machine/units/fail2ban.service"; else rm -f "$machine/units/fail2ban.service"; fi ;;
  "enable --now") shift 2; for unit; do touch "$machine/units/$unit"; done ;;
  "disable --now") rm -f "$machine/units/$3" ;;
  "stop relay-secure-undo.timer") rm -f "$machine/units/relay-secure-undo.timer" ;;
  # L'agent tourne ici sans systemd.
  "--user"*) exit 1 ;;
esac
FAUX
fake systemd-run <<'FAUX'
for word; do case $word in --on-active=*) delay=${word#*=} ;; esac; done
for word; do case $word in */undo.sh) undo=$word ;; esac; done
touch "$machine/units/relay-secure-undo.timer"
(sleep "$delay"; [ -e "$machine/units/relay-secure-undo.timer" ] && sh "$undo" timer; rm -f "$machine/units/relay-secure-undo.timer") > /dev/null 2>&1 9>&- &
FAUX
fake sshd <<'FAUX'
[ "$1" = -T ] || exit 0
password=yes
cat "$machine/etc/ssh/sshd_config.d/"* 2>/dev/null | grep -q '^PasswordAuthentication no' && password=no
printf 'listenaddress 0.0.0.0:22\npermitrootlogin yes\nauthenticationmethods any\npasswordauthentication %s\nkbdinteractiveauthentication %s\n' $password $password
FAUX
# Le vrai `ss` verrait le `sshd` qu'un autre test lance en même temps, sur un autre port.
fake ss <<'FAUX'
echo 'LISTEN 0 128 0.0.0.0:22 0.0.0.0:* users:(("sshd",pid=1,fd=3))'
FAUX
fake passwd <<'FAUX'
echo "$2 L"
FAUX
fake fail2ban-client <<'FAUX'
echo "Status for the jail: sshd"
FAUX
for name in iptables ip6tables nft; do echo 'exit 0' | fake $name; done
# Un shell de connexion repart du PATH de la machine : les vrais outils ne doivent jamais être appelés.
echo 'PATH="$HOME/.outils:/usr/local/bin:/usr/bin:/bin"' > "$HOME/.profile"
