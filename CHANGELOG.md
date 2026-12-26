# Changelog

## Unreleased

### Ajouté / Added

- Mac et iPhone : tâches programmées. Une demande à Claude Code ou Codex part seule, une fois, certains jours ou chaque mois, app
  fermée ou non. Les autorisations attendent votre réponse.
  / Mac and iPhone: scheduled tasks. A request to Claude Code or Codex leaves by itself, once, on chosen days or every month, app open
  or not. Permission requests wait for your answer.
- Mac et iPhone : demandes enregistrées. Les phrases qui reviennent sont gardées sur le serveur, partout ou pour un projet, et
  s'ajoutent au brouillon depuis la saisie.
  / Mac and iPhone: saved requests. The sentences you keep typing are stored on the server, everywhere or for one project, and are
  added to your draft from the message field.
- Mac et iPhone : résumé du jour. Les conversations, les commits, les passages des tâches et la consommation d'une journée.
  Sur l'iPhone, un rappel quotidien peut la proposer à l'heure choisie.
  / Mac and iPhone: daily summary. The conversations, commits, scheduled runs and usage of one day. On the iPhone, a daily
  reminder can offer it at the time you choose.
- Mac et iPhone : recherche dans les conversations Claude Code et Codex du serveur, puis réouverture de celle choisie. Sur
  le Mac, dans la palette ⌘K (⌘⇧F) ; sur l'iPhone, dans le champ de la page Agents.
  / Mac and iPhone: search in the server's Claude Code and Codex conversations, then reopen the one you pick. On the Mac, in
  the ⌘K palette (⌘⇧F); on the iPhone, in the search field of the Agents page.
- Mac et iPhone : retour en arrière. Vos fichiers reviennent à l'état d'avant une demande, après un aperçu, et ce retour s'annule. La
  conversation ne recule pas.
  / Mac and iPhone: rewind. Your files go back to how they were before a request, after a preview, and that rewind can be undone. The
  conversation does not rewind.
- Mac et iPhone : tickets GitHub. Lisez-les et confiez-en un à un agent, dans une copie du projet, avec la consigne d'ouvrir une pull
  request sans la fusionner.
  / Mac and iPhone: GitHub issues. Read them and hand one to an agent, in a copy of the project, with the instruction to open a pull
  request and not merge it.
- Mac : panneau de la barre de menus. Répondez, écrivez et lancez une demande sans quitter l'application en cours.
  / Mac: menu bar panel. Answer, write and start a request without leaving the app you are in.
- Fenêtre « Quoi de neuf », sur le Mac et l'iPhone : les nouveautés après une mise à jour, puis dans les Réglages. Sur le
  Mac, aussi avant l'installation.
  / "Quoi de neuf" (what's new) window, on the Mac and the iPhone: the new features after an update, then in the Settings.
  On the Mac, also before installing.
- iPhone : conversation mains libres. Relay écoute, envoie après un silence, lit un résumé de la réponse puis réécoute. La
  voix répond aux questions, jamais aux autorisations.
  / iPhone: hands-free conversation. Relay listens, sends after a pause, reads a summary of the reply, then listens again.
  Voice answers questions, never permission requests.
- iPhone : commandes Siri « Demander à un agent » et « Dernière réponse », sans ouvrir l'app.
  / iPhone: Siri commands "Demander à un agent" (ask an agent) and "Dernière réponse" (last reply), without opening the app.
- Apple Watch : parler à un agent depuis le poignet, répondre à ses questions, autoriser ou refuser quand les règles le
  permettent. La montre passe par l'iPhone et ne reçoit aucun jeton. À prouver sur une vraie montre.
  / Apple Watch: talk to an agent from your wrist, answer its questions, allow or refuse when the rules permit. The watch
  goes through the iPhone and receives no token. Not yet proven on a real watch.
- Bouton « Continuer » sur la notification de fin de travail : le message part sans ouvrir l'app.
  / "Continuer" (continue) button on the end-of-work notification: the message is sent without opening the app.
- iPhone : « Montrer à l'agent » ouvre d'abord la capture pour l'annoter. Dessin au doigt, zoom à deux doigts, annulation,
  remarque écrite ou dictée, choix de la session.
  / iPhone: "Montrer à l'agent" (show the agent) first opens the screenshot so you can annotate it. Drawing with a finger,
  two-finger zoom, undo, a typed or dictated note, choice of the session.
- CarPlay : préparé mais inactif tant qu'Apple n'a pas accordé le droit. Choisir une conversation et lui parler en mains
  libres. Aucune autorisation ne se donne en voiture.
  / CarPlay: prepared but inactive until Apple grants the entitlement. Pick a conversation and talk to it hands-free. Nothing
  can be approved in the car.

### Changé / Changed

- Mac : un clic sur l'icône de la barre de menus ouvre le panneau. Son menu, au clic droit, ne liste plus les sessions.
  / Mac: clicking the menu bar icon opens the panel. Its menu, on right-click, no longer lists sessions.

### Corrigé / Fixed

- iPhone : la barre d'onglets ne reste plus repliée au retour d'une conversation.
  / iPhone: the tab bar no longer stays collapsed when you come back from a conversation.

## 0.4.0, 26/12/2026

### Ajouté / Added

- Images dans le chat, sur le Mac et l'iPhone : bouton, collage, dépôt ou appareil photo, dix par message. Sur le Mac,
  une image se colle aussi dans un terminal.
  / Images in the chat, on the Mac and the iPhone: button, paste, drop or camera, ten per message. On the Mac, an image
  can also be pasted into a terminal.
- Mac : plusieurs serveurs. Le menu en haut de la barre latérale passe de l'un à l'autre et compte ce qui vous attend
  ailleurs.
  / Mac: several servers. The menu at the top of the sidebar switches between them and counts what is waiting for you
  elsewhere.
- Dictée, sur le Mac (⌘D) et l'iPhone : la voix devient un texte à relire, par OpenAI, Groq, Wispr Flow ou votre propre
  Whisper. Sans service, l'iPhone transcrit seul.
  / Dictation, on the Mac (⌘D) and the iPhone: your voice becomes text to review, through OpenAI, Groq, Wispr Flow or your
  own Whisper. Without a service, the iPhone transcribes by itself.
- Demandes à la suite, sur le Mac (⌘Entrée) et l'iPhone : elles partent une à une quand l'agent a fini la précédente, app
  fermée ou non. À la limite du compte, le travail reprend tout seul à son retour.
  / Follow-up requests, on the Mac (⌘Enter) and the iPhone: they leave one by one once the agent is done with the previous
  one, app open or not. When the account hits its limit, the work resumes by itself when it is back.
- Une copie de travail par agent, sur le Mac et l'iPhone : une session s'ouvre dans son propre worktree, sur sa branche. Et des
  équipes : un agent en lance d'autres, chacun dans sa copie, puis relit et réunit leur travail.
  / One working copy per agent, on the Mac and the iPhone: a session opens in its own worktree, on its own branch. And teams:
  an agent starts others, each in its own copy, then reviews their work and brings it together.
- Relire et enregistrer, sur le Mac et l'iPhone : ce que l'agent a changé, fichier par fichier, puis un commit avec ce que vous
  avez lu. Les contrôles du projet s'appliquent.
  / Review and commit, on the Mac and the iPhone: what the agent changed, file by file, then a commit with what you have read.
  The project's own checks apply.
- iPhone : l'app qu'un agent est en train de coder s'ouvre depuis sa conversation ou son projet, sans la rendre publique.
  Une capture de la page se joint au message d'un toucher.
  / iPhone: the app an agent is building opens from its conversation or its project, without making it public. A capture of
  the page joins your message in one tap.

## 0.3.0, 25/12/2026

### Ajouté / Added

- iPhone : le serveur se présente de lui-même sur l'écran d'accueil, par Tailscale. Un toucher suffit pour le relier.
  / iPhone: the server introduces itself on the welcome screen, through Tailscale. One tap connects it.
- iPhone : une nouvelle version s'annonce à l'ouverture de l'app et ouvre TestFlight.
  / iPhone: a new version is announced when the app opens, and opens TestFlight.

### Changé / Changed

- Mac : une recherche de mise à jour sans réponse dit mieux pourquoi. La configuration d'un serveur se termine en
  rappelant l'app iPhone.
  / Mac: an update check without an answer explains why more clearly. Setting up a server now ends with a reminder about
  the iPhone app.

## 0.2.1, 25/12/2026

Première version à télécharger dans les Releases. La 0.2.0 n'a jamais été publiée : sa compilation s'arrêtait avant la
signature des mises à jour. / First version to download from the Releases. 0.2.0 was never published: its build stopped
before signing the updates.

### Ajouté / Added

- Licence Apache 2.0, licences des composants embarqués dans l'app, `SECURITY.md` et `CONTRIBUTING.md`.
  / Apache License 2.0, licences of the included components shipped with the app, `SECURITY.md` and
  `CONTRIBUTING.md`.
- L'app publiée cherche ses mises à jour dans les Releases GitHub.
  / The published app looks for its updates in the GitHub Releases.
- Mise à jour de l'app : recherche toutes les demi-heures, petite fenêtre, installation automatique au choix.
  / App update: check every half hour, small window, optional automatic installation.
- Icône animée dans la barre de menus : au travail, réponse attendue, terminé, avec le menu des sessions.
  / Animated menu bar icon: at work, answer needed, finished, with a menu of the sessions.
- Dossier à approuver depuis le chat, avec un réglage pour toujours accepter.
  / Folder approval from the chat, with a setting to always accept.
- Sous-agents affichés sous leur session dans la barre latérale.
  / Subagents shown under their session in the sidebar.
- Dessin des branches Git à côté de la session et sur la page du projet.
  / Drawing of the Git branches next to the session and on the project page.
- Compte utilisé et limites des 5 heures et des 7 jours sous chaque session Claude Code ou Codex.
  / Account in use, with its 5-hour and 7-day limits, under each Claude Code or Codex session.
- Compte conseillé à l'ouverture d'une session, avec la raison.
  / Recommended account when opening a session, with the reason.
- Limite atteinte : continuer la même conversation avec un autre compte.
  / Limit reached: continue the same conversation with another account.
- Apps en développement de chaque projet et de chaque worktree : un bouton avec le port les ouvre dans le
  navigateur du Mac, à travers SSH.
  / Apps in development of each project and worktree: a button with the port opens them in the Mac's
  browser, through SSH.
- Protection du serveur pendant la configuration et dans les réglages : connexion par clé seulement, pare-feu,
  bannissement, mises à jour de sécurité. Retour arrière automatique si l'accès est perdu. Debian et Ubuntu.
  / Server protection during the setup and in the settings: keys only, firewall, bans, security updates. Goes back
  by itself if access is lost. Debian and Ubuntu.
- Pull requests GitHub de tous les projets : liste, vérifications, relectures, fichiers et discussion ; donner un
  avis, fusionner selon les règles du dépôt, faire relire ou corriger par Claude Code ou Codex. Par `gh`,
  l'outil officiel de GitHub, que Relay installe au besoin.
  / GitHub pull requests of all projects: list, checks, reviews, files and discussion; give a review, merge
  under the repository's rules, have Claude Code or Codex review or fix it. Through `gh`, GitHub's official
  tool, which Relay installs if needed.
- État des services : les pages de statut officielles des fournisseurs d'IA installés et de GitHub, lues par
  l'app. Un bandeau prévient quand l'outil de la session affichée est touché par un incident.
  / Status of the services: the official status pages of the installed AI vendors and of GitHub, read by the
  app. A banner warns when the tool of the session on screen is affected by an incident.

- App iPhone, en test interne : suivre et gérer les sessions, conversation, terminal, projets, pull requests et
  consommation. Une autorisation se donne ou se refuse d'un glissement.
  / iPhone app, in internal testing: follow and manage sessions, conversation, terminal, projects, pull requests and
  usage. A permission is given or refused with a slide.
- Dynamic Island, écran verrouillé, widgets, centre de contrôle et Siri : ce que font les agents, et la réponse à
  une demande sans ouvrir l'app.
  / Dynamic Island, Lock Screen, widgets, Control Center and Siri: what the agents are doing, and the answer to a
  request without opening the app.
- Le serveur prévient lui-même l'iPhone par Apple, avec un contenu chiffré qu'Apple ne peut pas lire. Il faut la
  clé d'envoi d'un compte développeur.
  / The server notifies the iPhone through Apple by itself, with encrypted content Apple cannot read. It needs the
  push key of a developer account.
- « Ajouter un iPhone » dans les appareils autorisés : un QR code à usage unique, valable cinq minutes.
  / “Ajouter un iPhone” in the authorised devices: a single-use QR code, valid for five minutes.
- `relay-agent pair` affiche ce QR code dans un terminal du serveur : l'iPhone se relie et s'utilise sans le Mac.
  / `relay-agent pair` shows this QR code in a terminal on the server: the iPhone connects and works without the Mac.
- Projet iPhone prêt pour Xcode Cloud : versions des paquets figées, équipe et plugin réglés par un script.
  / iPhone project ready for Xcode Cloud: pinned package versions, team and plugin set by a script.

### Modifié / Changed

- Fermer la fenêtre ne quitte plus l'app : l'icône de la barre de menus reste. ⌘Q quitte.
  / Closing the window no longer quits the app: the menu bar icon stays. ⌘Q quits.

### Corrigé / Fixed

- Un changement annoncé par le serveur pendant la première lecture d'une liste n'est plus perdu.
  / A change announced by the server while a list was first being read is no longer lost.
- Un tmux resté bloqué pendant son arrêt est remplacé, au lieu d'empêcher toute nouvelle session.
  / A tmux stuck while stopping is replaced, instead of preventing any new session.
- Un sous-agent coupé par la fermeture de l'outil n'est plus affiché au travail après la réouverture.
  / A subagent cut off when the tool closed is no longer shown at work after reopening.
- Codex s'ouvre même quand son service en arrière-plan refuse de démarrer.
  / Codex opens even when its background service refuses to start.
- La palette ne cherche plus dans les identifiants internes : taper un port n'ouvre plus un projet ou une session.
  / The palette no longer searches internal identifiers: typing a port no longer opens a project or a session.
- La dernière ligne de la barre latérale, une fois choisie, rejoint le contenu sans encoche au bas de la fenêtre.
  / The last row of the sidebar, once selected, joins the content without a notch at the bottom of the window.

## 0.1.0, 23/12/2026

### Ajouté / Added

- Agent complet : terminaux persistants avec reprise exacte, projets Git, Claude Code et Codex, comptes,
  consommation, lecture des MCP, skills et consignes, appareils, mise à jour avec retour arrière.
  / Full agent: persistent terminals with exact resume, Git projects, Claude Code and Codex, accounts,
  usage, read-only MCP, skills and instructions, devices, self-update with rollback.
- API `/v1` et contrat OpenAPI. / `/v1` API and OpenAPI contract.
- Agent : bibliothèque de skills depuis des dépôts GitHub publics, avec aperçu avant installation,
  mise à jour et retrait. / Agent: skill library from public GitHub repositories, with preview before
  install, update and removal.
- Installation et désinstallation sans root, avec ou sans systemd. / Install and uninstall without root,
  with or without systemd.
- tmux 3.8a statique embarqué. / Embedded static tmux 3.8a.
- App Mac, configuration guidée : connexion SSH, clé dédiée, Tailscale ou tunnel, installation de l'agent
  après accord, outils IA, vérification réelle, reprise après abandon.
  / Mac app, guided setup: SSH login, dedicated key, Tailscale or tunnel, agent installation after
  consent, AI tools, real check, resume after leaving.
- Compilation sur le Mac en une commande. / One-command build on the Mac.
- Apparence au choix : comme le Mac, claire ou sombre. / Appearance setting: same as the Mac, light or dark.
- Fenêtre principale : onglets, terminaux avec reprise exacte, recherche, palette, raccourcis.
  / Main window: tabs, terminals with exact resume, search, palette, shortcuts.
- Projets : état Git, branches, commits, création et clonage.
  / Projects: Git status, branches, commits, creation and cloning.
- Consommation par compte et par session, lecture des MCP, skills et consignes.
  / Usage per account and session, read-only MCP, skills and instructions.
- Mises à jour signées de l'app et mise à jour de l'agent sans couper les sessions.
  / Signed app updates, and agent updates that keep sessions open.
- Workflows GitHub pour les contrôles et le .dmg. / GitHub workflows for checks and the .dmg.
- Serveur incomplet : l'app montre la commande `sudo` qui garde les sessions à la déconnexion et installe
  Git ou curl s'ils manquent, puis ouvre un terminal pour la lancer.
  / Incomplete server: the app shows the `sudo` command that keeps sessions after logout and installs Git
  or curl when missing, then opens a terminal to run it.
- Mode chat pour Claude Code et Codex, à côté du terminal et sur la même session : étapes, fichiers
  modifiés, sous-agents, commandes de l'outil, réponses aux questions, autorisations et plans.
  / Chat mode for Claude Code and Codex, next to the terminal and on the same session: steps, changed
  files, subagents, tool commands, answers to questions, approvals and plans.
- Les sessions qui attendent une réponse sont signalées dans la barre latérale.
  / Sessions waiting for an answer are flagged in the sidebar.
- Consommation par projet, dans Consommation, sur la page du projet et à côté de ses sessions.
  / Usage per project, in Usage, on the project page and next to its sessions.

- Outil quitté : le chat le signale, n'envoie plus rien au shell et propose de rouvrir la conversation.
  / Tool closed: the chat says so, sends nothing to the shell and offers to reopen the conversation.

- Accueil : VPS, machine à soi ou aide au choix. Le conseil donne une taille, puis des offres réelles
  avec leur stock quand l'hébergeur le publie. / Setup: VPS, own machine or help choosing. The advice
  gives a size, then real offers with their stock when the provider publishes it.
- « Consommer moins » : part relue du cache, réglages coûteux à rétablir d'un clic, habitudes mesurées ;
  dans une longue conversation, résumer ou repartir à neuf. / "Consommer moins" (use less): share read
  from the cache, costly settings restored in one click, measured habits; in a long conversation,
  summarise or start fresh.
- Écran Skills : skills conseillées, banques GitHub, aperçu avant installation, mise à jour et retrait.
  / Skills screen: suggested skills, GitHub banks, preview before install, update and removal.
- Autres outils IA : des outils d'autres éditeurs s'installent depuis les réglages et s'ouvrent dans un
  terminal, sans chat ni consommation. / Other AI tools: tools from other vendors are installed from the
  settings and open in a terminal, without chat or usage.
- Mises à jour des outils à la main ou automatiques (réglage coupé par défaut), sans toucher à un outil
  dont une session se sert ; à la main, Relay peut fermer les sessions puis les rouvrir.
  / Tool updates by hand or automatic (off by default), leaving alone a tool a session is using; by hand,
  Relay can close the sessions and reopen them.
- Alerte dans les 3 derniers jours avant l'expiration annoncée par Claude Code, avec « Se reconnecter ».
  / Warning in the last 3 days before the expiry announced by Claude Code, with "Se reconnecter" (sign in
  again).
- État réel des serveurs MCP, « Vérifier maintenant » et reconnexion dans un terminal.
  / Real state of MCP servers, "Vérifier maintenant" (check now) and sign-in from a terminal.

### Changements / Changed

- « MCP et skills » devient « MCP et consignes » : les skills ont leur écran.
  / "MCP et skills" becomes "MCP et consignes" (MCP and instructions): skills have their own screen.
- Interface refaite en Liquid Glass : fenêtre en verre natif sur macOS 26 et suivants, translucide avant,
  barre latérale et commandes flottantes, onboarding sur une plaque de verre. Parcours inchangés.
  / Interface redone in Liquid Glass: native glass window on macOS 26 and later, translucent before,
  floating sidebar and controls, setup on a glass sheet. Same steps as before.
- Matière plus liquide : contours et filets retirés, sélection qui coule d'une ligne à l'autre, session
  qui s'ouvre en goutte, étapes et sous-agents reliés par un même courant. L'anneau de focus n'apparaît
  plus qu'au clavier.
  / More fluid material: outlines and rules removed, a selection that flows from row to row, sessions that
  open as a drop, steps and subagents linked by a single stream. The focus ring now only shows when using
  the keyboard.

### Corrections / Fixes

- Le démarrage de tmux est redemandé s'il se perd, par exemple juste après l'arrêt d'un ancien serveur.
  / Starting tmux is asked again when it gets lost, for example right after an old server stops.
- La version d'un outil mis à jour s'affiche tout de suite, même si elle était relue au même moment.
  / An updated tool's version shows at once, even if it was being read at the same moment.
- Une opération qui dépasse son délai s'arrête avec tous les programmes qu'elle a lancés.
  / An operation that runs past its time limit is stopped along with every program it started.
- Le tmux embarqué passe avant celui du système : le serveur tmux 3.5a de Debian 13 plante parfois et
  ferme toutes les sessions. / The embedded tmux comes before the system one: the tmux 3.5a server of
  Debian 13 sometimes crashes and closes every session.
- Une mise à jour de l'agent ne remplace pas le tmux dont des sessions ouvertes dépendent.
  / An agent update does not replace the tmux that open sessions depend on.
- Un serveur surchargé ne fait plus passer les sessions pour perdues.
  / An overloaded server no longer makes sessions look lost.
- La vérification finale ne signale plus de lignes manquantes à tort.
  / The final check no longer reports missing lines by mistake.
- L'état de connexion d'un compte se met à jour en quelques secondes après une reconnexion, au lieu d'une
  minute. / An account's sign-in state updates within seconds after signing in again, instead of a minute.

### Sécurité / Security

- Le jeton et la clé SSH ne partent que vers le serveur dont l'identité est rangée avec eux dans le
  Trousseau. / The token and SSH key only go to the server whose identity is stored with them in the
  Keychain.
- Un serveur connu de `ssh` qui présente une identité d'un autre type est refusé.
  / A server known to `ssh` that shows an identity of another type is refused.
- `authorized_keys` est réécrit d'un bloc, sans perdre les lignes d'un autre encodage.
  / `authorized_keys` is replaced in one step and keeps lines in other encodings.
- Un texte collé ne peut plus fermer le collage et lancer une commande.
  / Pasted text can no longer end the paste and run a command.
