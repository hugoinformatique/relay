# Limites sans root

[English version](#limits-without-root)

L'agent s'installe et tourne sans root. Ce document liste ce que l'absence de droits empêche ou réduit.
Mesuré sur un serveur de test (Debian 13, tmux 3.5a) le 22/12/2026, sauf mention « à prouver ».

| Fonction | Raison | Alternative sans root | Impact pour l'utilisateur |
|---|---|---|---|
| Démarrer avec le VPS | un service système demande root | service `systemd --user` et `loginctl enable-linger`, si `polkitd` est installé et l'autorise | aucun quand il est accordé, sinon ligne suivante |
| Rester actif après la déconnexion, si le linger est refusé | sans `polkitd`, absent des Debian minimales, seul un administrateur peut l'accorder (constaté sur Debian 13) | l'agent tourne tant qu'une connexion existe ; il redémarre à la suivante | terminaux perdus à la déconnexion. L'app montre la commande `sudo loginctl enable-linger <utilisateur>` et ouvre un terminal pour la lancer |
| Service permanent sans systemd | pas de gestionnaire de services accessible | processus détaché et ligne `@reboot` dans la crontab de l'utilisateur | pas de relance automatique si l'agent s'arrête : l'app le relance à la connexion (avertissement `no_systemd`) |
| Démarrage avec le VPS sans systemd ni crontab | aucun mécanisme disponible | l'app relance l'agent à la connexion | terminaux interrompus jusqu'à l'ouverture de l'app (avertissement `no_restart_after_reboot`) |
| Installer tmux | `apt` demande root | tmux 3.8a statique embarqué dans l'agent, préféré à celui du système (raison dans `ARCHITECTURE.md`) | aucun |
| Installer Git ou curl | `apt` demande root | la même commande `sudo` les installe (apt, dnf, yum, zypper, pacman ou apk) | sans Git, écran Projets vide ; sans curl, Claude Code et Codex ne s'installent pas |
| Mettre à jour un Claude Code ou un Codex installé par root | dossier non modifiable : `claude update` et `codex update` échouent | version à jour posée dans le home, prioritaire dans Relay | deux copies sur le VPS. L'ancienne est signalée, jamais supprimée |
| Installer Tailscale | service réseau et interface TUN | `tailscaled` en mode *userspace* (à prouver, jalon 2), sinon tunnel SSH | connexion par tunnel SSH, un peu plus lente à établir |
| Protéger un terminal des autres programmes de l'utilisateur | même utilisateur, mêmes droits | aucune | un programme malveillant lancé par l'utilisateur peut lire ses terminaux, comme sans Relay |
| Limiter la mémoire d'un programme trop gourmand | réglages système | l'unité des terminaux continue quand un de ses programmes est tué (`OOMPolicy=continue`) | si la mémoire manque, un programme devrait être arrêté sans emporter les autres terminaux (à prouver) |

## Limites qui ne viennent pas des droits

- Un redémarrage du VPS arrête tous les programmes. Relay rouvre le terminal et reprend la conversation
  Claude Code ou Codex, pas un calcul en cours.
- Un membre du groupe `docker` a l'équivalent de root. Relay et ses tests ne s'en servent pas.

---

# Limits without root

The agent installs and runs without root. This document lists what the lack of privileges prevents or
reduces. Measured on a test server (Debian 13, tmux 3.5a) on 2026-12-22, unless marked "to be proven".

| Feature | Reason | Alternative without root | Impact on the user |
|---|---|---|---|
| Start with the VPS | a system service needs root | `systemd --user` service and `loginctl enable-linger`, when `polkitd` is installed and allows it | none when granted, otherwise next row |
| Keep running after logout, if lingering is refused | without `polkitd`, missing from minimal Debian systems, only an administrator can grant it (seen on Debian 13) | the agent runs while a login exists and restarts with the next one | terminals lost at logout. The app shows the command `sudo loginctl enable-linger <user>` and opens a terminal to run it |
| Permanent service without systemd | no service manager available | detached process and an `@reboot` line in the user's crontab | no automatic restart if the agent stops: the app starts it again when connecting (warning `no_systemd`) |
| Start with the VPS without systemd or crontab | no mechanism available | the app starts the agent when connecting | terminals interrupted until the app is opened (warning `no_restart_after_reboot`) |
| Install tmux | `apt` needs root | static tmux 3.8a embedded in the agent, preferred over the system one (reason in `ARCHITECTURE.md`) | none |
| Install Git or curl | `apt` needs root | the same `sudo` command installs them (apt, dnf, yum, zypper, pacman or apk) | without Git, Projects screen empty; without curl, Claude Code and Codex cannot be installed |
| Update a Claude Code or Codex installed by root | folder not writable: `claude update` and `codex update` fail | up-to-date version placed in the home, preferred by Relay | two copies on the VPS. The old one is reported, never removed |
| Install Tailscale | network service and TUN interface | `tailscaled` in userspace mode (to be proven, milestone 2), otherwise SSH tunnel | connection through an SSH tunnel, slightly slower to establish |
| Protect a terminal from the user's other programs | same user, same privileges | none | a malicious program started by the user can read their terminals, as it could without Relay |
| Limit a memory-hungry program | system settings | the terminals unit keeps running when one of its programs is killed (`OOMPolicy=continue`) | under memory pressure one program should be stopped without taking the other terminals down (to be proven) |

## Limits unrelated to privileges

- Restarting the VPS stops every program. Relay reopens the terminal and resumes the Claude Code or Codex
  conversation, not a running computation.
- Membership of the `docker` group is equivalent to root. Relay and its tests do not use it.
