#!/usr/bin/env bash
# Applique les réglages de sécurité à de vrais systèmes jetables, avec leurs vrais SSH, ufw et fail2ban.
# Demande Docker et des conteneurs privilégiés : fait pour une machine jetable, comme celles de GitHub
# Actions. Usage : scripts/test-security.sh debian:12 ubuntu:24.04
set -euo pipefail
cd "$(dirname "$0")/.."
script=$(cat crates/relay-agent/src/security/apply.sh)
work=$(mktemp -d)
container=relay-securite
trap 'docker rm -f $container > /dev/null 2>&1 || true; rm -rf "$work"' EXIT
ssh-keygen -q -t ed25519 -N '' -f "$work/key"
ssh-keygen -q -t ed25519 -N '' -f "$work/stranger"

fail() {
  echo "ÉCHEC : $1" >&2
  docker exec $container sh -c 'cat /run/relay-secure/state /run/relay-secure/notes; ufw status verbose; fail2ban-client status sshd; systemctl status fail2ban --no-pager -n 0; ls -l /etc/systemd/system/*.wants /etc/rc?.d/*fail2ban; journalctl -n 90 --no-pager | grep -v systemd-logind' >&2 || true
  [ ! -e "$work/output" ] || cat "$work/output" >&2
  exit 1
}
expect() { if [ "$2" = "$3" ]; then echo "  ok : $1"; else fail "$1 : attendu « $2 », obtenu « $3 »"; fi; }
inside() { docker exec $container "$@"; }
options=(-o StrictHostKeyChecking=no -o UserKnownHostsFile=/dev/null -o LogLevel=ERROR -o ConnectTimeout=5 -o BatchMode=yes)
connect() { ssh "${options[@]}" -o IdentitiesOnly=yes -i "$work/key" "camille@$address" "$@"; }
# Ce que le serveur annonce à un inconnu.
methods() {
  ssh -v -o StrictHostKeyChecking=no -o UserKnownHostsFile=/dev/null -o ConnectTimeout=5 -o BatchMode=yes \
    -o PreferredAuthentications=none "camille@$address" true 2>&1 |
    sed -n 's/.*Authentications that can continue: //p' | head -1 | tr -d '\r' || true
}
answers() { if timeout 3 bash -c "exec 3<>/dev/tcp/$address/$1" 2> /dev/null; then echo oui; else echo non; fi; }
state() { inside sed -n 's/^state=//p' /run/relay-secure/state 2> /dev/null || true; }
wait_for() {
  for _ in $(seq "$2"); do [ "$(state)" != "$1" ] || return 0; sleep 1; done
  fail "état « $1 » jamais atteint, resté à « $(state) »"
}

start() {
  docker rm -f $container > /dev/null 2>&1 || true
  docker run -d --name $container --privileged --cgroupns=host --tmpfs /run --tmpfs /run/lock \
    -v /sys/fs/cgroup:/sys/fs/cgroup:rw "relay-essai:$tag" > /dev/null
  address=$(docker inspect -f '{{range .NetworkSettings.Networks}}{{.IPAddress}}{{end}}' $container)
  for _ in $(seq 40); do connect true 2> /dev/null && break; sleep 1; done
  connect true || fail "le serveur d'essai ne démarre pas"
  serve
}

# Un site et une base de données, visibles de tous.
serve() {
  for port in 80 5432; do
    inside systemd-run --quiet --unit="essai-$port" python3 -m http.server "$port" --directory /srv
  done
  sleep 1
}

# Lance le script comme le fait l'agent. Les réponses attendues au clavier suivent les arguments.
apply() {
  docker exec -e RELAY_UNDO_DELAY="$1" -i $container /bin/sh -c "$script" relay-secure camille jeton \
    /home/camille/confirme "$2" 80/tcp <<< "o" > "$work/output" 2>&1 &
}

# Envoyé au script et à ce qu'il a lancé, comme le fait un terminal.
signal() { inside sh -c "kill -$1 -\$(cat /var/lib/relay-secure/group)" || true; }
# En marche, puis lancé au démarrage du serveur.
bans_state() { echo "$(inside systemctl is-active fail2ban || true) $(inside systemctl is-enabled fail2ban || true)"; }
# Rien ne reste des réglages ni de quoi les annuler.
as_before() {
  expect "mot de passe de nouveau accepté" oui "$(case $(methods) in *password*) echo oui ;; *) echo non ;; esac)"
  expect "base de données de nouveau ouverte" oui "$(answers 5432)"
  expect "pare-feu arrêté" "Status: inactive" "$(inside ufw status | head -1)"
  expect "fail2ban arrêté, comme avant" "inactive disabled" "$(bans_state)"
  expect "réglage de fail2ban retiré" non "$(inside sh -c '[ -e /etc/fail2ban/jail.d/relay.local ] && echo oui || echo non')"
  clean
}
clean() {
  expect "minuteur arrêté" inactive "$(inside systemctl is-active relay-secure-undo.timer || true)"
  expect "aucun reste" "" "$(inside sh -c 'ls -d /var/lib/relay-secure /etc/systemd/system/relay-secure* /etc/systemd/system/*/relay-secure* 2> /dev/null' || true)"
}

for image in "$@"; do
  echo "== $image"
  tag=${image//[:\/]/-}
  docker build -q -t "relay-essai:$tag" -f - "$work" > /dev/null <<IMAGE
FROM $image
RUN apt-get update && DEBIAN_FRONTEND=noninteractive apt-get install -y systemd systemd-sysv dbus openssh-server sudo python3 iproute2 procps
RUN useradd -m -s /bin/bash camille && useradd -m -s /bin/bash sans-cle && echo 'camille:motdepasse' | chpasswd && echo 'sans-cle:motdepasse' | chpasswd
RUN sed -i 's/^#*PasswordAuthentication.*/PasswordAuthentication yes/' /etc/ssh/sshd_config && systemctl enable ssh
COPY key.pub /home/camille/.ssh/authorized_keys
RUN chown -R camille: /home/camille/.ssh && chmod 700 /home/camille/.ssh
CMD ["/sbin/init"]
IMAGE

  echo "- réglages gardés"
  start
  expect "mot de passe accepté avant" oui "$(case $(methods) in *password*) echo oui ;; *) echo non ;; esac)"
  expect "base de données ouverte avant" oui "$(answers 5432)"
  apply 180 ssh,firewall,bans,updates
  wait_for confirm 300
  grep -q 'sans-cle' "$work/output" || fail "le compte sans clé n'est pas signalé"
  connect 'touch ~/confirme' || fail "la nouvelle connexion est refusée"
  wait_for 'done' 10
  expect "clé seulement" publickey "$(methods)"
  expect "connexion par clé" ok "$(connect echo ok)"
  expect "site resté ouvert" oui "$(answers 80)"
  expect "base de données fermée" non "$(answers 5432)"
  expect "pare-feu actif" "Status: active" "$(inside ufw status | head -1)"
  expect "mises à jour" 1 "$(inside apt-config dump APT::Periodic::Unattended-Upgrade | cut -d'"' -f2)"
  expect "aucune note" "" "$(inside cat /run/relay-secure/notes 2> /dev/null || true)"
  clean
  # Un second passage laisse le pare-feu en place et ne coupe rien.
  inside rm -f /home/camille/confirme
  apply 180 ssh,firewall,bans
  sleep 2; wait_for confirm 60
  connect 'touch ~/confirme'; wait_for 'done' 10
  expect "second passage" firewall_kept "$(inside cat /run/relay-secure/notes)"
  expect "connexion par clé" ok "$(connect echo ok)"
  # Relay sonde le serveur à chaque visite : cela ne doit pas le faire bannir.
  for _ in 1 2 3 4 5 6 7 8; do methods > /dev/null; done
  sleep 3
  expect "sondes sans conséquence" ok "$(connect echo ok 2>&1 || true)"
  # Un inconnu qui essaie des noms est banni.
  for _ in 1 2 3 4 5 6 7 8; do
    # Une connexion coupée par le bannissement attendrait longtemps.
    timeout 8 ssh "${options[@]}" -o IdentitiesOnly=yes -i "$work/stranger" "intrus@$address" true 2> /dev/null || true
  done
  sleep 5
  expect "inconnu banni" non "$(answers 22)"
  inside fail2ban-client unban "$(inside fail2ban-client get sshd banip | tr -d ' \n')" > /dev/null
  expect "levée du bannissement" ok "$(connect echo ok)"

  echo "- commandes données dans la documentation"
  inside ufw allow 5432/tcp > /dev/null
  expect "port ouvert à la main" oui "$(answers 5432)"
  inside ufw delete allow 5432/tcp > /dev/null
  inside ufw disable > /dev/null
  expect "pare-feu arrêté à la main" oui "$(answers 5432)"
  inside sh -c 'rm /etc/fail2ban/jail.d/relay.local && systemctl restart fail2ban'
  inside sh -c 'rm /etc/ssh/sshd_config.d/00-relay.conf && systemctl reload ssh'
  sleep 1
  expect "mot de passe rétabli à la main" oui "$(case $(methods) in *password*) echo oui ;; *) echo non ;; esac)"

  echo "- aucune confirmation : tout revient"
  start
  apply 20 ssh,firewall,bans
  wait_for confirm 300
  expect "clé seulement, provisoirement" publickey "$(methods)"
  wait_for undone 40
  as_before

  # Docker ferme le relais du trafic : ufw ne doit pas le rouvrir, ni en marche ni en s'arrêtant.
  inside iptables -P FORWARD DROP
  echo "- terminal fermé en route : tout revient aussitôt"
  apply 180 ssh,firewall
  sleep 2; wait_for confirm 60
  expect "relais fermé pendant" "-P FORWARD DROP" "$(inside iptables -S FORWARD | head -1)"
  signal HUP; wait_for undone 15
  as_before
  expect "relais fermé après" "-P FORWARD DROP" "$(inside iptables -S FORWARD | head -1)"

  echo "- Ctrl+C répété pendant l'annulation"
  apply 180 ssh,firewall,bans
  sleep 2; wait_for confirm 60
  signal INT; sleep 0.3; signal INT; sleep 0.2; signal HUP
  wait_for undone 30
  as_before

  echo "- deux passages à la fois : le second s'arrête, le premier garde son filet"
  apply 15 ssh,firewall
  sleep 1
  second=$(docker exec -i $container /bin/sh -c "$script" relay-secure camille autre /home/camille/autre ssh '' <<< "o" 2>&1 || true)
  case $second in *"déjà en cours"*) echo "  ok : second passage refusé" ;; *) fail "second passage : $second" ;; esac
  wait_for undone 60
  as_before

  echo "- délai atteint en plein changement"
  apply 1 ssh,firewall,bans
  sleep 2; wait_for undone 60
  sleep 3
  as_before

  echo "- serveur redémarré pendant l'attente"
  apply 180 ssh,firewall,bans
  sleep 2; wait_for confirm 60
  # Coupé net, comme depuis le panneau d'un hébergeur.
  docker kill $container > /dev/null; docker start $container > /dev/null
  address=$(docker inspect -f '{{range .NetworkSettings.Networks}}{{.IPAddress}}{{end}}' $container)
  for _ in $(seq 40); do connect true 2> /dev/null && break; sleep 1; done
  serve; sleep 1
  expect "annulation au démarrage" undone "$(state)"
  as_before

  echo "- SSH sur un autre port, donné par ListenAddress"
  inside sh -c 'echo "ListenAddress 0.0.0.0:2222" > /etc/ssh/sshd_config.d/10-port.conf; systemctl daemon-reload
    if systemctl is-active --quiet ssh.socket; then systemctl restart ssh.socket; fi; systemctl restart ssh'
  options+=(-o Port=2222); sleep 1
  connect true || fail "le serveur d'essai n'écoute pas sur 2222"
  apply 180 ssh,firewall,bans
  sleep 2; wait_for confirm 60
  connect 'touch ~/confirme' || fail "le port 2222 est fermé"
  wait_for 'done' 10
  expect "connexion par clé" ok "$(connect echo ok)"
  expect "pare-feu actif" "Status: active" "$(inside ufw status | head -1)"
  expect "bannissement sur ce port" oui "$(inside grep -q '^port = .*2222' /etc/fail2ban/jail.d/relay.local && echo oui || echo non)"
  clean
  unset 'options[-1]' 'options[-1]'

  echo "- refus au clavier : rien ne change"
  start
  docker exec -i $container /bin/sh -c "$script" relay-secure camille jeton /home/camille/confirme ssh '' <<< "n" > "$work/output" 2>&1 || true
  expect "annulé" cancelled "$(state)"
  expect "aucun fichier" non "$(inside sh -c '[ -e /etc/ssh/sshd_config.d/00-relay.conf ] && echo oui || echo non')"
  clean
done
echo "Tout est conforme."
