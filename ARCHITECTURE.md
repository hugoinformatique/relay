# Relay : architecture V1

Avancement : [PLAN.md](PLAN.md).
Les faits marqués **constaté** ont été relevés les 22 et 23/12/2026 sur le serveur de test, une machine
Debian 13 avec tmux 3.5a et un utilisateur sans root. Ceux marqués
**à prouver** sont des hypothèses, chacune rattachée au jalon qui doit la confirmer (section 11).

## 1. Vue d'ensemble

```
Mac                                              VPS (utilisateur standard, sans root)
┌───────────────────────────────┐                ┌────────────────────────────────────┐
│ Relay.app                     │                │ relay-agent (service systemd user) │
│                               │  HTTPS + WSS   │   API /v1                          │
│ Interface React  ── IPC ──┐   │  Tailscale     │   ├─ sessions ── tmux (à part)     │
│ xterm.js                  │   │ ─────────────► │   ├─ projets ─── git               │
│                    relay-client│  ou tunnel SSH │   ├─ outils ──── claude, codex     │
│                     (Rust) ───┘                │   ├─ conso, MCP, skills, consignes │
│ Trousseau : clé SSH, jeton    │                │   └─ santé, appareils, mise à jour │
└───────────────────────────────┘                └────────────────────────────────────┘
```

Trois principes :

1. **Le travail vit dans tmux, pas dans l'agent.** L'agent peut redémarrer, se mettre à jour ou
   planter sans fermer une session.
2. **L'interface web ne voit aucun secret.** Jeton, clé SSH et connexions réseau restent dans le
   cœur Rust de l'app. L'interface ne reçoit que des données d'affichage.
3. **Une valeur inconnue s'affiche « indisponible ».** Jamais d'estimation présentée comme un fait.

## 2. Organisation du dépôt

```
crates/
  relay-protocol/   types de l'API (serde), génération d'openapi.json
  relay-agent/      le binaire Linux
  relay-client/     SSH, onboarding, client API, terminaux ; aucune dépendance à Tauri
apps/desktop/
  src/              interface React + TypeScript (Vite)
  src-tauri/        coque Tauri mince : fenêtres, Trousseau, updater, passage vers relay-client
apps/ios/           app iPhone en SwiftUI
  RelayKit/         cœur Swift sans interface : modèles générés, liaison, règles ; testé sous Linux
  App/  Island/  Notice/  Shared/   l'app, ses activités et widgets, ses notifications, ce qu'ils partagent
  Watch/            app Apple Watch ; CarPlay est dans App/CarPlay, inactif par défaut
scripts/            compilation, versions, signature des mises à jour
.github/workflows/  contrôles et production du .dmg
docs/fr  docs/en    documentation utilisateur et développeur
```

`relay-client` est séparé de Tauri pour une raison concrète : la coque Tauri ne se compile que
sur Mac. Tout ce qui porte de la logique vit dans des crates testables sous Linux.

`openapi.json` est la source unique du contrat : les types TypeScript et les modèles Swift en sont générés.

## 3. Agent

### 3.1 Choix techniques

- Rust, `axum` et `rustls`, un binaire statique musl pour x86_64 et un pour aarch64. Aucune
  dépendance à la glibc du VPS.
- Les deux binaires (11,4 et 9,5 Mo, tmux compris) sont embarqués dans l'app, qui choisit selon
  `uname -m`. Le VPS n'a donc rien à télécharger pour installer Relay.
- Pas de base de données : fichiers JSON écrits de façon atomique. Le volume ne justifie pas plus.

### 3.2 Fichiers sur le VPS

```
~/.local/bin/relay-agent                    lien vers la version active
~/.local/share/relay/versions/<empreinte>/  binaires (active et précédente)
~/.local/share/relay/bin/tmux               tmux 3.8a statique, embarqué dans l'agent
~/.local/state/relay/                       sessions connues, relevés de conso, journaux
~/.local/state/relay/routines.json          tâches programmées ; prompts.json : demandes ; issues.json : tickets confiés
~/.local/state/relay/points/                états à restaurer : ce que Git ne porte pas
~/.local/state/relay/library/               banques de skills (dépôts Git nus) ; registre library.json à côté
~/.config/relay/                            réglages, certificat TLS, empreintes des jetons, service de dictée (0600)
~/.config/systemd/user/relay-*.service      deux unités
~/.local/share/relay-tools/                 Node et outils npm du catalogue (3.10), seulement si l'on en installe
```

`relay-agent uninstall` retire ces chemins, les unités et la clé SSH dédiée d'`authorized_keys`.
Il laisse intacts les projets, Claude Code, Codex, `relay-tools` et les réglages de chaque outil. L'app demande avant de
fermer des sessions encore ouvertes.

### 3.3 Sessions de terminal

**Isolation.** Relay utilise son propre serveur tmux (socket
`~/.local/state/relay/tmux.sock`) avec sa propre configuration. Les sessions tmux personnelles et celles d'autres
outils ne sont ni listées ni touchées.

**Survie.** Le serveur tmux tourne dans sa propre unité `relay-tmux.service`, distincte de
`relay-agent.service`. Redémarrer l'agent n'atteint donc pas les sessions.

**Reprise exacte.** L'agent se connecte à tmux en *mode contrôle*, le protocole texte prévu pour
piloter tmux depuis une autre application. Il reçoit la sortie brute de chaque terminal et la
diffuse aux clients. Ce choix, plutôt qu'un simple `tmux attach` dans un pseudo-terminal, donne
le défilement et la sélection natifs dans xterm.js et permet plusieurs appareils sur la même session.

- Chaque octet de sortie a un numéro de séquence. L'agent garde les 4 derniers Mio en mémoire.
- Coupure courte : le client annonce le dernier numéro reçu, l'agent envoie la suite exacte.
- Reprise longue ou nouvel appareil : l'agent envoie un instantané (historique, écran, curseur,
  modes du terminal), puis le direct, sans trou ni doublon.
- L'agent suit lui-même les modes du terminal (écran alternatif, souris, collage encadré) : le
  tmux 3.5a de Debian 13 n'expose pas le collage encadré dans ses variables (**constaté**).
- tmux répond déjà aux questions que les programmes posent au terminal. L'agent les retire du flux :
  sans cela, xterm.js y répondrait une seconde fois et des caractères parasites apparaîtraient.
- L'agent n'envoie que des séquences complètes, jamais un caractère coupé en deux.
- Taille : le dernier appareil actif impose la sienne. Débit : chaque client lit à son rythme dans la
  même mémoire. Trop en retard, il reçoit un nouvel instantané ; la mémoire ne grossit pas.

L'agent utilise le tmux 3.8a statique qu'il embarque, et celui du système (3.2 au minimum) seulement si
le sien ne peut pas s'exécuter. Le serveur tmux 3.5a de Debian 13 plante parfois quand une session se
ferme, et emporte toutes les autres : 3 plantages pour 651 sessions ouvertes puis fermées, sans aucun
code de Relay. Avec 3.8a, aucun pour 1 821 (**constaté** le 22/12/2026).

Un client tmux 3.5a ne sait pas parler à un serveur 3.8a (**constaté**). Quand une mise à jour de
l'agent apporte un autre tmux, l'ancien reste donc en place tant que des sessions en dépendent. Il est
remplacé au premier démarrage de l'agent où il n'y en a plus.

Un tmux arrêté pendant que son lecteur ne lit plus ne se termine jamais : il coupe chaque demande et bloque
toute nouvelle session (**constaté** en 3.4, 3.5a et 3.8a). L'agent le reconnaît à deux refus du même
processus à une seconde d'écart, puis le tue. Ses sessions étaient déjà fermées.

**Limite réelle.** Un redémarrage du VPS ferme les processus, donc les sessions tmux. L'agent garde
leur nom, leur dossier et l'identifiant de conversation. L'app les montre « interrompues » et
propose de les rouvrir avec `claude --resume <id>` ou `codex resume <id>`. L'historique de
conversation revient, pas un programme en cours d'exécution.

### 3.4 Projets et Git

- L'agent appelle le `git` du système, avec `GIT_OPTIONAL_LOCKS=0` pour ne jamais gêner un agent
  IA qui travaille dans le même dépôt.
- Dossiers racines réglables. Par défaut : ceux qui existent parmi `~/projets`,
  `~/projects`, `~/Projects`, `~/repos`, `~/code`, `~/src`, `~/dev`, `~/workspace`. Un dossier
  choisi qui n'existe pas est créé, toujours dans le home. Recherche à profondeur limitée. Les worktrees sont rattachés à leur dépôt.
- Lecture : branche, avance et retard, fichiers modifiés, branches, derniers commits.
- Graphe des branches (`git::graph`) : la branche du dossier, la principale et les six autres les plus
  récentes, avec les parents de chaque commit. L'app calcule les couloirs (`projects/lanes.ts`) : le dossier
  tient le premier, le tronc garde sa couleur, une branche rend son couloir en rejoignant la sienne.
- Apps en développement (`ports`) : écoutes locales de l'utilisateur lues dans `/proc/net/tcp`, reliées au
  processus par le numéro de la prise, puis au projet par son dossier de départ. Une seule question HTTP par
  écoute ; ce qui ne parle pas HTTP n'est jamais montré. Le Mac ouvre ces ports par SSH ; l'iPhone, qui n'a pas SSH, par un
  WebSocket de l'agent (3.17).
- Écriture, limitée à quatre cas : créer un dossier de projet, cloner un dépôt, ajouter ou retirer une copie de travail
  (3.18), enregistrer ce qui vient d'être relu (3.19). Sans les deux premiers, un client au VPS vide arriverait sur un
  dashboard sans rien pouvoir y faire. Pas de push, d'annulation ni de changement de branche depuis l'app : le terminal est
  là pour ça.

### 3.5 Terminaux IA et comptes

| | Claude Code | Codex |
|---|---|---|
| Installation sans root | `curl -fsSL https://claude.ai/install.sh \| bash` (**constaté**) | `curl -fsSL https://chatgpt.com/codex/install.sh \| sh` (**constaté**) |
| Emplacement | `~/.local/bin/claude` | `~/.local/bin/codex` |
| Connexion à distance | `claude auth login` (**à prouver** depuis l'app) | `codex login --device-auth` : lien et code affichés (**constaté**), connexion menée au bout **à prouver** |
| Dossier de compte | `CLAUDE_CONFIG_DIR` | `CODEX_HOME` |

Source de l'adresse Codex : le [README officiel d'OpenAI](https://github.com/openai/codex). Elle
redirige vers `releases.openai.com`. Aucun des deux scripts n'a besoin de Node ni de root.

**Mise à jour : la commande dépend de l'installation.** Essais du 22/12/2026, dans des homes isolés, de
Claude 2.1.350 vers 2.1.356 et de Codex 0.178.0 vers 0.179.0 :

| Installation trouvée | Claude Code | Codex |
|---|---|---|
| Script officiel, dans le home | `claude install` et `claude update` marchent (**constaté**) ; Relay utilise `claude install` | `codex update` (**constaté**) |
| npm, dossier de l'utilisateur | `claude update`, qui passe par npm (**constaté**) | `codex update`, qui passe par npm (**constaté**) |
| npm, dossier de root | `claude update` **échoue**, droits insuffisants ; `claude install` pose une version à jour dans le home (**constaté**) | `codex update` **échoue** ; le script officiel pose une version à jour dans le home (**constaté**) |

Un même serveur peut avoir deux Claude Code : un récent dans `~/.local/bin` et un ancien installé par
root dans `/usr/bin` (**constaté**). Lancé sur ce dernier, `claude update` échoue. Or le `PATH` des
services systemd de l'utilisateur ne contient pas `~/.local/bin` (**constaté**) : sans précaution,
l'agent aurait lancé l'ancien. Conséquences pour l'agent :

- il cherche d'abord dans `~/.local/bin`, puis dans les dossiers npm de l'utilisateur, puis dans le système ;
- il lance toujours la CLI par son chemin complet, et sait si ce chemin est modifiable ;
- il choisit la commande d'après ce chemin et vérifie la version obtenue : un code de retour nul ne suffit pas ;
- il signale une seconde copie, sans la supprimer.

`claude install` respecte le canal `stable` choisi par l'utilisateur (**constaté** : 2.1.350 vers 2.1.352,
alors que `latest` était en 2.1.356). Relay compare donc la version installée à celle du même canal.

**Sessions et mise à jour** (`upkeep.rs`). Remplacer un outil sous une session ouverte peut la casser.
Sans accord, l'agent refuse donc (`sessions_open`). Avec accord, il arrête les terminaux concernés, met à
jour, vérifie la version, puis les rouvre par le chemin habituel, conversation reprise, que la mise à jour
ait réussi ou non.

**Mise à jour automatique**, coupée par défaut. Toutes les 30 minutes, ou dès l'activation, l'agent prend
les outils un par un : une version plus récente existe, aucune session de Relay ne s'en sert, et aucun
processus de l'utilisateur ne porte ce nom, même hors de Relay. Une version tentée ne l'est plus pendant
24 heures. Un outil du catalogue qui n'a ni paquet npm ni commande de mise à jour n'est pas concerné :
rejouer son installation chaque jour serait du gâchis.

**Fin de connexion.** `claude auth status` annonce `loginExpiresAt` (**constaté**, 2.1.357) : l'app prévient
dans les trois derniers jours, comme Claude Code lui-même. Codex n'annonce rien, Relay non plus. Pendant
une reconnexion, l'état du compte est relu toutes les 2 secondes au lieu de 60.

- Claude Code demande 4 Go de RAM selon sa documentation. L'onboarding prévient en dessous.
- Selon la [documentation d'OpenAI](https://learn.chatgpt.com/docs/auth), la connexion par code doit
  d'abord être activée dans les réglages de sécurité ChatGPT. Le guide l'explique avant de lancer la
  commande (**à prouver** sur un compte où elle est désactivée).
- Un **compte** est un couple outil + dossier de configuration. Plusieurs comptes par outil sont
  gérés dès la V1. Relay ne lit ni ne copie
  jamais les fichiers d'identifiants : il demande l'état de connexion aux CLI.

**Changer le compte d'une session** (`App::switch_account`, `handover.rs`). Les deux outils reprennent une
conversation sous un autre dossier de compte dès que son journal s'y trouve, et ils écrivent la suite à la
fin (**constaté** avec Claude Code 2.1.358 et Codex 0.180.0).

1. Refus si la session travaille, attend une réponse, ou si l'autre compte est déconnecté.
2. L'outil est fermé, puis l'agent attend la fin de ses processus : le journal est alors complet.
3. Le journal et ses dossiers sont copiés, le journal en dernier. Une copie déjà présente n'est remplacée
   que si elle est le début exact du journal ; sinon la conversation a divergé et rien n'est écrit.
4. La session est rouverte sous l'autre compte, ou sous l'ancien si une étape a échoué.

Le service de Codex garde une conversation chargée et ignorerait la suite copiée. L'agent la lui fait
décharger avant la copie, en l'archivant puis en la désarchivant : le journal n'en est pas modifié
(**constaté**). Relay ne change jamais de compte de lui-même.

### 3.6 Consommation

| Donnée | Claude Code | Codex |
|---|---|---|
| Jetons par conversation | journaux de session, champ `usage` (**constaté**) | journaux de session, `token_count` (**constaté**) |
| Limites du compte (%) | `rate_limits` transmis à la *statusline*, abonnements Pro, Max et Ultra | `rate_limits` des journaux (**constaté**) |
| Coût | `cost.total_cost_usd`, estimation au tarif public faite par la CLI | indisponible |

- Pour obtenir les limites Claude, les sessions lancées par Relay reçoivent une statusline via
  `claude --settings`, sans modifier les réglages de l'utilisateur. Elle enregistre les chiffres,
  puis affiche la statusline habituelle de l'utilisateur s'il en a une (**constaté**).
- Chaque chiffre porte sa source et son heure de relevé. L'app écrit « relevé il y a 12 min »,
  pas « en direct ».
- Relay lance Claude avec un identifiant de session choisi (`--session-id`), ce qui relie le
  terminal à sa conso avec certitude. Si l'utilisateur tape `claude` à la main et que le lien est
  ambigu, la conso compte pour le compte et reste « indisponible » pour le terminal.
- Ces journaux ne sont pas un format garanti par les éditeurs. Lecture tolérante : un champ absent
  devient « indisponible », jamais zéro.
- Lecture incrémentale obligatoire : ces journaux atteignent vite plusieurs gigaoctets (**constaté**).
- Une conversation passée d'un compte à l'autre existe en deux exemplaires. `state/moves.json` retient chaque
  passage : `usage/moves.rs` attribue chaque partie au compte qui l'a servie, sans rien compter deux fois.
- Limite atteinte : Claude Code l'annonce par le hook `StopFailure` (`rate_limit`), Codex par
  `usageLimitExceeded`. L'agent relit alors les limites, pour dire quand le compte revient.

**Compte conseillé.** Calculé dans l'app (`features/usage/advice.ts`) à partir des limites relevées, jamais
d'une estimation. D'abord le compte dont une fenêtre se renouvelle dans son dernier cinquième avec au moins
30 % de reste ; puis celui qui a le plus de marge ; puis ceux qui ont peu de marge, ceux sans relevé, et
enfin ceux qui sont à leur limite, par heure de retour.

**Ce qui coûte.** Relevé sur 7 jours d'usage réel : 96 % des tokens relus viennent du cache, et chaque
réponse en relit 207 000 en moyenne. Le cache marche donc déjà ; la taille des conversations est le vrai
levier. `usage/habits.rs` compte les tokens relus par réponse, les reprises après expiration du cache et
les changements de modèle. `advice/` cherche les réglages qui coupent le cache, le raccourcissent, chargent
tous les outils MCP d'emblée ou coupent le résumé automatique, et les `CLAUDE.md` de plus de 200 lignes. Une correction retire
une seule clé d'un `settings.json`, sans changer l'ordre ni les droits du fichier.

### 3.7 MCP, skills et consignes

Lecture seule (les skills s'installent par la bibliothèque, 3.9), au niveau utilisateur et projet, pour chaque compte. L'agent lit les fichiers de
configuration sans démarrer aucun serveur.

**État réel** (`aiconfig/health.rs`), à part : quand l'écran MCP est ouvert, `claude mcp list` et
`codex mcp list --json` sont lancés pour chaque compte, au plus toutes les 10 minutes ou à la demande.
Claude Code se connecte vraiment à chaque serveur ; Codex dit seulement si un accès est enregistré, et
l'app écrit alors « Compte relié », pas « Connecté ». Les adresses et les commandes de ces listes, qui
peuvent contenir un jeton, ne quittent pas l'agent. Reconnexion par `mcp login --no-browser` dans un
terminal : on y colle l'adresse de retour, sans ouvrir de port sur le serveur. Seul un nom que l'outil
vient de donner est accepté.

Les configurations MCP contiennent souvent des clés. Le masquage se fait dans l'agent, avant
l'envoi : nom, type, commande et hôte sont transmis ; valeurs d'environnement, en-têtes, arguments
et paramètres d'URL sont remplacés par « masqué ».

### 3.8 Mode chat

Le chat est une lecture de la session du terminal, pas une seconde session. Fermer le chat ne change
rien, et une demande réglée d'un côté se ferme de l'autre.

**Claude Code.** Trois sources, dans cet ordre de confiance :

- le journal de la conversation, pour les messages, les étapes, les sous-agents ;
- des hooks passés par `claude --settings`, pour cette seule session et sans toucher aux réglages de
  l'utilisateur, dont les propres hooks s'exécutent toujours (**constaté**). Ils donnent le texte en
  train de s'écrire et les demandes ; celui de `PermissionRequest` attend la réponse de l'app pendant
  que le terminal affiche la même question ;
- l'écran, pour les dialogues que rien d'autre n'annonce.

Un message part dans le terminal par un collage encadré, puis Entrée. La commande du hook sort toujours
avec le code 0 : un agent arrêté ou trop ancien ne peut pas bloquer l'outil, la question reste alors au
terminal.

**Codex.** L'agent se connecte au service local de Codex, celui auquel son propre terminal est relié.
Rien, chez Codex, ne relie un terminal à une conversation encore vide. Le terminal passe donc par un
relais, `relay-agent codex-bridge`, lancé dans le panneau tmux : il transmet tout sans rien changer et
note l'identifiant de la conversation affichée dans `state/codex/<session>.link`. Il vit avec le
terminal, pas avec l'agent. S'il ne peut pas servir, Codex est lancé seul et le chat attend le premier
message.

**Images** (`images.rs`). L'app dépose l'image sur le serveur dès qu'elle est jointe, puis le message ne cite que
son identifiant : le chemin n'est jamais choisi par l'app. Le type se lit dans les octets, 5 Mo au plus. Claude Code
transforme en image un chemin collé seul (**constaté** avec 2.1.358, face à un modèle simulé) : le texte part d'abord, puis
un collage par image. Codex reçoit le chemin dans `turn/start` (`localImage`, d'après son propre schéma). Les fichiers sont
effacés à la fermeture de la session, au plus tard après sept jours.

**Outil quitté.** Quitter l'outil laisse un shell dans le terminal, où un message du chat serait exécuté
comme une commande. L'agent vérifie donc, avant le collage puis avant Entrée, que l'outil tient encore le
terminal, d'après la commande du processus de départ. Dans le doute, il refuse (`tool_closed`). Entre
l'outil et le shell, `relay-agent to-shell` jette pendant 250 ms ce qui était destiné à l'outil. Le fil
passe à l'état `closed` : il se lit, et la session peut être rouverte tant que le shell ne fait rien.

**Côté app.** L'app demande la suite d'un fil avec son `epoch` et son dernier numéro reçu, comme pour le
terminal. L'agent prévient d'un changement par `/v1/events`, l'app vient lire. Un fil que personne ne lit
est oublié après dix minutes.

**Consommation par projet.** Les jetons des journaux sont additionnés par dossier de travail, puis
rattachés au projet qui le contient.

**Dossier à approuver** (`chat/folder.rs`). Claude Code et Codex posent cette question avant tout hook :
seul l'écran la montre. L'agent le lit toutes les demi-secondes, seulement pour une session qui démarre, et
présente la question comme une demande ordinaire. Pour répondre, il déplace le choix d'une ligne, relit
l'écran et n'envoie Entrée que si l'accord est bien choisi. Une formulation inconnue n'est jamais approuvée :
le chat renvoie alors au terminal. Touches **constatées** sur Claude Code 2.1.357 et Codex 0.180.0.

**Activité.** Une session dit si son outil travaille (`working`), si une demande attend (`waiting`) et quels
sous-agents l'occupent (`agents`), même sans lecteur. `relay-client/pulse.rs` en tire l'état de l'icône de la
barre de menus : une question passe avant un travail, un travail avant une fin. Une liaison perdue n'annonce
jamais une fin.

### 3.9 Bibliothèque de skills

Des dépôts GitHub publics contiennent des skills. L'agent en garde un dépôt nu par source (Git, pas
l'API REST et sa limite de 60 requêtes par heure), sans identifiants ni configuration Git de
l'utilisateur. Rien n'est extrait par Git ni exécuté. L'aperçu montre tous les fichiers et les
avertissements ; l'installation reprend exactement le commit montré.

- Liens, sous-modules et noms sortant du dossier : refusés avant toute écriture. 500 fichiers et
  25 Mio par skill, 300 Mio par dépôt, 12 dépôts gardés.
- Relay ne remplace et n'efface que les dossiers de son registre, jamais à travers un lien, et pas un
  dossier modifié à la main sans accord.
- Une skill reste un texte qu'un agent suivra : les avertissements ne remplacent pas la lecture.

### 3.10 Outils des autres éditeurs

`assistants/catalog.json` décrit chaque outil : programme, installation officielle, commande de mise à
jour. Relay l'installe et l'ouvre dans un terminal, rien de plus : ni chat, ni compte, ni consommation, qui
demanderaient de connaître le format de chacun. Ajouter un outil n'est qu'une entrée de ce fichier, et un
logo dans l'app.

- Script de l'éditeur : lancé tel quel, sans root, avec `pipefail`.
- Paquet npm (`install.sh`) : beaucoup de VPS n'ont pas Node, ou un Node trop ancien. Le Node officiel est
  posé à part, empreinte vérifiée, un préfixe par outil. Celui de l'utilisateur n'est ni remplacé ni placé
  devant.
- Une copie npm installée par l'utilisateur est utilisée, jamais mise à jour par Relay.
- Un outil en cours d'installation ou de mise à jour est réservé (`upkeep::Busy`) : aucune session ne
  s'ouvre dessus avant la fin (`tool_updating`). Une ancienne version de Node reste tant qu'un outil s'en sert.
- Si l'agent redémarre pendant une mise à jour, les sessions fermées pour elle restent « interrompues » et
  se rouvrent à la main.

### 3.11 État des fournisseurs

Lu par l'app et non par l'agent (`relay-client/src/services/`) : l'état reste connu quand le serveur ne
répond plus, et les pages sont publiques.

- `catalog.json` donne pour chaque outil sa page de statut, son flux et les services dont il dépend : un
  incident sur le site de discussion d'Anthropic ne dit rien de Claude Code. Format Statuspage, repris par
  onze entrées du catalogue. Les autres n'ont qu'un lien, ou rien quand aucune page n'existe.
- État : le pire des services suivis. Un incident ouvert qui les touche l'aggrave même s'ils sont encore
  verts. Un incident corrigé et sous surveillance ne l'aggrave plus.
- OpenAI et Amp ne disent pas quels services un incident touche : il est montré avec cette réserve, sans
  accuser l'outil.
- Page illisible : état inconnu, jamais « tout va bien ». Services suivis introuvables : état général de la
  page.
- Adresses fixes, sans aucune donnée de l'utilisateur ; aucune redirection suivie. Une réponse sert une
  minute. L'app relit toutes les cinq minutes, chaque minute pendant un incident, et pas en arrière-plan.

### 3.12 Pull requests

Lues et modifiées par l'agent (`relay-agent/src/github/`) avec `gh`, l'outil officiel de GitHub, déjà celui
que les agents IA utilisent. Le jeton reste à `gh` : Relay ne le demande pas et n'ouvre pas son fichier.

- Dépôt déduit de l'adresse distante du projet, sur github.com seulement. Propriétaire et nom sont limités aux
  caractères qui n'ont aucun effet dans une requête. `gh` est lancé depuis le home, avec `--repo` : il ne lit
  pas la configuration Git d'un projet et n'y lance rien.
- Liste : une requête GraphQL pour cinq dépôts, trois à la fois. Un dépôt refusé est marqué illisible sans
  effacer les autres. Le résultat sert une minute ; l'app relit toutes les cinq minutes, chaque minute quand
  l'écran est ouvert.
- `gh` peut renouveler son jeton pendant un appel, et l'interrompre le perdrait (documentation de `gh`) : il
  tourne à l'écart de la requête, avec 90 secondes de délai, et le premier appel part seul.
- Avis et fusion portent le commit affiché : l'avis y est attaché, et GitHub refuse la fusion s'il a changé.
  Jamais `--admin`. Après une fusion, l'état est relu : l'app annonce ce que GitHub montre.
- Code de sortie 4 : aucun compte. Un refus garde l'explication de GitHub dans le détail technique.
- Titre, description et commentaires viennent de tiers. L'app ne les interprète pas comme du HTML, n'ouvre que
  des adresses `https`, et ne les recopie pas dans la demande faite à une IA. Cette demande dit aussi de ne
  suivre aucune consigne trouvée dans la pull request : c'est une précaution, pas une garantie.
- Installation : archive des Releases de `cli/cli` et sa somme SHA-256, dans `~/.local/share/relay-tools`.

### 3.13 Tableau en direct et envois vers l'iPhone

`live.rs` condense le serveur en une lecture de moins de 4 Kio : les quatre sessions les plus importantes, leur
étape, et la demande qui attend. Il ne lit rien de plus que le mode chat (3.8). Une demande trop longue pour être
lue en entier est marquée partielle : aucun client ne propose de l'accepter sans l'ouvrir.

`push/` s'en sert pour écrire à Apple. Sans clé d'envoi ni iPhone inscrit, rien ne tourne.

- `plan.rs` décide, sans horloge ni réseau. Une demande réglée en moins de 3 s ne prévient personne, un travail de
  moins de 20 s ne lance pas d'activité, l'avancement part au plus toutes les 15 s, une demande tout de suite. Une
  activité est entretenue toutes les 8 min et remplacée avant la limite de huit heures d'iOS.
- `seal.rs` chiffre en AES-256-GCM, avec une clé par iPhone, créée par lui et reçue par la liaison épinglée.
- `apns.rs` signe (ES256) et envoie en HTTP/2, vers Apple seulement. De la réponse, il ne garde que la raison d'un
  refus. Un jeton refusé comme périmé est oublié.
- La clé `.p8` est dans un fichier en 0600. `GET /v1/push` ne rend que ses identifiants.

Une seule activité par serveur, plutôt qu'une par session : iOS n'en montre qu'une dans l'île, et une demande ne
doit pas se cacher derrière une autre.

Pas de relais public : il faudrait garder la clé de l'éditeur sur un service central, que Relay n'a pas. La
conséquence est écrite dans la documentation : la clé vient du compte qui a signé l'app.

### 3.14 App iPhone

- Native, iOS 26.1 au moins, pour le verre et l'accessoire de la barre d'onglets. Une seule dépendance : SwiftTerm,
  l'émulateur de terminal.
- Mêmes règles que l'app Mac : une valeur inconnue s'affiche « indisponible », une valeur d'énumération plus récente
  se lit `unknown`, un message envoyé se confirme par la lecture suivante.
- iOS refuse un certificat auto-signé, même épinglé, hors du réseau local. L'exception des `Info.plist` se limite aux
  deux plages d'adresses de Tailscale, les seules où l'agent écoute. Le TLS et l'empreinte restent exigés par l'app.
- L'île, l'écran verrouillé et le widget montrent peu de texte. Ce qui y serait coupé ne s'y autorise pas : il ne reste
  que le refus et le lien vers l'app (`LiveAsk.replies(on:guarded:)`). De même quand l'utilisateur veut Face ID avant
  d'autoriser, que seule l'app peut demander. `Answer.send` revérifie ce réglage au départ de la réponse.
- L'app relit ce que `/v1/events` annonce, un sujet à la fois. Fermée, elle coupe la liaison.
- Dynamic Island, notifications et widgets partagent les secrets par le groupe d'apps. Une réponse donnée depuis
  l'île part vers l'agent sans passer par Apple.
- Sur l'écran d'accueil, l'app attend qu'un serveur se présente : iOS ne montre pas les machines du réseau Tailscale à une
  app, alors que l'agent voit l'iPhone. `phones.rs` l'appelle sur le port 7411 et lui remet le lien du QR code ; l'app Mac
  fait de même quand les règles du réseau l'interdisent au serveur (`greet_phones`). L'app n'écoute que là, et seulement
  sur son adresse Tailscale.
- La démonstration joue de vraies réponses enregistrées. Elle sert aussi aux essais et à la validation par Apple.
- Résumé du jour, tâches programmées, demandes enregistrées, recherche, retour en arrière et tickets reprennent les routes
  et les règles du Mac ; ces règles sont réécrites dans `RelayKit`. Un écran ne s'affiche que si l'agent annonce la
  capacité correspondante. Le rappel quotidien est une notification locale, sans contenu de la journée.
- Annotation : la capture est agrandie et dessinée en pixels de l'image (`Annotation.swift`), les traits y sont fondus,
  puis elle part avec la remarque, le chemin de la page et la taille de l'écran. Une question en attente la retient dans le
  champ.

### 3.15 Dictée

- Le service de transcription est un réglage du serveur (`voice.rs`) : le Mac et l'iPhone partagent le même, et la clé n'est
  copiée sur aucun appareil. L'agent appelle le service, `GET /v1/voice` dit seulement si une clé existe.
- Un seul format pour tous : WAV mono, 16 bits, 16 kHz, fabriqué par l'app. whisper.cpp sans ffmpeg et Wispr Flow n'en
  lisent pas d'autre. L'agent vérifie l'en-tête, refait un fichier propre et ne garde rien. Un silence ne part pas : les
  modèles y inventent des phrases.
- Enregistrer un service l'essaie avec une seconde de silence. Pour un serveur personnel, l'agent cherche la route :
  celle d'OpenAI, puis celle de whisper.cpp. Une clé ne suit pas vers une autre adresse.
- Le Mac enregistre dans sa vue web. **Constaté** sur macOS 15 : une page `tauri://` peut demander le micro, et
  `ScriptProcessorNode` y marche. L'app a besoin de `NSMicrophoneUsageDescription` et du droit `audio-input`.
- L'iPhone se passe de service : reconnaissance d'Apple, `requiresOnDeviceRecognition` toujours vrai. S'il ne peut pas, il
  le dit au lieu d'envoyer la voix à Apple.

### 3.16 Demandes à la suite

- La suite vit dans l'agent (`queue.rs`, `state/queue.json`) : elle avance sans app. Une fonction pure décide à partir du
  fil, chaque seconde ; l'envoi passe par le même chemin qu'un message ordinaire.
- Une demande part au plus une fois. Elle est marquée avant l'envoi ; si l'agent s'arrête à ce moment, ou si l'outil ne
  répond pas, la suite se met en pause au lieu de la renvoyer.
- Elle part après trois secondes de repos, sous-agents finis. Un sous-agent disparu sans un mot ne la retient que 30
  minutes.
- Limite du compte : l'heure de retour vient des fenêtres pleines lues par `usage`, plus une minute. « Continue » passe
  devant. Un menu laissé ouvert par l'outil est fermé par Échap avant l'envoi.
- `Session.queued` et `queue_hold` le disent aux listes, à l'île et à la barre de menus : entre deux demandes, rien n'est
  « terminé ».

### 3.17 Apps en développement sur l'iPhone

- L'app ouvre sur l'iPhone un port de même numéro que sur le serveur (`SiteDoor`), et porte chaque connexion de la page dans
  un WebSocket vers l'agent (`http/tunnel.rs`). Rien n'est réécrit : adresses absolues, rechargement à chaud et appels à une
  API voisine marchent comme sur le serveur.
- Un WebSocket par connexion, plutôt qu'un seul pour toutes : une vidéo en pause ne bloque pas le reste de la page.
- iOS reprend les ports d'une app endormie : ils se ferment au départ et se rouvrent au retour, sur le même numéro.
- Toutes ces apps s'appellent `localhost` : chaque projet a son propre stockage web, effacé avec le serveur (`SiteMemory`).

### 3.18 Copies de travail et équipes

- Une copie est un `git worktree` ordinaire dans `~/worktrees` (`git/copies.rs`). Une session y garde `project_path`, le même
  dossier dans le dépôt principal : c'est lui qui la range sous son projet. Une branche créée par Relay porte la marque
  `branch.<nom>.relaycopy` dans la configuration du dépôt : elle seule peut être supprimée, une fois réunie.
- Retirer ne perd rien : refus si une session y est ouverte, si du travail n'est pas enregistré ou si des commits ne sont sur
  aucune branche.
- Une équipe passe par un serveur MCP propre à la session qui dirige (`team.rs`) : `relay-agent team`, lancé par l'outil,
  relaie chaque appel à l'agent par sa socket locale. Cinq outils : `start_agent`, `list_agents`, `read_agent`,
  `message_agent`, `close_agent`. Il est donné au lancement (`--mcp-config` pour Claude Code, `-c mcp_servers.relay` pour
  Codex) : rien n'est écrit dans la configuration de l'utilisateur. **Constaté** : les consignes du serveur arrivent au
  modèle avec les deux outils.
- Des sessions entières plutôt que les sous-agents de l'outil : l'utilisateur voit chacune, y répond et l'arrête. Un membre
  n'a pas les outils d'équipe, il ne peut donc pas en lancer d'autres. Six au plus.
- La fin d'un membre s'ajoute aux demandes à la suite (3.16) de celle qui dirige, après cinq secondes de repos : aucune
  attente active, et rien ne se perd si elle travaille encore.

### 3.19 Relire et enregistrer

- `git/review.rs` rend les fichiers qui diffèrent du dernier commit, indexés ou non, avec leur contenu : 500 au plus, sans
  aperçu au-delà de 3 000 lignes ou 400 Ko. La lecture neutralise filtres, `textconv` et outils de comparaison du dépôt,
  comme toutes les autres.
- Un commit ne contient que ce qui a été lu. Chaque fichier porte une empreinte (inode, taille, date de changement) ; le
  client la rend avec le commit de départ. Si l'un d'eux a changé, rien n'est enregistré.
- Le commit se prépare dans un index à part, `relay-index` dans le dossier de Git. Ce que l'utilisateur avait indexé pour
  d'autres fichiers reste en place, et un refus ne laisse aucune trace. `git commit --only` a été écarté : il remettrait un
  fichier retiré du suivi mais gardé sur le disque.
- Le commit est celui de l'utilisateur : ses hooks, ses filtres et son identité s'appliquent. Leur réponse revient telle
  quelle, cinq minutes au plus. Un seul commit à la fois, qui se termine même si l'appareil s'en va.
- Une fusion en cours se termine dans le terminal.

### 3.20 Tâches programmées et demandes enregistrées

- `routines.rs` relit l'heure du mur chaque seconde, sans cron ni longue attente : une machine qui dort ou change d'heure
  reste juste. `routines/clock.rs` calcule le prochain passage dans le fuseau de la tâche.
- Un passage part au plus une fois : il est enregistré avant d'être lancé, et noté en échec si l'agent s'arrête entre les
  deux. Après une heure de retard, il est noté manqué.
- Un passage est une session ordinaire, et sa demande passe par la suite (3.16). Aucune autorisation n'est accordée
  d'avance.
- La fin se juge sur le fil, après quelques secondes de repos : un outil enchaîne parfois de lui-même.
- `prompts.rs` garde les demandes enregistrées sur le serveur, pour tous les appareils.

### 3.21 Conversations passées

- `history/` lit en flux les journaux de tous les comptes, sans index : rien à tenir à jour ni à effacer.
- La recherche replie majuscules et accents (`fold.rs`) et n'analyse que les lignes qui contiennent un mot. Elle s'arrête
  après 3 secondes et le dit. Une nouvelle recherche du même appareil arrête la précédente.
- La réouverture ne transmet à l'outil qu'un identifiant lu dans un journal, et reprend la session si elle est déjà là.
- Le résumé d'un jour (`digest.rs`) réunit conversations, commits, tâches et consommation. Aucun texte n'est rédigé par une
  IA.

### 3.22 Points de retour

- `points.rs` prend un état avant chaque message parti de Relay et à l'annonce d'une demande tapée dans Claude Code. Codex
  au terminal ne dit rien : l'état est pris au début du tour.
- `git/points.rs` écrit les contenus octet pour octet, sans `git add` : ses conversions rendraient un autre fichier au
  retour. Ni la branche, ni HEAD, ni l'index ne sont écrits. Les références sont sous `refs/relay/points`.
- Une demande n'attend pas son point plus de 3 secondes, 1,5 seconde dans le hook de Claude Code. Un point en retard n'est
  pas enregistré : l'outil a pu écrire entre-temps.
- Un retour garde d'abord l'état présent, lit tous les contenus avant d'écrire, et revient sur ses pas s'il échoue.
  `points/disk.rs` ouvre chaque dossier sans suivre les liens : rien ne sort du dépôt.

### 3.23 Tickets GitHub

- `github/issues.rs` passe par `gh`. Le texte d'un ticket est une donnée : il est encadré par une marque tirée au hasard, et
  ses `@chemin` sont désarmés pour que Claude Code ne joigne aucun fichier.
- La consigne de ne pas fusionner est un texte donné à l'agent, pas un blocage technique.

### 3.24 Panneau de la barre de menus

- Une fenêtre ordinaire ramènerait Relay au premier plan en prenant le clavier. La page est déplacée dans un `NSPanel`
  « non activating » (`src-tauri/src/panel.rs`), par `objc2`, `objc2-app-kit` et `objc2-foundation`. `unsafe` reste interdit.
- La fermeture au clic ailleurs est un relevé toutes les 100 ms : un observateur demanderait du code `unsafe`.
- La place du panneau et le routage des événements sont dans `relay-client/src/panel.rs`, essayés sous Linux. La page est
  dans `features/panel/`. Cachée, elle ne relit ni n'anime rien.
- `.github/workflows/mac.yml` (branche `ci/mac-barre`) observe de l'extérieur, sur un Mac, que Relay ne passe pas au premier
  plan.

### 3.25 Notes de version

- `releases/notes.json` est la seule source : apps, Release GitHub et manifeste de mise à jour. `scripts/notes.mjs` la
  vérifie.
- Une version s'annonce une fois, jamais à la première installation. Les notes venues du réseau sont écartées en entier si
  leur forme n'est pas exacte.

### 3.26 Boucle vocale

- La boucle est sans interface : `RelayKit/Talk.swift` (micro, voix et liaison remplaçables), `Spoken.swift` (ce qui se dit
  et se comprend), `Endpoint.swift` (fin de phrase après 1,8 s de silence). Elle est testée sous Linux ; un autre écran
  pourra la reprendre.
- La voix répond aux questions et n'autorise jamais : une voix mal comprise ne doit pas lancer une commande.
- Commandes Siri (`Shortcuts.swift`) : « Demander à un agent » et « Dernière réponse » passent écran verrouillé, sauf si le
  verrou Face ID de Relay est actif.

### 3.27 Apple Watch

- La montre ne joint jamais le serveur et ne garde ni jeton ni adresse : elle parle à l'iPhone par WatchConnectivity, et
  `WatchDesk` répond, app réveillée sans fenêtre. watchOS 26.
- **Un envoi ne part qu'une fois.** Chaque colis (`WristParcel`) a un identifiant. `Courier` tient un registre (200 entrées,
  dans le Trousseau partagé), écrit avant l'envoi : le même identifiant rend le même résultat. Une demande partie sans
  réponse devient « incertaine » et n'est jamais renvoyée seule.
- Avant d'envoyer, l'iPhone vérifie que la session tourne encore, que la même demande attend et que la réponse est
  permise. Les autorisations suivent les règles de la demande et le réglage Face ID.
- « Continuer », sur la notification de fin, passe par le même `Courier`. Le bouton n'est proposé que si la session
  concernée est sûre.

### 3.28 CarPlay

- Inactif : `RELAY_CARPLAY = 0` dans `Config/Relay.xcconfig` ne signe ni le droit ni la scène, car un droit non accordé par
  Apple ferait échouer l'export. Le code demande tout de même le SDK d'iOS 26.4.
- Une liste de conversations (noms et états, jamais le texte d'une réponse), puis la boucle mains libres (3.26). Aucune
  autorisation ne s'y donne ; verrou Face ID actif, rien n'est disponible. Aucun écran n'a été exécuté : à prouver.

## 4. API /v1

Règles de stabilité :

- Dans `/v1`, on ajoute des champs et des routes, on n'en retire ni n'en change le sens. Une
  rupture créerait `/v2`, servie en parallèle.
- Les clients ignorent les champs inconnus. `capabilities` indique ce que l'agent sait faire, pour
  qu'une app récente fonctionne avec un agent ancien.
- Erreurs : `{ "error": { "code": "session_not_found", "message": "…" } }`. Le code est stable ; le
  texte affiché à l'utilisateur est écrit dans l'app.
- Les opérations longues renvoient un `job` suivi par événements.

| Méthode et route | Rôle |
|---|---|
| `GET /v1/health` | version, uptime, CPU, RAM, disque, `capabilities` |
| `GET /v1/events` (WS) | changements : sessions, projets, conso, jobs, mise à jour |
| `GET, POST /v1/sessions` | lister, créer (`shell`, `claude`, `codex`, `assistant` ; dossier ; compte ; copie de travail ; équipe) |
| `GET, PATCH, DELETE /v1/sessions/{id}` | détail, renommer, fermer |
| `POST /v1/sessions/{id}/reopen` | rouvrir une session interrompue, ou dont l'outil est quitté et le shell au repos |
| `POST /v1/sessions/{id}/account` | continuer la même conversation sous un autre compte du même outil |
| `GET /v1/sessions/{id}/stream?since=` (WS) | terminal |
| `GET /v1/sessions/{id}/chat?epoch=&since=&before=` | fil du mode chat, ou seulement sa suite |
| `GET /v1/sessions/{id}/chat/agents/{agent}` | fil d'un sous-agent |
| `POST /v1/sessions/{id}/chat/messages`, `/chat/interrupt` | envoyer un message, arrêter |
| `GET, POST, PUT /v1/sessions/{id}/queue`, `DELETE …/queue/{item}` | demandes à la suite : lire, ajouter, mettre en pause ou reprendre, retirer |
| `POST /v1/sessions/{id}/chat/requests/{request}` | répondre à une question, une autorisation, un plan ou un dossier à approuver |
| `GET, PUT /v1/folders/trust` | approuver sans demander les dossiers ouverts depuis Relay |
| `POST /v1/sessions/{id}/images` | déposer une image, pour un message ou un terminal |
| `GET, PUT, DELETE /v1/voice` | service de dictée : lire, essayer puis garder, oublier |
| `POST /v1/voice/transcript` | transcrire un enregistrement |
| `GET /v1/sessions/{id}/chat/commands` | commandes « / » de l'outil |
| `GET, PUT /v1/roots` | dossiers racines |
| `GET, POST /v1/projects` | lister ; créer ou cloner |
| `GET /v1/projects/{id}?folder=` | statut Git et worktrees ; `folder` : depuis une copie de travail |
| `DELETE /v1/projects/{id}/copies?path=` | retirer une copie de travail ; rend sa branche si elle est gardée |
| `GET /v1/projects/{id}/changes?folder=` | fichiers pas encore enregistrés, avec leur contenu et leur empreinte |
| `POST /v1/projects/{id}/commit?folder=` | enregistrer les fichiers relus ; refusé si l'un d'eux a changé |
| `GET /v1/projects/{id}/branches`, `/commits` | branches, derniers commits |
| `GET /v1/projects/{id}/graph?limit=&folder=` | commits avec leurs parents et leurs branches, pour le dessin |
| `GET, POST /v1/routines`, `PUT, DELETE /v1/routines/{id}`, `POST …/run` | tâches programmées |
| `GET, POST /v1/prompts`, `PUT, DELETE /v1/prompts/{id}` | demandes enregistrées |
| `GET /v1/search?q=`, `POST /v1/conversations/open`, `GET /v1/digest` | chercher, rouvrir, résumer un jour |
| `GET /v1/sessions/{id}/points[/{point}]`, `POST …/restore` | états gardés, aperçu, retour |
| `GET /v1/issues`, `GET /v1/projects/{id}/issues/{number}`, `POST …/start` | tickets ; les confier à un agent |
| `GET /v1/pulls?fresh=` | pull requests ouvertes de tous les projets, ou ce qui manque pour les lire |
| `GET /v1/projects/{id}/pulls/{number}` | détail : vérifications, relectures, fichiers, discussion |
| `POST /v1/projects/{id}/pulls/{number}/reviews`, `/merge` | publier un avis ; fusionner, puis relire l'état |
| `POST /v1/github/install`, `/login` | installer `gh` (renvoie un `job`) ; ouvrir sa connexion dans un terminal |
| `GET /v1/ports` | apps en développement : port, adresse locale, projet, worktree, branche |
| `GET /v1/ports/{port}/stream` | WebSocket : une connexion TCP vers l'une d'elles |
| `GET, POST /v1/security` | protection du serveur et ports visibles ; ouvrir le terminal qui la complète |
| `GET /v1/tools` | CLI détectées, version, version disponible |
| `POST /v1/tools/{tool}/install`, `/update?close_sessions=` | renvoie un `job` ; `close_sessions` ferme puis rouvre les sessions concernées |
| `GET, PUT /v1/tools/auto-update` | mise à jour sans intervention |
| `GET /v1/assistants`, `POST /v1/assistants/{id}/install`, `/update?close_sessions=` | outils des autres éditeurs |
| `GET, POST /v1/accounts`, `DELETE /v1/accounts/{id}` | comptes ; supprimer oublie le compte sans effacer ses fichiers |
| `POST /v1/accounts/{id}/login` | ouvre un terminal sur la commande de connexion |
| `GET /v1/usage?days=` | conso par compte, par terminal et par projet, avec source et heure |
| `GET /v1/config/mcp`, `/skills`, `/instructions`, `/instructions/{id}` | lecture, filtrable par projet |
| `GET, POST /v1/config/mcp/health`, `POST /v1/config/mcp/login` | état réel des serveurs MCP, nouvelle vérification ; reconnexion dans un terminal |
| `GET /v1/library`, `/library/bank`, `/library/skill` | catalogue et skills installées ; contenu d'une banque ; aperçu |
| `POST /v1/library/install`, `DELETE /v1/library/installed/{id}` | installer ce qui a été montré, retirer |
| `GET /v1/jobs/{id}` | état et sortie d'une opération |
| `GET /v1/devices`, `DELETE /v1/devices/{id}` | appareils autorisés, révocation |
| `POST /v1/pairing`, `POST /v1/pairing/claim` | code à usage unique pour ajouter un appareil |
| `GET /v1/pairing/phones` | iPhone du propriétaire à qui proposer ce serveur, chacun avec un lien réservé à son adresse |
| `GET /v1/live` | ce que font les agents, condensé pour un petit écran |
| `GET /v1/push`, `PUT, DELETE /v1/push/key` | envois vers l'iPhone : état ; clé d'envoi, jamais relue |
| `PUT, DELETE /v1/push/device`, `PUT /v1/push/activity`, `POST /v1/push/test` | inscrire l'iPhone qui appelle, dire où joindre son île, essayer |
| `POST /v1/agent/update`, `GET /v1/agent/update` | envoi d'un binaire, suivi |

**Flux terminal.** Trames binaires pour les données (type, numéro de séquence, octets), trames JSON
pour le contrôle. Serveur : `hello`, `snapshot`, `resized`, `ended`. Client : `resize`, `theme` ; la
saisie est une trame binaire brute. Numérotation propre à chaque démarrage de l'agent (`epoch`).

**Appairage.** L'app Mac, ou `relay-agent pair` sur le serveur, affiche un QR code : `relay://pair` avec l'adresse
Tailscale, l'empreinte du certificat et le code à usage unique. L'iPhone connaît donc le certificat avant sa
première requête, et n'a jamais besoin du Mac ensuite.

## 5. Réseau

L'agent écoute sur `127.0.0.1` et, si Tailscale est actif, sur l'IP Tailscale. Port par défaut 7410,
réglable.

- **Refus codé en dur** : `0.0.0.0`, `::` et toute adresse qui n'est ni locale ni celle de Tailscale
  empêchent le démarrage. Un test le vérifie.
- L'adresse vient de `tailscale status`, pas de la seule plage 100.64.0.0/10, que certains
  hébergeurs utilisent aussi.
- L'IP peut apparaître après le démarrage du VPS : l'agent la surveille et s'y attache dès qu'elle existe.

L'app essaie Tailscale, puis le tunnel SSH. Le tunnel est un canal `direct-tcpip` ouvert par
`relay-client` : la liaison n'ouvre aucun port sur le Mac. Écouter aussi en local rend ce repli immédiat
si Tailscale tombe, sans reconfigurer l'agent.

Une app en développement passe aussi par SSH (`forward`), après un clic. Le Mac écoute sur `127.0.0.1` et
`::1` seulement, sur le même numéro s'il est libre : macOS laisserait détourner un port déjà pris sur toutes
les adresses, d'où un essai de connexion avant d'écouter. Chaque connexion du navigateur a son canal, dont
la destination ne peut être que le serveur lui-même.

## 6. Sécurité

Un jeton valide donne un terminal, donc tous les droits de l'utilisateur sur le VPS. Le modèle part de là.

| Risque | Réponse |
|---|---|
| Accès depuis Internet | écoute locale et Tailscale uniquement, refus codé en dur |
| Autre machine du tailnet, autre utilisateur du VPS | jeton de 256 bits obligatoire sur chaque route sauf `pairing/claim` (code à usage unique, 5 min, essais limités) |
| Faux serveur à la même adresse | TLS avec certificat propre à l'agent, dont l'empreinte est reçue par SSH à l'installation puis exigée |
| Faux serveur SSH | empreinte affichée à la première connexion, blocage si elle change ou si `known_hosts` en connaît une autre, même d'un autre type |
| Autre programme du Mac qui modifie `servers.json` | identités du serveur rangées avec les secrets dans le Trousseau ; en cas d'écart, rien n'est envoyé |
| Serveur hostile qui répond à l'app | réponses et sorties SSH bornées, taille des terminaux plafonnée, seules les adresses de Tailscale sont essayées en direct |
| Vol du fichier de configuration du VPS | seules les empreintes SHA-256 des jetons y sont stockées |
| Perte du Mac | un jeton par appareil, révocable : terminaux ouverts, requêtes en cours et codes d'appairage sont coupés aussitôt |
| Page web malveillante visant l'agent local | toute requête portant un en-tête `Origin` est refusée |
| Contenu hostile affiché dans un terminal | aucun secret dans l'interface, CSP stricte, liens ouverts après contrôle du schéma, écriture dans le presse-papiers par le terminal désactivée, caractères de contrôle retirés des collages ; l'interface ne peut pas demander de jeton |
| Texte hostile dans une réponse du chat | Markdown rendu en éléments, jamais en HTML ; liens http et https seulement ; caractères de contrôle retirés des messages envoyés |
| Autorisation donnée par erreur | la demande affichée porte un identifiant, une réponse arrivée après coup est refusée ; une demande qui vient d'apparaître ignore les touches pendant 450 ms |
| Agent qui en lance d'autres sans fin | six par équipe, un membre ne peut pas en lancer ; chacun demande ses autorisations à l'utilisateur, comme une session ordinaire |
| Autre programme qui se dit membre d'une équipe | outils d'équipe servis par la socket locale, que seul le même utilisateur du VPS peut ouvrir ; ils n'ouvrent que des sessions du même projet |
| Injection de commande | programmes lancés avec une liste d'arguments, jamais par une chaîne shell construite |
| Dépôt cloné hostile (filtres Git, nom de dossier piégé, tube ou périphérique à la place d'un fichier) | filtres et hooks neutralisés, noms jamais interprétés par tmux, lectures limitées aux fichiers ordinaires et bornées |
| Hook ou filtre d'un dépôt hostile, lancé par un commit | seulement quand l'utilisateur enregistre, comme avec un `git commit` tapé par lui ; relire ne lance rien |
| Fichier modifié entre la relecture et le commit | empreinte par fichier et commit de départ exigés, rien n'est enregistré au moindre écart |
| Voisin du tailnet qui sature l'agent sans jeton | 10 s par requête, 64 connexions par adresse, réserve séparée pour le tunnel SSH, essais d'appairage comptés par adresse |
| App en développement ouverte depuis le Mac | écoute sur ce Mac seulement, après un clic ; destination limitée à la boucle locale du serveur ; port rendu à l'arrêt de l'app, après une heure sans visite ou au retrait du serveur |
| App en développement ouverte depuis l'iPhone | jeton exigé ; seuls les ports trouvés dans un projet sont joignables ; l'iPhone n'écoute que pour lui-même, écran ouvert. Une autre app de l'iPhone pourrait alors lire cette page |
| Protection du serveur qui couperait l'accès | retour arrière programmé avant le changement, levé seulement par une nouvelle connexion SSH |
| Perte de l'iPhone | jeton et clé dans le Trousseau de cet appareil seulement, accès révocable ; une réponse depuis l'écran verrouillé demande Face ID ou le code ; verrou de l'app au choix |
| Apple, ou qui lirait ses envois | contenu chiffré pour le seul iPhone, texte générique autour ; Apple voit le moment, la taille et l'app visée |
| Vol de la clé d'envoi `.p8` sur le VPS | fichier lisible par l'utilisateur seul, jamais rendu par l'API. Elle vaut pour toutes les apps du compte : révocable chez Apple. Elle ne permet pas de lire ni de forger un contenu chiffré |
| Autre personne du tailnet qui attend un serveur sur son iPhone | seuls les iPhone du propriétaire sont appelés : celui du serveur, ou des appareils déjà reliés si le serveur porte une étiquette ; code valable depuis cette seule adresse |
| Machine du tailnet qui se fait passer pour le serveur auprès de l'iPhone | nom et adresse montrés, rien n'est relié sans l'accord de l'utilisateur |
| Lien d'appairage piégé | adresse IPv4 seulement, confirmation avant tout envoi, aucun jeton dans le lien, redirections refusées |
| Autorisation donnée du pouce par erreur | un cran à passer, retour en arrière possible, demande partielle à ouvrir d'abord, « toujours » jamais au bout d'un geste |
| Voix et clé de dictée | rien n'est gardé après la transcription ; https exigé hors du serveur, de son réseau privé et de Tailscale ; clé lisible par l'utilisateur seul, jamais rendue par l'API |
| Fuite par les journaux | ni jeton, ni mot de passe, ni contenu de terminal dans les journaux |

Le mot de passe SSH ne sert qu'à déposer la clé dédiée. Il n'est ni enregistré ni journalisé ; des copies
peuvent rester en mémoire jusqu'à leur réutilisation, dans la vue web et la bibliothèque SSH. La clé
privée (ed25519) et le jeton sont dans le Trousseau, jamais dans un fichier.

Relay ne protège pas contre un VPS déjà compromis ni contre root sur ce VPS.

## 7. Onboarding

| Étape | Ce que fait l'app | En cas de blocage |
|---|---|---|
| Avant : la machine | VPS, machine à soi ou « je ne sais pas » ; commandes à coller selon le réseau et Tailscale ; conseil de taille et offres | un Mac comme serveur est refusé, avec la raison |
| a. Connexion | IP, utilisateur, mot de passe ou clé ; empreinte du serveur, comparée à `known_hosts` ; création et dépôt de la clé dédiée ; reconnexion avec elle | message précis : adresse injoignable, identifiants refusés, mot de passe désactivé par le serveur |
| b. Réseau | cherche Tailscale des deux côtés et teste une vraie connexion | guide d'installation, ou « Continuer sans Tailscale » (tunnel SSH) |
| c. Agent | affiche chaque commande, attend l'accord, exécute, montre le résultat | retour arrière de l'étape, relance possible |
| d. Sécurité | montre ce qui protège le serveur, propose le reste, l'applique dans un terminal | retour arrière automatique, étape à passer et à reprendre dans les réglages |
| e. Terminaux IA | installe ceux choisis, puis ouvre un vrai terminal pour la connexion au compte ; le lien s'ouvre sur le Mac | étape à passer et à reprendre depuis le dashboard |
| f. Vérification | crée une session, écrit, coupe, reprend, compare, supprime | dit quelle étape a échoué et propose de la relancer |

- **Offres de VPS** (`relay-client/src/offers/`) : catalogue livré avec l'app et daté, complété en direct
  par les API publiques d'OVHcloud (prix, stock) et de Scaleway (stock). Seules des URL fixes sont lues,
  sans aucune donnée de l'utilisateur. Une source en panne donne « inconnu », jamais une valeur supposée.
  Classement : prix hors promotion, épuisés à la fin. Le stock confirmé ne départage que deux prix égaux,
  sinon le plus cher, seul à publier le sien, passerait en tête. La rémunération d'un lien n'y entre pas
  (testé).
- Chaque étape est rejouable sans dégât. Fermer l'app au milieu reprend à la bonne étape.
- Un seul accord pour la liste complète des commandes de l'étape c, pas un clic par commande.
- **Tailscale SSH** : quand il est actif, le port 22 de l'IP Tailscale est
  servi par Tailscale, sans mot de passe ni clé (**constaté**). `relay-client` essaie donc d'abord cette
  authentification et adapte l'écran au lieu de réclamer un mot de passe inutile.

### Protéger le serveur

`security/apply.sh` demande root : l'agent ne l'exécute pas lui-même, il ouvre un terminal où l'utilisateur tape son
mot de passe pour `sudo`. Le script est montré avant, puis comparé à son empreinte : un autre programme de
l'utilisateur ne peut pas le remplacer. `sudo -k` ne garde pas le mot de passe pour le shell qui reste ouvert.

- **Ne jamais enfermer l'utilisateur dehors.** Avant de toucher à SSH ou au pare-feu, le script programme son
  retour arrière avec `systemd-run`, hors du terminal, et une unité qui le fait au démarrage : un serveur
  relancé par le panneau de l'hébergeur pendant l'attente revient aussi en arrière. Il attend ensuite un fichier que seule une nouvelle connexion
  SSH de l'app dépose. Une connexion déjà ouverte ne prouverait rien : elle survit à un pare-feu qui bloque les
  suivantes. Sans ce fichier en 180 s, ou si le terminal se ferme, les fichiers d'origine sont remis. Les
  copies sont dans `/var/lib/relay-secure`, effacé une fois la décision prise. Un verrou interdit deux passages à la
  fois, et une annulation interrompue se reprend.
- **SSH** : un fichier à part, `00-relay.conf`, lu avant les autres. `sshd -t` puis `sshd -T` vérifient l'effet réel
  avant le rechargement. Les comptes sans clé sont listés avant d'aller plus loin.
- **Pare-feu** : `ufw`, seulement si aucun autre n'est réglé. Les ports SSH viennent de la configuration effective et des
  prises réellement ouvertes.
  Tailscale, WireGuard et les réseaux des conteneurs restent autorisés.
- **Bannissement** : `fail2ban` sur le journal de systemd ; les adresses de Tailscale en sont exemptées. Ni les
  sondes de l'app ni une clé refusée ne comptent comme un échec.
- **État affiché** : ce que SSH accepte est constaté de l'extérieur par `ssh_probe`, pas déduit d'un fichier. Un
  pare-feu dont les règles ne se lisent pas sans root est annoncé comme tel.
- **Tailscale SSH** : la connexion n'y passe pas par `sshd`, la preuve ne vaudrait rien pour la clé. Ce réglage
  n'est alors pas proposé.
- Écarté : changer le port de SSH (ne protège pas, et complique tout), bloquer le compte root sans prévenir.

## 8. Fonctionner sans root

Détail dans [ROOT-LIMITS.md](ROOT-LIMITS.md).

| Besoin | Sans root | Si c'est refusé |
|---|---|---|
| Service permanent | `systemd --user` | lancement détaché, relancé par l'app et par `crontab @reboot` si disponible |
| Survie à la déconnexion | `loginctl enable-linger`, refusé (« Access denied ») quand `polkitd` est absent, ce qui est le cas des Debian minimales (**constaté**) | une commande `sudo` unique est montrée, puis lancée par l'utilisateur dans un terminal de l'app (`needs.rs`) |
| tmux absent ou trop vieux | binaire statique dans le dossier de Relay | aucun |
| Git absent | aucun contournement prévu en V1 | terminaux disponibles, écran Projets expliqué |
| Tailscale absent | `tailscaled` en mode *userspace*, dans le home (**à prouver**) | tunnel SSH |
| Port inférieur à 1024 | inutile, Relay n'ouvre rien vers l'extérieur | sans objet |
| Pare-feu, réglages de SSH | aucun moyen sans root | l'utilisateur lance le script dans un terminal, sinon l'app montre seulement l'état |

Appartenir au groupe `docker` équivaut à être root. Relay ne s'en sert pas et les tests non plus, sinon
ils ne prouveraient rien pour un utilisateur ordinaire.

## 9. Mises à jour

**Agent.** L'app compare sa version embarquée à celle du VPS et propose la mise à jour.

1. Envoi du binaire, contrôle SHA-256, essai à blanc (`relay-agent self-check`).
2. L'**ancien** binaire lance un superviseur dans une unité systemd temporaire. C'est lui qui
   bascule le lien et redémarre le service : un nouveau binaire qui plante ne peut pas bloquer le retour.
3. Il attend une réponse stable, 30 secondes au plus (15 si l'agent reste muet) : bonne version, tmux
   joignable, sessions toujours là.
4. En cas d'échec, il remet l'ancien lien, redémarre et enregistre la raison, que l'app affiche.

Mesuré sur le serveur de test : 3 secondes pour une mise à jour, 19 pour le retour arrière d'une version qui
plante. Les terminaux restent ouverts dans les deux cas (**constaté**).

Pas de signature en plus du SHA-256 : envoyer un binaire exige un jeton, qui donne déjà un terminal.

**App.** Updater Tauri, signature obligatoire. Vérification au démarrage, toutes les demi-heures et au
retour dans la fenêtre après une veille ; petite fenêtre « Nouvelle mise à jour disponible », installation au
clic, ou en arrière-plan si l'utilisateur l'a choisi : la nouvelle version attend alors le lancement suivant. Les sessions ne craignent rien :
elles vivent sur le VPS. La clé privée de signature n'entre jamais dans le dépôt.

L'app lit `releases/latest/download/latest.json` dans les Releases GitHub, sans compte ni jeton : le
dépôt doit donc être public. GitHub ignore les préversions à cette adresse, c'est pourquoi une 0.x est
publiée comme une version ordinaire. Une version compilée sans clé publique ne cherche rien.

**Signature Apple.** Les versions publiées n'ont pas encore de certificat Apple. Il suffit d'ajouter les
secrets, sans toucher au code :

| Secrets présents sur GitHub | Résultat du workflow |
|---|---|
| Aucun | .dmg sans certificat Apple (signature locale dite *ad hoc*, sans laquelle une app ne démarre pas sur Apple Silicon) |
| Tous | signature Developer ID, notarisation par App Store Connect, ticket agrafé, puis contrôle par `spctl` et `stapler` |
| Une partie seulement | échec avec le nom des secrets manquants, pour ne jamais livrer par erreur une version non signée |

Une étiquette `v…` dépose le .dmg, l'archive de mise à jour et leurs empreintes dans les Releases du
dépôt. Les secrets sont listés dans `docs/fr/publier.md`. Sans certificat, un .dmg téléchargé est bloqué à
la première ouverture, il faut l'autoriser dans Réglages Système, et macOS peut redemander l'accès au
Trousseau après chaque mise à jour. La version compilée sur le Mac n'a pas le premier problème.

## 10. Interface et tests

**Interface.** Références et direction retenue : `DESIGN-REFERENCES.md`. L'interface parle à
une interface `Transport` à deux implémentations : IPC Tauri dans l'app, et un pont de développement
local qui permet de l'ouvrir dans un navigateur sous Linux face au vrai agent. Ce pont est exclu
des versions livrées, et applique la même politique de contenu (CSP) qu'elles.

Tout est rangé sous l'identifiant du serveur : données, onglets, brouillons. L'interface n'en affiche qu'un, mais garde la
liaison avec chacun. Changer de serveur remonte l'écran entier : rien d'un serveur ne peut rester affiché sous un autre.

| Vérifié sous Linux | Vérifié seulement sur un Mac |
|---|---|
| agent complet, vrais tmux, git, claude et codex | compilation de la coque Tauri |
| `relay-client` : SSH, tunnel, onboarding, reprise | Trousseau, fenêtre, menus, raccourcis macOS |
| interface dans Chromium, captures, clavier | rendu dans WebKit, updater, .dmg |
| cœur de l'app iPhone, face aux réponses enregistrées de l'agent | app iPhone, île et liaison épinglée, dans un simulateur |

- La connexion par mot de passe est testée contre un serveur SSH de test écrit en Rust, celle par clé
  contre un vrai OpenSSH.
- Tests de rupture : connexion coupée en plein flux, agent tué, mise à jour défectueuse,
  certificat changé, jeton révoqué, adresse interdite.
- Contrôles de chaque jalon : `cargo fmt`, `clippy -D warnings`, `cargo test`, ESLint, `tsc`, Vitest, build.

## 11. Hypothèses à prouver

| Hypothèse | Jalon | Si elle est fausse |
|---|---|---|
| `tailscaled` en mode userspace, sans root, transmet les connexions entrantes à `127.0.0.1` | premier VPS sans Tailscale | tunnel SSH quand Tailscale manque sur le VPS |
| Le tunnel fonctionne aussi à travers Tailscale SSH | premier essai du Mac | tunnel par l'adresse d'origine du VPS |
| `claude auth login` et `codex login --device-auth` aboutissent depuis un terminal de l'app | premier essai du Mac | connexion guidée dans un terminal SSH ordinaire |
| Agent et tmux aarch64 : compilés, jamais exécutés faute de machine ARM | premier VPS ARM | correctif |
| La coque Mac se compile, démarre et range ses secrets dans le Trousseau (seul `clippy` est passé) | premier essai du Mac | correctif |
| Signature et notarisation automatiques dès que les secrets existent | premier compte Apple | sans effet sur la version non signée |
| Connexion réelle à un compte Codex derrière le relais, et compte Codex autre que celui par défaut | premier essai du Mac | Codex lancé seul pour la connexion |
| Service de Codex quand l'agent tourne sous systemd | premier VPS systemd avec Codex | Codex lancé seul |
| L'app lit les offres par `/usr/bin/curl` sur macOS | premier essai du Mac | client HTTP intégré |
| L'API de stock de Scaleway reste lisible sans jeton (sa documentation en demande un) | à chaque version | stock « inconnu » |
| Les pages de statut gardent leur adresse, leur format et le nom des services suivis (lues le 24/12/2026, `live_services` les relit) | à chaque version | état général de la page, ou « inconnu » |
| Un vrai incident s'affiche comme l'incident passé rejoué dans les tests | premier incident | correctif |
| Connexion à GitHub menée au bout par `gh auth login --web` depuis l'app (les questions posées ont été relevées avec `gh` 2.108.0, sans compte) | premier essai avec un compte GitHub | commande tapée dans un terminal |
| Avis et fusion sur un vrai dépôt, avec règles, file de fusion ou SSO d'organisation (essayés face à un faux `gh`) | premier dépôt d'équipe | correctif ; GitHub reste ouvert d'un clic |
| Reconnexion d'un serveur MCP menée au bout par `mcp login --no-browser` depuis l'app (la commande et son terminal sont testés, pas un vrai compte) | premier essai du Mac | commande tapée dans un terminal |
| Connexion à un vrai compte pour chaque outil du catalogue (installation et premier écran seulement) | au fil des essais | entrée corrigée ou retirée |
| Icône de la barre de menus : rendu, animation, menu, fenêtre fermée puis rouverte (dessins contrôlés sur planche, code vérifié par `clippy`) | premier essai du Mac | correctif |
| Le chat face à un vrai Claude Code et un vrai Codex, depuis l'app et non par l'API | premier essai du Mac | correctif |
| Une image jointe, lue par un vrai Codex et un vrai modèle (Claude Code essayé face à un modèle simulé) | premier essai | correctif ; le chemin peut se taper à la main |
| Dictée avec un vrai compte OpenAI, Groq ou Wispr Flow, et un vrai Whisper (essayée face à de faux services, d'après leur documentation) | premier essai | service corrigé ou retiré |
| Reprise après une vraie limite atteinte, menu de l'outil compris (essayée avec un outil simulé) | première limite d'un vrai compte | reprise à la main |
| Autorisation du micro par macOS pour l'app livrée | premier essai du Mac | enregistrement par le cœur Rust |
| Protection d'un vrai VPS chez un hébergeur, depuis l'app (le script est essayé sur de vrais Debian 12 et 13, Ubuntu 22.04 et 24.04 en conteneurs) | premier VPS neuf | correctif ; le retour arrière limite le risque |
| iOS accepte le certificat épinglé à travers le vrai tunnel de Tailscale (prouvé dans un simulateur, vers une adresse de sa plage) | premier iPhone | exception réseau plus large, l'empreinte reste exigée |
| Envois réels d'Apple : île app fermée, notifications chiffrées, relance avant huit heures (essayés face à un faux service local) | premier iPhone signé | île tenue par l'app ouverte seulement |
| Une équipe de vrais agents, du partage à la réunion des branches (outils et consignes reçus par les vrais Claude Code et Codex, face à un modèle simulé) | premier essai | consignes revues |
| Une session d'équipe Codex rouverte retrouve ses outils | premier essai | nouvelle session |
| Commit relu dans un vrai projet, avec ses outils de contrôle (Husky, pre-commit), Git LFS ou une signature GPG | premier essai | commit au terminal |
| Une app en développement sur un vrai iPhone, en réseau mobile (essayée dans un simulateur, à travers un faux agent) | premier essai | plusieurs connexions par WebSocket |
| Tâches programmées avec de vrais Claude Code et Codex, sur plusieurs jours (essayées avec un faux Claude Code) | premier essai | correctif ; la demande se lance à la main |
| Retour en arrière avec de vrais agents et sur de gros dépôts (essayé avec des outils simulés et de vrais dépôts) | premier essai | retour par Git |
| Recherche sur des mois de vrais journaux : durée de lecture dans le budget de 3 s | premier essai | index |
| Un ticket confié sur un vrai dépôt, jusqu'à la pull request (essayé face à un faux `gh`) | premier essai | consigne revue |
| Panneau de la barre de menus à la main : clics, accents et collage, deux écrans, image jointe, première dictée, VoiceOver, brouillon vers la grande fenêtre (ouverture, Échap et plein écran constatés sur un Mac de GitHub) | premier essai du Mac | correctif |
| Mains libres sur un vrai iPhone : micro et silence en voiture, Bluetooth, appel entrant, voix, proximité, retour après verrouillage | premier iPhone | réglages du silence et du son revus |
| Siri sur un vrai iPhone, verrouillé compris | premier iPhone | commandes à déverrouillage |
| Le groupe d'apps partage le Trousseau avec les extensions | premier iPhone signé | groupe de Trousseau déclaré |
| Signature et envoi à TestFlight par `ios-release.yml` | premier lancement du workflow | Xcode Cloud, qui marche |
| Conversation continuée entre deux vrais abonnements, après une vraie limite atteinte (essayé avec les vrais outils face à un modèle simulé) | premier essai avec deux comptes | reprendre dans une nouvelle conversation |

Limites connues du chat avec Codex :

- relancé à la main dans le shell, Codex n'est pas suivi : il faut le quitter, puis rouvrir la session ;
- la commande de reprise que Codex affiche en quittant vise la socket du relais, supprimée avec lui ;
- vérifié avec Codex 0.180.0 seulement ; un changement de conversation par une voie que Codex n'annonce
  pas aujourd'hui ne serait pas vu.

Prouvé au jalon 1, le 22/12/2026 :

| Hypothèse | Preuve |
|---|---|
| Instantané puis direct sans trou ni doublon | 80 captures en plein flux sur 80 ; écrans de Claude Code et de Codex restitués à l'identique ; tests automatiques avec coupure et plantage |
| `relay-tmux.service` survit au redémarrage de l'agent | agent tué par `kill -9` : même serveur tmux, vrai Claude Code intact |
| Statusline passée par `--settings` | limites 5 h et 7 j reçues dès l'ouverture ; statusline personnelle toujours affichée |
| tmux statique pour x86_64 et aarch64 | compilé avec zig, 1,3 Mo ; exécuté sur x86_64 seulement |
| Reprise après redémarrage du VPS | simulé en arrêtant les deux services : conversations Claude Code et Codex reprises |
| La montre réveille l'iPhone et obtient une réponse à temps | 0.5 | le message attend et part plus tard ; les demandes se traitent sur l'iPhone |
| Apple accorde le droit CarPlay des apps vocales | 0.5 | la scène reste inactive, l'iPhone n'est pas touché |

## 12. Après la V1 : ce qui est déjà prêt

- **iPad** : même code, mise en page à concevoir.
- **Windows** : `relay-client` ne dépend pas de macOS ; seul le stockage des secrets change.
- **Modification des MCP** : nouvelles routes et `capabilities`, sans rupture.

Rien de cette liste n'est codé.
