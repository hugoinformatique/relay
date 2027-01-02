# Changelog

## Unreleased

### Ajouté / Added

- Merja en anglais et en arabe : app Mac et Windows, iPhone, Apple Watch, widgets et Siri. L'app s'ouvre dans la langue du système,
  ou en anglais si elle ne la parle pas. Mac et Windows : Réglages, Langue. iPhone : les réglages d'iOS pour Merja. En arabe, tout se
  lit de droite à gauche, sauf le code, les chemins et le terminal. Pas encore essayée dans ces langues sur un vrai appareil.
  / Merja in English and Arabic: Mac and Windows app, iPhone, Apple Watch, widgets and Siri. The app opens in the system language, or
  in English when it doesn't speak it. Mac and Windows: Settings, Language. iPhone: iOS settings for Merja. In Arabic, everything reads
  from right to left, except code, paths and the terminal. Not yet tried in these languages on a real device.
- Agent : il répond en français ou en anglais, selon l'app qui l'appelle (`Accept-Language`), et garde la dernière langue pour ce qu'il
  écrit plus tard. Une app en arabe reçoit l'anglais.
  / Agent: it answers in French or English, depending on the app that calls it (`Accept-Language`), and keeps the last language for what
  it writes later. An app in Arabic gets English.

### Corrigé / Fixed

- App Windows : le panneau de la zone de notification dépassait l'écran d'un point, à cause de la bordure invisible de la fenêtre.
  / Windows app: the notification area panel went one pixel past the screen, because of the window's invisible border.

## 1.3.0, 29/12/2026

### Ajouté / Added

- iPhone : configurer un serveur Linux sans ordinateur. L'app propose les machines trouvées sur le Wi-Fi et Tailscale, ou prend une
  adresse IP, se connecte en SSH, installe l'agent après avoir vérifié sa signature, puis se relie seule. Le mot de passe n'est pas
  enregistré.
  / iPhone: set up a Linux server without a computer. The app offers the machines found on Wi-Fi and Tailscale, or takes an IP address,
  connects over SSH, installs the agent after checking its signature, then links by itself. The password is not saved.

### Corrigé / Fixed

- App Mac et Windows : juste après l'ouverture, le menu « Nouvelle session » annonçait un outil installé comme « à installer » et menait
  aux réglages.
  / Mac and Windows app: right after opening, the new session menu showed an installed tool as "to install" and led to the settings.

## 1.2.0, 29/12/2026

### Ajouté / Added

- App Windows : installateur sans droits d'administrateur, secrets dans le Gestionnaire d'identification, icône et panneau
  dans la zone de notification, copier et coller dans le terminal, mise à jour posée au redémarrage ou en quittant. Essayée sur des
  Windows de GitHub face à un vrai Ubuntu, pas encore utilisée à la main sur un PC.
  / Windows app: installer without administrator rights, secrets in the Credential Manager, icon and panel in the
  notification area, copy and paste in the terminal, update applied on restart or when quitting. Tried on GitHub Windows machines
  against a real Ubuntu, not yet used by hand on a PC.

## 1.1.1, 29/12/2026

### Corrigé / Fixed

- Agent : un sous-agent de Claude Code coupé pendant que l'agent principal travaille ne reste plus affiché « en cours ». La session
  peut de nouveau être annoncée terminée sur l'iPhone.
  / Agent: a Claude Code subagent stopped while the main agent is working no longer stays shown as running. The session can be
  announced as finished on the iPhone again.

## 1.1.0, 29/12/2026

### Ajouté / Added

- Captures d'écran : Claude Code les lit en plus petit avec Opus et Sonnet, et Codex pour celles d'un téléphone. Un écran inchangé n'est pas
  renvoyé. L'IA peut demander la pleine taille, le fichier et vos propres images ne sont pas touchés. Un réglage le coupe, sur Mac et iPhone.
  / Screenshots: Claude Code reads them smaller with Opus and Sonnet, and Codex does for phone ones. An unchanged screen is not sent again.
  The AI can ask for the full size, the file and your own images are left alone. A setting turns it off, on Mac and iPhone.
- Projet, sur Mac et iPhone : ce qu'une session pèse avant tout travail (consignes, skills, serveurs MCP), avec ce qui est mesuré, estimé ou
  inconnu. Un serveur MCP ou une skill se coupe pour un projet et se rétablit, sans toucher à vos réglages. Claude Code et Codex ; Mistral
  Vibe pour les skills.
  / Project, on Mac and iPhone: what a session weighs before any work (instructions, skills, MCP servers), telling measured, estimated and
  unknown apart. An MCP server or a skill can be turned off for one project and back on, without touching your settings. Claude Code and
  Codex; Mistral Vibe for skills.
- PDF joints : l'agent en tire le texte et le donne à l'IA avec l'original, pour tous les outils. Un scan ou un PDF illisible part seul,
  et c'est dit. Essayé avec Claude Code, Codex et Vibe ; Gemini CLI reste à prouver.
  / Attached PDFs: the agent extracts their text and hands it to the AI along with the original, for every tool. A scan or an unreadable
  PDF goes alone, and it is said. Tried with Claude Code, Codex and Vibe; Gemini CLI still to be proven.
- Mac et iPhone : continuer une conversation dans une nouvelle session, avec la même IA ou une autre, à partir d'une reprise écrite par
  l'agent et relue par vous. Dans une longue conversation, une demande sans rapport est proposée à part, déjà rédigée.
  / Mac and iPhone: carry a conversation on in a new session, with the same AI or another one, from a recap written by the agent and read
  over by you. In a long conversation, an unrelated request is offered apart, already written.
- Nouvelle session, tâches programmées, tickets confiés et équipes : choix du modèle et de la réflexion de l'IA. Merja conseille un niveau
  d'après votre demande, avec la raison en une ligne. Un réglage déjà enregistré dans l'outil reste choisi, et le conseil s'affiche à côté.
  Claude Code, Codex et Mistral Vibe ; Gemini CLI n'a que le choix du modèle.
  / New session, scheduled tasks, handed-over issues and teams: choose the model and the AI's reasoning. Merja advises a level from your
  request, with the reason in one line. A setting already saved in the tool stays selected, with the advice beside it. Claude Code, Codex
  and Mistral Vibe; Gemini CLI only has the choice of model.
- Conversation : le niveau en cours s'affiche et se change, sans toucher à vos réglages avec Claude Code et Codex. Mistral Vibe
  l'enregistre aussi pour la suite : l'app demande avant.
  / Conversation: the current level is shown and can be changed, without touching your settings with Claude Code and Codex. Mistral Vibe
  also saves it for later: the app asks first.
- Un agent qui attend les contrôles d'une pull request, un port, une autre session ou une commande longue rend la main au lieu de boucler :
  Merja surveille et lui écrit quand c'est prêt. L'attente se voit et s'arrête sur le Mac et l'iPhone. Claude Code, Codex et Mistral Vibe ;
  Gemini CLI à prouver.
  / An agent waiting for a pull request's checks, a port, another session or a long command ends its turn instead of looping: Merja watches
  and writes to it when it is ready. The wait can be seen and stopped on Mac and iPhone. Claude Code, Codex and Mistral Vibe; Gemini CLI to be
  proven.
- Preuve de fin, dans l'agent et les apps Mac et iPhone. Après une modification du code, il dit quels tests, types, lint et build ont vraiment tourné depuis, d'après les codes
  de sortie notés par l'outil, et sait lui demander de lancer ce qui manque (capacité `sessions.proofs`). Une ligne sous la dernière réponse le montre,
  avec le détail et un bouton **Lancer les contrôles**. Gemini CLI et le rendu sur un vrai iPhone à prouver.
  / Proof of completion, in the agent and the Mac and iPhone apps. After a code change, it tells which tests, types, lint and build really ran since, from the exit codes the tool
  recorded, and can ask it to run what is missing (`sessions.proofs` capability). A line under the last reply shows it,
  with the detail and a **Lancer les contrôles** (run the checks) button. Gemini CLI and the display on a real iPhone to be proven.
- Codex et Mistral Vibe : tests et builds rendus en bref par `via-merja`, journal complet dans un fichier, code de sortie conservé.
  / Codex and Mistral Vibe: tests and builds shortened by `via-merja`, full log in a file, exit code kept.
- Mac : une nouvelle session accepte une première demande.
  / Mac: a new session accepts a first request.

### Corrigé / Fixed

- Conversation Mistral Vibe : la sortie des commandes terminées s'affiche.
  / Mistral Vibe conversation: the output of finished commands is shown.
- Une session Codex qui dirige une équipe retrouve ses outils avec les versions récentes de Codex.
  / A Codex session leading a team has its tools again with recent versions of Codex.

## 0.8.0, 28/12/2026

### Ajouté / Added

- iPhone : les notifications et l'île vivent app fermée sans rien régler. Votre serveur chiffre chaque message, et le relais de Merja le
  signe et le passe à Apple, sans pouvoir le lire ni le garder. Un serveur qui a sa propre clé d'Apple continue de s'en servir.
  / iPhone: notifications and the island work with the app closed, with nothing to set up. Your server encrypts each message, and the Merja
  relay signs it and hands it to Apple, unable to read it or keep it. A server with its own Apple key keeps using it.
- iPhone : une dictée ne part vers un service qu'avec votre accord, demandé une fois par service et repris dans **Réglages**,
  **Dictée**. Sans lui, l'iPhone transcrit seul. L'écran qui relie un serveur dit où vont vos messages, et les réglages mènent à
  l'aide, à la politique de confidentialité et aux conditions d'utilisation.
  / iPhone: a dictation only leaves for a service with your consent, asked once per service and changed in **Réglages** (settings),
  **Dictée** (dictation). Without it, the iPhone transcribes by itself. The screen that links a server says where your messages go,
  and the settings lead to help, the privacy policy and the terms of use.

- iPhone : les réglages montrent aussi le numéro de compilation, pour distinguer deux essais TestFlight d'une même version.
  / iPhone: the settings also show the build number, to tell apart two TestFlight builds of the same version.

### Corrigé / Fixed

- Agent : les images et fichiers joints s'effacent bien après sept jours, même si vous n'en joignez plus d'autres.
  / Agent: attached images and files are now erased after seven days even if you attach no others.
- iPhone : l'écran des sons montre bien vos choix quand vous y revenez. Il pouvait afficher les précédents, puis les remettre.
  / iPhone: the sounds screen shows your choices when you come back to it. It could show the former ones, then put them back.

## 0.7.0, 27/12/2026

### Ajouté / Added

- Mac et iPhone : des sons quand un message part, qu'un agent attend une réponse, termine ou s'arrête sur une erreur. Cinq styles
  créés pour Merja, un volume, et un autre son ou aucun pour chaque moment, dans les réglages. Un seul son à la fois, jamais pour
  un sous-agent. Sur l'iPhone, les notifications prennent le son choisi, au volume de la sonnerie. À prouver sur un vrai iPhone.
  / Mac and iPhone: sounds when a message leaves, when an agent waits for an answer, finishes or stops on an error. Five styles
  made for Merja, a volume, and another sound or none for each moment, in the settings. One sound at a time, never for a
  sub-agent. On the iPhone, notifications take the chosen sound, at ringer volume. Not yet proven on a real iPhone.
- iPhone : l'agent du serveur se met à jour depuis le téléphone, dans **Réglages**, **État du serveur**, et revient à la version
  d'avant de la même façon. L'agent va chercher la version publiée, vérifie sa signature, redémarre, et reprend seul l'ancienne si
  la nouvelle ne tient pas (capacité `agent.release`). À prouver avec une vraie publication.
  / iPhone: the server's agent updates from the phone, in **Réglages** (settings), **État du serveur** (server status), and goes
  back to the previous version the same way. The agent fetches the published version, checks its signature, restarts, and takes
  the former one back by itself if the new one does not hold (`agent.release` capability). Not yet proven with a real release.
- iPhone : ce qui demandait le Mac. Installer et mettre à jour les outils et les assistants, ajouter et connecter un compte ou
  GitHub, choisir et retirer des skills, voir et connecter les serveurs MCP, lire les consignes, ajouter un projet, corriger un
  réglage coûteux, lancer la commande d'administrateur qui manque. Les connexions sont à prouver sur un vrai iPhone.
  / iPhone: what used to require the Mac. Install and update tools and assistants, add and sign in to an account or GitHub, choose
  and remove skills, see and sign in to MCP servers, read instructions, add a project, fix a costly setting, run the missing
  administrator command. Sign-ins not yet proven on a real iPhone.
- Agent : chaque iPhone choisit le son de ses notifications (capacité `push.sounds`).
  / Agent: each iPhone chooses the sound of its notifications (`push.sounds` capability).
- iPhone : trois modes de notification (Toujours, App ouverte, Jamais), dans les réglages, par un appui long sur l'icône et au
  centre de contrôle. L'autorisation d'iOS est demandée au premier lancement. À prouver sur un vrai appareil.
  / iPhone: three notification modes (always, app open, never), in the settings, by long-pressing the icon and in Control
  Center. The iOS permission is requested on first launch. Not yet proven on a real device.
- Mac et iPhone : donner un nom et une note à une copie de travail, ou au dossier principal, depuis son menu. Le nom remplace la
  branche ou le dossier sur sa ligne, ses sessions et ses apps en développement, suit un changement fait ailleurs, et
  « Revenir au nom automatique » l'efface en gardant la note. Agent 0.6.0 ou plus récent.
  / Mac and iPhone: give a name and a note to a working copy, or to the main folder, from its menu. The name replaces the branch or
  the folder on its row, its sessions and its apps in development, follows a change made elsewhere, and "Revenir au nom
  automatique" clears it while keeping the note. Agent 0.6.0 or later.

### Changé / Changed

- iPhone et montre : le nouveau logo remplace la goutte dans l'île, sur l'écran verrouillé, dans les widgets et dans l'app.
  / iPhone and watch: the new logo replaces the drop in the island, on the lock screen, in the widgets and in the app.
- iPhone : le micro reste à côté de « Mettre à la suite » et d'« Envoyer ».
  / iPhone: the microphone stays next to "Mettre à la suite" (queue) and "Envoyer" (send).
- Agent : l'activité en direct de l'iPhone et la montre portent le nom choisi du worktree à la place de son dossier.
  / Agent: the iPhone's live activity and the watch carry the chosen name of the worktree instead of its folder.
- Mac : « Retirer la copie » est dans le menu de la copie, avec « Nom et note ».
  / Mac: "Retirer la copie" (remove the copy) is in the copy's menu, with "Nom et note" (name and note).

### Corrigé / Fixed

- Agent : une question part toujours en notification « urgente », même quand l'activité en direct est affichée. Avant, seule
  l'activité changeait, et rien ne se voyait sous « Ne pas déranger ». L'activité se met à jour sans bruit : un seul son.
  / Agent: a question is always sent as a time-sensitive notification, even while the live activity is shown. Before, only the
  activity changed, and nothing showed under Do Not Disturb. The activity updates silently: one sound only.
- iPhone : une activité en direct qui ne s'ouvre pas dit pourquoi, et une copie de la seule clé de scellement sert de repli au
  Trousseau. Une seule activité par serveur, et une activité balayée n'est pas relancée aussitôt. À prouver sur un vrai appareil.
  / iPhone: a live activity that cannot be opened says why, and a copy of the sealing key alone backs up the Keychain. One
  activity per server, and a swiped-away activity is not restarted right away. Not yet proven on a real device.

## 0.6.0, 27/12/2026

### Ajouté / Added

- Agent : ouvrir une session avec sa première demande, son mode d'autorisation, son modèle et son effort, pour Claude Code, Codex,
  Gemini et Mistral Vibe. La demande n'apparaît ni dans les journaux ni dans la liste des processus.
  / Agent: open a session with its first request, permission mode, model and effort, for Claude Code, Codex, Gemini and Mistral
  Vibe. The request appears neither in the logs nor in the process list.
- Agent, Mac et iPhone : un agent lancé à la main ou par un autre programme est reconnu dans son terminal, avec son compte, son état
  et sa conversation. Lisez-la, écrivez, interrompez et répondez comme dans une session ouverte par Merja.
  / Agent, Mac and iPhone: an agent started by hand or by another program is recognized in its terminal, with its account, state
  and conversation. Read it, write, interrupt and answer as in a session opened by Merja.
- Mode chat pour Mistral Vibe et Gemini. Gemini reste à prouver avec un vrai compte.
  / Chat mode for Mistral Vibe and Gemini. Gemini is not yet proven with a real account.
- Agent : lire l'écran d'un terminal, y écrire du texte et des touches, et fixer sa taille minimale, sans WebSocket.
  / Agent: read a terminal's screen, type text and keys into it, and set its minimum size, without a WebSocket.
- Agent : une session dit ce qu'elle attend (question, autorisation, démarrage) et depuis quand, si son outil est quitté, et les
  événements portent la session modifiée.
  / Agent: a session says what it is waiting for (question, permission, startup) and since when, whether its tool has exited, and
  events carry the changed session.
- Agent : tous les worktrees Git d'un projet, avec pull request, dernière activité et sessions ; un nom et une note pour chacun, une
  couleur par projet.
  / Agent: every Git worktree of a project, with pull request, last activity and sessions; a name and a note for each, a color
  per project.
- Mac et iPhone : les limites de chaque compte Claude se lisent sans session ouverte. À l'ouverture d'une session ou au changement
  de compte, la liste montre ce qu'il reste à chacun, et conseille celui dont le reste serait perdu bientôt.
  / Mac and iPhone: the limits of each Claude account are read without an open session. When opening a session or changing
  account, the list shows what each one has left, and suggests the one whose remainder would soon be lost.
- iPhone : ajouter un compte détecté, renommer un compte, l'oublier. Sur le Mac, renommer un compte.
  / iPhone: add a detected account, rename an account, forget it. On the Mac, rename an account.
- Joindre tout type de fichier à un message, jusqu'à 100 Mo.
  / Attach any type of file to a message, up to 100 MB.
- Mac : revenir à la version précédente de l'agent.
  / Mac: go back to the previous version of the agent.
- Documentation : [piloter l'agent depuis un autre programme](docs/fr/piloter.md).
  / Documentation: [drive the agent from another program](docs/en/driving.md).

### Changé / Changed

- Le projet s'appelle désormais Merja. L'app, l'agent (`merja-agent`), les dossiers, les identifiants et la documentation portent
  ce nom.
  / The project is now called Merja. The app, the agent (`merja-agent`), the folders, the identifiers and the documentation carry
  this name.
- Serveurs déjà installés : la mise à jour déplace les dossiers, garde les terminaux ouverts et les appareils autorisés. Les deux
  services et les fichiers de protection gardent leur ancien nom.
  / Servers already installed: the update moves the folders and keeps open terminals and authorized devices. Both services and the
  protection files keep their former name.
- Mac : les serveurs, les réglages et les secrets de l'app précédente sont repris à la première ouverture. À prouver sur un vrai Mac.
  / Mac: the servers, settings and secrets of the former app are taken over at the first launch. Still to be proven on a real Mac.
- Mac : les projets où une session est ouverte ou une app tourne sont en haut de la barre latérale. Les autres se rangent derrière
  un bouton.
  / Mac: projects with an open session or a running app are at the top of the sidebar. The others are kept behind a button.
- Une copie créée depuis l'app part de la branche principale du dépôt distant, relue juste avant, et refuse un nom déjà pris.
  Si ce dépôt ne répond pas, l'app propose la branche locale.
  / A copy created from the app starts from the main branch of the remote repository, fetched just before, and refuses a name
  already in use. If that repository does not answer, the app offers the local branch.
- Une copie où un programme travaille ne peut plus être supprimée, même s'il a été lancé hors de Merja.
  / A copy where a program is working can no longer be removed, even if it was started outside Merja.
- L'agent installé sur un serveur n'est plus jamais remplacé sans accord, installation comprise.
  / The agent installed on a server is never replaced without consent anymore, setup included.
- Nouveau logo, deux gouttes qui fusionnent : icônes du Mac, de l'iPhone et de l'Apple Watch, et barre de menus. Aux petites
  tailles, les gouttes s'écartent pour rester distinctes.
  / New logo, two merging drops: icons on Mac, iPhone and Apple Watch, and in the menu bar. At small sizes, the drops move apart
  so both stay visible.

### Corrigé / Fixed

- Un téléphone qui ouvrait une session la rétrécissait pour tout le monde : la taille d'avant revient quand il part.
  / A phone opening a session shrank it for everyone: the earlier size comes back when it leaves.
- La question d'approbation d'un dossier des versions récentes de Claude Code est reconnue.
  / The folder approval question of recent Claude Code versions is recognized.

### Rupture / Breaking

- iPhone et Apple Watch : mettez à jour l'app et l'agent ensemble. L'app précédente ne se relie plus à un agent à jour et n'en lit
  plus les notifications. L'identifiant du projet change aussi : compilée avec lui, Merja est une autre app pour iOS, à relier à vos
  serveurs. Avec le même identifiant qu'avant, elle remplace l'ancienne et garde vos serveurs (à prouver).
  / iPhone and Apple Watch: update the app and the agent together. The former app can no longer pair with an updated agent or read its
  notifications. The project identifier changes too: built with it, Merja is another app for iOS, to be connected to your servers.
  With the same identifier as before, it replaces the former one and keeps your servers (to be proven).

## 0.5.0, 26/12/2026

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
- iPhone : conversation mains libres. Merja écoute, envoie après un silence, lit un résumé de la réponse puis réécoute. La
  voix répond aux questions, jamais aux autorisations.
  / iPhone: hands-free conversation. Merja listens, sends after a pause, reads a summary of the reply, then listens again.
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
- Mac : dans une différence, les lignes ajoutées et retirées portent « + » et « − », en plus de la couleur.
  / Mac: in a diff, added and removed lines carry "+" and "−", in addition to the colour.

### Corrigé / Fixed

- iPhone : la barre d'onglets ne reste plus repliée au retour d'une conversation.
  / iPhone: the tab bar no longer stays collapsed when you come back from a conversation.
- iPhone : un appui long sur votre message ouvre toujours le menu de Merja. Celui d'iOS le remplaçait parfois, sans « Revenir
  avant cette demande ».
  / iPhone: a long press on your message always opens Merja's menu. The iOS one sometimes replaced it, without "Revenir avant
  cette demande" (rewind to before this request).
- iPhone : l'écran n'attend plus la réponse d'iOS pour la Dynamic Island. Sur un appareil très occupé, il pouvait se figer.
  / iPhone: the screen no longer waits for iOS to answer about the Dynamic Island. On a very busy device it could freeze.
- Mac et iPhone : une image dans une pull request, un commentaire ou une réponse s'affiche comme un lien. Celles collées sur
  GitHub disparaissaient sans rien dire.
  / Mac and iPhone: an image in a pull request, a comment or a reply shows as a link. The ones pasted on GitHub used to
  disappear silently.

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
  l'outil officiel de GitHub, que Merja installe au besoin.
  / GitHub pull requests of all projects: list, checks, reviews, files and discussion; give a review, merge
  under the repository's rules, have Claude Code or Codex review or fix it. Through `gh`, GitHub's official
  tool, which Merja installs if needed.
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
- `merja-agent pair` affiche ce QR code dans un terminal du serveur : l'iPhone se relie et s'utilise sans le Mac.
  / `merja-agent pair` shows this QR code in a terminal on the server: the iPhone connects and works without the Mac.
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
  dont une session se sert ; à la main, Merja peut fermer les sessions puis les rouvrir.
  / Tool updates by hand or automatic (off by default), leaving alone a tool a session is using; by hand,
  Merja can close the sessions and reopen them.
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
