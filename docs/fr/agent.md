# L'agent

[English](../en/agent.md) · [Index](README.md) · [Architecture](../../ARCHITECTURE.md) · [Limites sans root](../../ROOT-LIMITS.md)

Un seul binaire Linux statique, tmux compris. Il tourne sous l'utilisateur, sans root, et n'écrit que
dans son home.

## Compiler

Outillage dans `.toolchain/`, à charger avec `. scripts/env.sh`.

```bash
scripts/build-tmux.sh      # dist/tmux/{x86_64,aarch64}, une seule fois
scripts/build-agent.sh     # dist/agent/{x86_64,aarch64}
```

## Commandes

| Commande | Effet |
|---|---|
| `relay-agent install --plan` | affiche ce qui serait fait, sans rien faire |
| `relay-agent install --device "Mon Mac"` | installe, démarre et affiche un jeton en JSON |
| `relay-agent status` | état de l'agent en cours |
| `relay-agent pair` | affiche un QR code et un lien à usage unique pour [relier un iPhone](iphone.md) |
| `relay-agent uninstall` | retire tout, refuse si des terminaux sont ouverts (`--force` pour les fermer) ; `--keep-keys` laisse les clés SSH de Relay |
| `relay-agent openapi` | description de l'API |

Le jeton n'est affiché qu'une fois : seule son empreinte est conservée. Relancer `install` est sans
danger, les terminaux restent ouverts et un nouvel appareil est autorisé.

## Fichiers

| Chemin | Contenu |
|---|---|
| `~/.local/bin/relay-agent` | lien vers la version active |
| `~/.local/share/relay/` | versions installées, tmux embarqué |
| `~/.local/state/relay/` | sessions, demandes à la suite (`queue.json`), relevés de consommation, sockets |
| `~/.config/relay/` | `config.json`, certificat, empreintes des jetons, service de dictée et sa clé (`voice.json`) |
| `~/.config/systemd/user/relay-{agent,tmux}.service` | les deux services |

Réglages de `config.json`, tous facultatifs : `port` (7410), `tailscale` (`true`), `roots` (dossiers de
projets, choisis aussi dans l'app), `accounts`, `auto_update` (`false`), `trust_folders` (`false`, approuver
les dossiers sans demander). Redémarrer l'agent après une modification à la main.

## Autres outils IA

Ils s'installent dans le home, sans root. Ceux que npm distribue utilisent un Node.js à part, dans `~/.local/share/relay-tools`, avec un lanceur dans `~/.local/bin`. `relay-agent uninstall` laisse ce dossier en place. Le fonctionnement des mises à jour est décrit dans [l'app](app.md#mettre-à-jour-les-outils).

## API

Contrat : [`api/openapi.json`](../../api/openapi.json). Le flux des terminaux est décrit dans
`crates/relay-protocol/src/stream.rs`. Sur le VPS, la socket locale évite le jeton :

```bash
curl --unix-socket ~/.local/state/relay/agent.sock http://relay/v1/health
```

## Apps en développement

`GET /v1/ports` liste les ports ouverts par l'utilisateur de l'agent depuis un projet ou un de ses worktrees. L'agent les lit dans `/proc`, puis demande une fois l'accueil (`GET /`) pour savoir si le port répond en HTTP et montre une page. L'app Mac ouvre ensuite ce port par SSH.

`GET /v1/ports/{port}/stream` ouvre une connexion TCP vers une de ces apps, portée par un WebSocket : l'iPhone s'en sert
pour montrer la page. Chaque message binaire est un morceau du flux. Un port que `/v1/ports` ne liste pas répond
`app_not_found` : ni une base de données, ni un service du serveur ne passe par là.

## Protection du serveur

`GET /v1/security` décrit ce qui protège le serveur, sans droits d'administrateur : une valeur `null` veut dire
que l'agent ne peut pas le savoir. `POST /v1/security` ouvre un terminal où `sudo` lance le script
[`apply.sh`](../../crates/relay-agent/src/security/apply.sh), le même que renvoie le champ `script`. L'agent, lui, ne
devient jamais administrateur. `scripts/test-security.sh` applique ce script à de vrais Debian et Ubuntu jetables.

## Changer le compte d'une session

`POST /v1/sessions/{id}/account` ferme l'outil, recopie la conversation dans le dossier du compte choisi, puis rouvre la session. En cas d'échec, elle est rouverte sur son ancien compte. Les fichiers de connexion ne sont ni lus ni copiés. `~/.local/state/relay/moves.json` retient chaque passage, pour compter les jetons sur le bon compte.

## Bibliothèque de skills

L'API `/v1/library` installe des skills depuis des dépôts GitHub publics, après aperçu. Git doit être
installé. Les skills vont dans `skills/` de chaque compte Claude et dans `~/.agents/skills` pour Codex.
Les copies des dépôts sont dans `~/.local/state/relay/library/`. Une compilation de développement lit
`RELAY_SKILLS_BASE` pour remplacer `https://github.com` (démonstration, tests).

## Dépanner

| Symptôme | À faire |
|---|---|
| L'agent ne répond pas | `systemctl --user status relay-agent`, puis `journalctl --user -u relay-agent -n 50` |
| Journal sans systemd | `~/.local/state/relay/agent.log` |
| Pas d'adresse Tailscale dans `listening` | `tailscale ip` doit répondre ; l'agent vérifie toutes les 15 s |
| Plus de détails | `systemctl --user edit relay-agent`, puis `Environment=RELAY_LOG=debug` |
| Terminaux perdus à la déconnexion | voir le linger dans [ROOT-LIMITS.md](../../ROOT-LIMITS.md) |
