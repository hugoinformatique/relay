# Réglages de sécurité choisis dans Relay, à lancer en administrateur sur Debian ou Ubuntu.
#
# Ce qui touche à SSH ou au pare-feu est annulé tout seul au bout de trois minutes, ou au redémarrage du
# serveur, sauf si Relay a réussi entre-temps à ouvrir une nouvelle connexion. Une erreur ne peut donc pas
# vous enfermer dehors.
#
# Arguments : utilisateur, jeton, fichier de confirmation, réglages, ports à laisser ouverts.
set -u
umask 022
user=$1 token=$2 confirmation=$3 measures=$4 keep=$5
root=${RELAY_SYSTEM:-} # Vide, sauf dans les essais de Relay.
etc=$root/etc
work=$root/run/relay-secure     # L'état, que Relay lit.
kept=$root/var/lib/relay-secure # De quoi revenir en arrière, même après un redémarrage.
unit=relay-secure-undo
delay=${RELAY_UNDO_DELAY:-180}
export LC_ALL=C DEBIAN_FRONTEND=noninteractive

wants() { case ",$measures," in *",$1,"*) return 0 ;; *) return 1 ;; esac; }
say() { printf '\n\033[1m%s\033[0m\n' "$1"; }

if [ -z "$root" ] && [ "$(id -u)" != 0 ]; then
  say "Ces réglages demandent les droits d'administrateur."
  exit 1
fi
# Un seul passage à la fois, installation des paquets comprise.
mkdir -p "$root/run" "$root/var/lib" || exit 1
exec 9> "$root/run/relay-secure.lock"
# Hors du terminal : ignorer Ctrl+C ne suffit pas, systemctl lance des programmes qui y réagissent de nouveau.
undo_now() { setsid -w sh "$kept/undo.sh" now > /dev/null 2>&1; }
busy() { ! flock -n 9 || systemctl is-active --quiet $unit.timer || systemctl is-active --quiet $unit.service; }
tries=0
# Un passage tout juste annulé met un instant à rendre la main.
while busy; do
  tries=$((tries + 1))
  if [ $tries -ge 6 ]; then
    say "Un réglage est déjà en cours. Attendez trois minutes, puis réessayez."
    exit 1
  fi
  sleep 1
done
if [ -e "$kept/undo.sh" ]; then
  say "Le passage précédent s'est interrompu : retour aux réglages d'avant."
  undo_now
fi
rm -rf "$work" "$kept"
mkdir "$work" && mkdir -m 700 "$kept" || exit 1

# Partagé avec le retour arrière, qui s'exécute à part.
{
  printf "etc='%s' work='%s' kept='%s' token='%s' unit='%s'\n" "$etc" "$work" "$kept" "$token" "$unit"
  cat <<'COMMON'
state() { mkdir -p "$work" && printf 'token=%s\nstate=%s\n' "$token" "$1" > "$work/state.new" && mv "$work/state.new" "$work/state"; }
note() { printf '%s\n' "$1" >> "$work/notes"; }
let_in() { echo "Autorisé : $*"; ufw allow "$@" > /dev/null; }
reload_ssh() {
  for name in ssh sshd; do
    if systemctl is-active --quiet "$name.service"; then systemctl reload "$name.service"; fi
  done
}
# Copie d'un fichier avant de le changer, puis retour à cette copie, ou à son absence. Sans trace de ce
# qu'il était, un fichier n'est jamais touché.
keep_copy() {
  mkdir -p "$kept/before$1"
  if [ -e "$1" ]; then
    cp -p "$1" "$kept/before$1/new" && mv "$kept/before$1/new" "$kept/before$1/copy"
  else
    : > "$kept/before$1/absent"
  fi
}
put_back() {
  if [ -e "$kept/before$1/copy" ]; then
    cp -p "$kept/before$1/copy" "$1"
  elif [ -e "$kept/before$1/absent" ]; then
    rm -f "$1"
  fi
}
# Noté sur le disque avant le changement : un serveur éteint d'un coup saura quoi annuler.
changing() { : > "$kept/did-$1" && sync; }
# Au démarrage, retirer le lien suffit, sans recharger systemd pendant qu'il lance le reste.
disable_unit() {
  if [ "$1" = boot ]; then rm -f "$etc/systemd/system/"*".wants/$2"; else systemctl disable --now "$2"; fi
}
# Tout est décidé : plus rien à annuler, maintenant ou au prochain démarrage.
forget() {
  disable_unit "$1" $unit-boot.service
  rm -f "$boot_file"
  rm -rf "$kept"
}
firewall_back() {
  if [ "$1" != boot ]; then ufw --force disable; fi
  for file in $firewall_files; do put_back "$file"; done
  if [ "$1" != boot ]; then
    # ufw laisse tout relayer en s'arrêtant, ce que Docker avait fermé.
    if [ "$(cat "$kept/forward4")" = DROP ]; then iptables -P FORWARD DROP; fi
    if [ "$(cat "$kept/forward6")" = DROP ]; then ip6tables -P FORWARD DROP; fi
  fi
}
bans_back() {
  put_back "$ban_file"
  [ "$1" = boot ] || fail2ban-client unban --all
  if [ ! -e "$kept/had-bans" ]; then
    disable_unit "$1" fail2ban.service
    # Son lancement est déjà prévu pour ce démarrage-ci.
    if [ "$1" = boot ]; then timeout 5 systemctl --no-block stop fail2ban.service; fi
  elif [ "$1" != boot ]; then
    systemctl restart fail2ban
  fi
}
forward_policy() { "$1" -S FORWARD 2>/dev/null | awk '$1 == "-P" { print $3 }'; }
ssh_file=$etc/ssh/sshd_config.d/00-relay.conf
ban_file=$etc/fail2ban/jail.d/relay.local
boot_file=$etc/systemd/system/$unit-boot.service
firewall_files="$etc/default/ufw $etc/ufw/ufw.conf $etc/ufw/user.rules $etc/ufw/user6.rules"
COMMON
} > "$kept/common.sh"
. "$kept/common.sh"

# Arguments : « timer » quand le délai est passé, « boot » au démarrage du serveur, sinon « now ».
cat > "$kept/undo.sh" <<'UNDO'
. "${0%/*}/common.sh"
trap '' INT HUP TERM
main() {
  exec 8> "$kept/lock"
  if [ "$1" = timer ] && grep -q '^state=applying' "$work/state"; then
    # Le délai s'achève en plein changement : l'arrêter avant de l'annuler, sans quoi il continuerait après.
    # Une annulation demandée au clavier est peut-être déjà en cours, d'où l'attente.
    flock -w 10 8
    if [ -e "$kept/group" ]; then kill -KILL "-$(cat "$kept/group")"; fi
  fi
  flock 8
  # Une seule décision, garder ou annuler. Une annulation interrompue se reprend.
  [ -e "$kept/undo.sh" ] || exit 0
  ln -sn undo "$kept/decided" || [ "$(readlink "$kept/decided")" = undo ] || exit 0
  # Au démarrage, les services liront les fichiers remis : les attendre ici bloquerait tout.
  if [ -e "$kept/did-ssh" ]; then
    put_back "$ssh_file"
    [ "$1" = boot ] || reload_ssh
  fi
  if [ -e "$kept/did-firewall" ]; then firewall_back "$1"; fi
  if [ -e "$kept/did-bans" ]; then bans_back "$1"; fi
  state undone
  forget "$1"
  [ "$1" = boot ] || systemctl stop $unit.timer
}
main "$1"
UNDO

state applying
# Un second Ctrl+C, ou la fermeture du terminal, n'interrompt pas l'annulation.
trap 'trap "" INT HUP TERM; undo_now; exit 130' INT HUP TERM

# --- Avant tout changement : qui perdrait son accès ?

sshd_settings() { sshd -T -C "user=$user,host=localhost,addr=127.0.0.1" 2>/dev/null; }
ssh_value() { sshd_settings | awk -v name="$1" '$1 == name { print $2 }'; }

if wants ssh; then
  mkdir -p "$root/run/sshd"
  without_key=
  while IFS=: read -r name _ _ _ _ home shell; do
    case $shell in */nologin | */false | */sync | "") continue ;; esac
    [ "$(passwd -S "$name" 2>/dev/null | awk '{ print $2 }')" = P ] || continue
    [ -s "$root$home/.ssh/authorized_keys" ] || without_key="$without_key $name"
  done < "$etc/passwd"
  if [ -n "$without_key" ]; then
    say "Comptes sans clé, qui ne pourront plus se connecter en SSH :$without_key"
    printf 'Continuer ? [o/N] '
    read -r answer || answer=
    case $answer in
      o | O | oui | y | Y) ;;
      *) say "Rien n'a été changé."; forget now; state cancelled; exit 1 ;;
    esac
  fi
fi

# --- Paquets

# Un pare-feu déjà réglé, par Relay ou non, reste tel quel.
firewall_present() {
  ufw status 2>/dev/null | grep -q '^Status: active' && return 0
  systemctl is-active --quiet firewalld.service && return 0
  # Ni les règles de Tailscale, de fail2ban ou des machines virtuelles, ni celles laissées par ufw arrêté.
  { iptables -S INPUT; ip6tables -S INPUT; } 2>/dev/null |
    grep -v -e '^-P INPUT ACCEPT' -e '-j ts-input' -e '-j f2b-' -e '-j LIBVIRT_INP' -e '-j ufw' |
    grep -q . && return 0
  nft list ruleset 2>/dev/null | awk '
    /^table / { ours = $3 == "f2b-table" }
    /^[ \t]*chain / { input = 0 }
    /hook input/ { input = 1 }
    input && !ours && /policy drop|[ \t](drop|reject)/ { found = 1 }
    END { exit !found }'
}
# Un bannissement déjà réglé reste tel quel, même arrêté.
bans_present() {
  systemctl is-active --quiet crowdsec.service && return 0
  systemctl is-active --quiet sshguard.service && return 0
  for file in "$etc/fail2ban/jail.local" "$etc"/fail2ban/jail.d/*; do
    case $file in */relay.local | */defaults-debian.conf) continue ;; esac
    grep -qs '^\[sshd\]' "$file" && return 0
  done
  return 1
}

if wants firewall && firewall_present; then note firewall_kept; firewall=no; else firewall=yes; fi
if wants bans && bans_present; then note bans_kept; bans=no; else bans=yes; fi
# L'installer le démarre : noter avant s'il tournait.
if systemctl is-active --quiet fail2ban.service; then : > "$kept/had-bans"; fi

packages=
need() { dpkg -s "$1" 2>/dev/null | grep -q '^Status: install ok installed' || packages="$packages $1"; }
if wants firewall && [ $firewall = yes ]; then need ufw; fi
if wants bans && [ $bans = yes ]; then need fail2ban; need python3-systemd; fi
if wants updates; then need unattended-upgrades; fi
if [ -n "$packages" ]; then
  say "Installation :$packages"
  # Un serveur neuf installe parfois déjà ses mises à jour : attendre son tour.
  apt-get -o DPkg::Lock::Timeout=300 update || echo "Une source de paquets ne répond pas. Suite avec les autres."
  # Ne jamais rien retirer.
  # shellcheck disable=SC2086
  if ! apt-get -o DPkg::Lock::Timeout=300 install -y --no-remove $packages; then
    say "L'installation a échoué. Rien n'a été changé dans vos réglages."
    note packages; forget now; state failed; exit 1
  fi
fi

# --- Mises à jour de sécurité : sans effet sur les connexions

if wants updates; then
  say "Mises à jour de sécurité automatiques"
  # Lu après les vôtres, qui restent en place.
  cat > "$etc/apt/apt.conf.d/60relay-upgrades" <<'UPDATES'
APT::Periodic::Update-Package-Lists "1";
APT::Periodic::Unattended-Upgrade "1";
UPDATES
  systemctl enable --now apt-daily.timer apt-daily-upgrade.timer
fi

# --- À partir d'ici, tout s'annule seul

# Groupe de ce script et des commandes qu'il lance, pour tout arrêter d'un coup.
read -r _ _ _ _ group _ < /proc/$$/stat
echo "$group" > "$kept/group"
for file in "$ssh_file" "$ban_file" $firewall_files; do keep_copy "$file"; done
mkdir -p "$etc/systemd/system"
cat > "$boot_file" <<BOOT
[Unit]
Description=Relay : retour aux réglages d'avant, faute de confirmation
DefaultDependencies=no
After=local-fs.target
Before=network-pre.target ufw.service ssh.service sshd.service ssh.socket fail2ban.service

[Service]
Type=oneshot
TimeoutStartSec=30
ExecStart=/bin/sh $kept/undo.sh boot

[Install]
WantedBy=multi-user.target
BOOT
if ! systemctl enable $unit-boot.service || ! systemd-run --quiet --collect --unit=$unit --on-active="$delay" \
  --timer-property=AccuracySec=1s /bin/sh "$kept/undo.sh" timer; then
  say "Impossible de prévoir un retour arrière. SSH et le pare-feu n'ont pas été touchés."
  note no_undo; forget now; state failed; exit 1
fi

# Ports de SSH : ceux de sa configuration, ceux où il écoute vraiment, et ceux que systemd écoute pour lui.
set_ports() { sshd_settings | awk '$1 == "listenaddress" { n = split($2, part, ":"); print part[n] }' | sort -un; }
heard_ports() { ss -Hltnp 2>/dev/null | awk '/"sshd"/ { n = split($4, part, ":"); print part[n] }' | sort -un; }
ssh_socket() { systemctl is-active --quiet ssh.socket; }
ssh_ports=$({
  set_ports
  heard_ports
  if ssh_socket; then systemctl show ssh.socket --property=Listen | grep -o ':[0-9]* ' | tr -d ': '; fi
} | sort -un)
ssh_ports=${ssh_ports:-22}

if wants ssh; then
  say "Connexion par clé seulement"
  methods=$(ssh_value authenticationmethods)
  heard=$(heard_ports)
  if [ "${methods:-any}" != any ]; then
    # Double authentification ou autre règle voulue : ne pas la casser.
    echo "Ce serveur a déjà ses propres règles de connexion : laissées telles quelles."
    note ssh_kept
  elif ! grep -Eiq '^[[:space:]]*Include[[:space:]]+(/etc/ssh/)?sshd_config\.d/' "$etc/ssh/sshd_config"; then
    echo "La configuration de SSH ne lit pas /etc/ssh/sshd_config.d : laissée telle quelle."
    note ssh_kept
  elif [ -n "$heard" ] && ! ssh_socket && [ "$heard" != "$(set_ports)" ]; then
    # Le recharger le déplacerait vers un port que vous n'utilisez pas encore.
    echo "SSH n'écoute pas sur le port de sa configuration : laissé tel quel."
    note ssh_kept
  else
    changing ssh
    {
      echo "# Écrit par Relay. Supprimez ce fichier, puis rechargez SSH, pour revenir en arrière."
      echo "PasswordAuthentication no"
      echo "KbdInteractiveAuthentication no"
      # Ne jamais rouvrir à root ce qui lui est déjà fermé.
      if [ "$(ssh_value permitrootlogin)" = yes ]; then echo "PermitRootLogin prohibit-password"; fi
    } > "$ssh_file"
    if sshd -t && [ "$(ssh_value passwordauthentication)" = no ] &&
      [ "$(ssh_value kbdinteractiveauthentication)" != yes ]; then
      reload_ssh
      cat "$ssh_file"
    else
      echo "SSH n'accepte pas ces réglages : ils sont retirés."
      put_back "$ssh_file"
      note ssh_refused
    fi
  fi
fi

if wants firewall && [ $firewall = yes ]; then
  say "Pare-feu"
  forward_policy iptables > "$kept/forward4"
  forward_policy ip6tables > "$kept/forward6"
  changing firewall
  if [ -s "$root/proc/net/if_inet6" ]; then
    sed -i '/^IPV6=/d' "$etc/default/ufw"
    echo "IPV6=yes" >> "$etc/default/ufw"
  fi
  ufw default deny incoming > /dev/null
  ufw default allow outgoing > /dev/null
  # Un serveur qui relaie déjà le trafic (VPN, conteneurs) continue de le faire. Docker gère le sien.
  if [ "$(cat "$root/proc/sys/net/ipv4/ip_forward" 2>/dev/null)" = 1 ] && [ "$(cat "$kept/forward4")" != DROP ]; then
    ufw default allow routed > /dev/null
  fi
  for port in $ssh_ports; do
    echo "SSH reste ouvert : $port/tcp"
    ufw prepend allow "$port/tcp" > /dev/null || ufw allow "$port/tcp" > /dev/null
  done
  # Vos réseaux privés, et les conteneurs et machines virtuelles de ce serveur, joignent encore ses services.
  for interface in "$root"/sys/class/net/*; do
    interface=${interface##*/}
    case $interface in
      tailscale0) let_in in on "$interface"; let_in 41641/udp ;;
      wg[0-9]*)
        let_in in on "$interface"
        # Son entrée depuis Internet, sauf 51820 : l'app l'affiche, et vous avez choisi.
        port=$(wg show "$interface" listen-port 2>/dev/null)
        case $port in "" | 0 | 51820 | *[!0-9]*) ;; *) let_in "$port/udp" ;; esac ;;
      docker0 | lxdbr* | lxcbr* | virbr*) let_in in on "$interface" ;;
      br-????????????) let_in in on "$interface" ;;
    esac
  done
  for port in $(printf %s "$keep" | tr , ' '); do let_in "$port"; done
  if ! ufw --force enable; then
    echo "Le pare-feu n'a pas démarré : il est retiré."
    firewall_back now
    note firewall_refused
  fi
fi

if wants bans && [ $bans = yes ]; then
  say "Bannissement des adresses qui insistent"
  changing bans
  {
    echo "# Écrit par Relay."
    echo "[sshd]"
    echo "enabled = true"
    echo "backend = systemd"
    echo "port = $(echo "$ssh_ports" | paste -sd, -)"
    echo "maxretry = 5"
    echo "findtime = 10m"
    echo "bantime = 1h"
    echo "bantime.increment = true"
    echo "ignoreip = 127.0.0.1/8 ::1 100.64.0.0/10 fd7a:115c:a1e0::/48"
    if ! command -v iptables > /dev/null; then echo "banaction = nftables-multiport"; fi
  } > "$ban_file"
  systemctl enable fail2ban
  systemctl restart fail2ban
  tries=0
  until fail2ban-client status sshd; do
    tries=$((tries + 1))
    if [ $tries -ge 15 ]; then
      echo "fail2ban n'a pas démarré : son réglage est retiré."
      bans_back now
      note bans_refused
      break
    fi
    sleep 1
  done
  # Il relit les dix dernières minutes en démarrant : vos propres erreurs de saisie ne comptent pas.
  fail2ban-client unban --all > /dev/null
fi

# --- La preuve : une nouvelle connexion

say "Vérification : Relay ouvre une nouvelle connexion"
state confirm
while [ -e "$kept/undo.sh" ]; do
  if [ -e "$confirmation" ] && ln -sn keep "$kept/decided" 2>/dev/null; then
    systemctl stop $unit.timer
    forget now
    state 'done'
    say "Connexion vérifiée. Les réglages sont en place."
    exit 0
  fi
  sleep 1
done
say "Aucune nouvelle connexion n'a abouti. Les réglages d'avant sont revenus."
exit 1
