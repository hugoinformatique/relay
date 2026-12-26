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
| `~/.local/state/relay/` | sessions, demandes à la suite (`queue.json`), tâches programmées (`routines.json`), demandes enregistrées (`prompts.json`), tickets confiés (`issues.json`), états à restaurer (`points/`), relevés de consommation, sockets |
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

## Tâches programmées et demandes enregistrées

`/v1/routines` crée, change et supprime les tâches ; `POST /v1/routines/{id}/run` en lance une tout de suite. L'agent
relit l'heure chaque seconde, sans cron, et note un passage avant de le lancer : il part au plus une fois. S'il s'arrête
pendant le lancement, le passage est noté en échec au lieu d'être relancé. La demande passe par les demandes à la suite.
`/v1/prompts` garde les demandes enregistrées. Limites : 50 tâches, 20 passages gardés par tâche, 200 demandes, noms de
80 caractères.

## Conversations passées

`GET /v1/search?q=` cherche dans les journaux de Claude Code et de Codex de tous les comptes. `POST /v1/conversations/open`
rend la session ouverte sur une conversation, ou la reprend. `GET /v1/digest?day=&timezone=` rassemble une journée. Aucun
index n'est gardé : les journaux sont relus à chaque fois, et rien ne part vers une IA. La recherche s'arrête après
3 secondes ou 30 résultats (100 au plus sur demande) et le signale par `partial`. Une nouvelle recherche du même appareil
arrête la précédente. L'agent accepte dès deux caractères ; l'app en demande trois.

## États à restaurer

Avant une demande, l'agent écrit les fichiers du projet dans les objets du dépôt et les retient par
`refs/relay/points/<session>/<état>`. Le texte de la demande (200 caractères au plus) et la liste des chemins à ne pas
toucher restent dans `points/`. Routes : `GET /v1/sessions/{id}/points`, `…/points/{état}`, `POST …/restore`. Les limites
sont dans [l'app](app.md#revenir-en-arrière). Les états trop vieux ou sans session sont retirés toutes les heures.
`relay-agent uninstall` laisse les références dans vos dépôts.

## Tickets GitHub

`GET /v1/issues`, `GET /v1/projects/{id}/issues/{number}` et `POST …/start` passent par `gh`, dont le jeton n'est pas lu.
Le texte du ticket est confié entre deux lignes marquées d'une valeur tirée au hasard, et les `@chemin` sont désarmés.
Voir [les limites](app.md#tickets).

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
