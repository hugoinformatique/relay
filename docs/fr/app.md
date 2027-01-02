# L'app Mac

[English](../en/app.md) · [Index](README.md) · [L'agent](agent.md) · [Architecture](../../ARCHITECTURE.md)

**À savoir :** l'app est écrite et testée sous Linux, avec le vrai agent et l'interface dans Chromium. Elle
a été compilée et lancée sur un MacBook Air M1 le 23/12/2026, jusqu'au bout de la configuration d'un
serveur Debian 13 neuf. Le reste n'a pas encore été essayé sur un Mac. L'app parle français, anglais et arabe, voir
[Langue](#langue) ; l'anglais et l'arabe n'ont été essayés que dans le pont de développement sous Linux, à prouver sur un
Mac et un PC.

L'interface est en verre : celui de macOS 26 et suivants (Liquid Glass), une fenêtre translucide avant.
Elle redevient opaque si « Réduire la transparence » ou « Augmenter le contraste » est activé.

## Compiler sur un Mac

macOS 13 ou plus récent. Le script vérifie le reste et indique la commande d'installation de ce qui
manque : outils Apple (`xcode-select --install`), Rust, Node.js 22.

```bash
./scripts/build-mac.sh --check   # vérifie seulement
./scripts/build-mac.sh           # compile, puis montre Merja.app dans le Finder
```

Les deux agents Linux doivent être dans `dist/agent/`. Ils se compilent sous Linux avec
`scripts/build-agent.sh` et ne sont pas dans Git : copier le dossier du projet avec eux.

Sans certificat Apple, l'app s'ouvre sur le Mac qui l'a compilée. Après une nouvelle compilation, macOS
peut redemander l'accès au Trousseau.

## Configurer un serveur

La première question est « Où vivront vos projets ? ».

- **Sur un VPS** : vous en avez déjà un, l'app demande son adresse.
- **Sur une machine à moi** : l'app demande où elle se trouve et si Tailscale est installé, puis donne
  les commandes à y coller. Elle doit tourner sous Linux. Un Mac ne peut pas encore servir de serveur.
- **Je ne sais pas** : voir [Choisir un VPS](#choisir-un-vps).

Ensuite :

1. **Connexion** : adresse et utilisateur. Coller la commande `ssh` de l'hébergeur fonctionne aussi. Le mot
   de passe ne sert qu'une fois, pour déposer une clé SSH propre à Merja.
2. **Réseau** : Tailscale s'il est présent des deux côtés, sinon un tunnel SSH.
3. **Agent** : chaque commande est affichée avant l'accord. S'il manque un réglage ou un programme au
   serveur, l'app montre la commande `sudo` à lancer et ouvre un terminal pour la taper. Si une autre version de
   l'agent est déjà en place, l'app montre les deux et ne la remplace qu'avec votre accord.
4. **Sécurité** : l'app montre ce qui protège déjà le serveur et propose de poser le reste. Voir
   [Protéger le serveur](#protéger-le-serveur). Étape facultative.
5. **Outils IA** : Claude Code et Codex, installés et connectés dans un vrai terminal. Étape facultative.
6. **Vérification** : une session est créée, coupée puis reprise.

Fermer l'app en cours de route ne perd rien, elle reprend à la bonne étape.

### Ajouter d'autres serveurs

Le nom du serveur, en haut de la barre latérale, ouvre la liste de vos serveurs. « Ajouter un serveur » lance la même
configuration ; « Revenir à… » en sort, et la liste garde la configuration commencée. ⌘K propose aussi de changer de
serveur.

- L'app reste reliée à tous vos serveurs. Un nombre à côté du nom compte les sessions qui vous attendent sur les autres.
- Les notifications et la [barre de menus](#dans-la-barre-de-menus) couvrent tous les serveurs. Un clic sur une
  notification ouvre la session, sur le bon.
- Chaque serveur garde ses onglets, ses réglages, ses comptes et ses skills.

### Choisir un VPS

Quelques mots sur vos projets, leur nombre et leurs besoins donnent une taille de mémoire. La description
est lue sur le Mac, par simple recherche de mots : elle n'est envoyée nulle part. La taille est une
estimation de Merja, à partir de deux repères officiels : 4 Go au minimum pour Claude Code, 8 Go
conseillés pour Codex.

L'app montre ensuite des offres réelles.

- **Stock** : lu en direct chez OVHcloud et Scaleway, les seuls des hébergeurs comparés à le publier sans
  compte. Pour les autres, l'app écrit « Stock à vérifier sur le site ».
- **Prix** : TTC, lu en direct chez OVHcloud. Ailleurs, c'est un relevé daté ; au bout de 90 jours, l'app
  ne l'affiche plus.
- **Ordre** : du moins cher au plus cher, hors promotion, les offres épuisées à la fin. Un lien rémunéré
  serait signalé et ne changerait pas l'ordre. Il n'y en a aucun aujourd'hui.

## Protéger le serveur

Pendant la configuration, puis à tout moment dans **Réglages**, **Protection du serveur**. Quatre réglages, à
cocher un par un :

| Réglage | Ce qui change |
|---|---|
| Connexion par clé seulement | SSH refuse les mots de passe, y compris pour les autres comptes du serveur |
| Pare-feu | `ufw` ferme tous les ports, sauf SSH et ceux que vous cochez |
| Bannissement automatique | `fail2ban` écarte une adresse qui essaie 5 noms ou mots de passe faux en 10 minutes : une heure, puis de plus en plus longtemps |
| Mises à jour de sécurité | `unattended-upgrades` les installe chaque jour, sans redémarrer le serveur |

**Protéger le serveur** ouvre un terminal. Vous y tapez votre mot de passe du serveur, que Merja n'enregistre
pas. Le script exécuté se lit avant, sous **Lire le script avant de le lancer**.

**Vous ne pouvez pas vous enfermer dehors avec ces réglages.** Une fois posés, Merja ouvre une nouvelle connexion
SSH. Si elle n'aboutit pas en trois minutes, si vous fermez le terminal ou si le serveur redémarre entre-temps, il
reprend de lui-même les réglages d'avant.

À savoir :

- **Gardez un second accès.** Sans mot de passe, la clé de ce Mac devient la seule entrée. Si le Mac est perdu,
  il reste une autre clé que vous avez ajoutée, ou la console de votre hébergeur.
- **Docker passe à côté du pare-feu.** Un port publié par un conteneur reste visible de tous. Publiez-le sur
  `127.0.0.1` pour le garder privé : `127.0.0.1:5432:5432`.
- **Ce qui existe est respecté.** Un pare-feu ou un bannissement déjà réglé reste tel quel.
- **Avec Tailscale SSH**, l'app ne propose pas la connexion par clé seulement : elle ne pourrait pas vérifier que
  la clé fonctionne encore sans Tailscale.
- **Vos apps en développement s'ouvrent toujours depuis Merja**, même quand le pare-feu ferme leur port : elles
  passent par la connexion SSH.
- **Le pare-feu de votre hébergeur** se règle chez lui. Merja ne le voit pas.
- Ces réglages se posent sur Debian et Ubuntu, avec un compte administrateur. Ailleurs, l'app affiche seulement
  l'état du serveur.

Pour ouvrir un port ensuite, ou revenir en arrière, sur le serveur :

```bash
sudo ufw allow 8080/tcp                      # ouvrir un port
sudo fail2ban-client unban 203.0.113.7       # lever un bannissement
sudo ufw disable                             # arrêter le pare-feu
sudo rm /etc/fail2ban/jail.d/merja.local && sudo systemctl restart fail2ban
sudo rm /etc/ssh/sshd_config.d/00-merja.conf && sudo systemctl reload ssh
sudo rm /etc/apt/apt.conf.d/60merja-upgrades
```

## Chat ou terminal

Une session Claude Code, Codex, Mistral Vibe ou Gemini CLI a deux affichages, à choisir au lancement puis à tout moment
avec ⌘J. C'est la même session : ce qui part d'un côté se voit de l'autre. Le choix est retenu pour chaque session.

- **Terminal** : l'outil tel quel.
- **Chat** : messages, étapes, fichiers modifiés et sous-agents, dépliables. Les questions à choix, les
  autorisations et les plans se règlent sous la conversation, à la souris ou avec les touches 1 à 9.
  « / » propose les commandes de l'outil, ↑ rappelle les messages déjà envoyés.
- **Images** : le trombone, ⌘V ou un fichier déposé sur la conversation, dix au plus par message. Merja les réduit à
  2 000 pixels et retire leurs renseignements cachés, dont le lieu. Dans le terminal, ⌘V suffit. Elles sont
  effacées du serveur quand vous terminez la session, au plus tard après sept jours.
- **Fichiers** : PDF, archive, texte ou autre, par les mêmes gestes, dix pièces au plus par message et 100 Mo par fichier. Ils
  partent tels quels et s'effacent comme les images.
- **PDF en texte** : votre serveur extrait le texte d'un PDF joint et le donne à l'outil avec l'original, qui reste
  disponible. L'extraction n'envoie rien à un autre service. Un scan, sans texte, part tel quel : il n'y a pas de
  reconnaissance de caractères. Il faut un agent à jour sur le serveur.

**Un agent lancé à la main**, ou par un autre programme, dans un terminal de Merja est reconnu : son nom, son compte et son
état s'affichent, et le bouton Conversation apparaît. Le terminal reste affiché tant que vous n'avez pas choisi la
conversation. Vous pouvez y lire tout l'historique, écrire, interrompre et répondre. Le changement de compte et le retour en
arrière restent réservés aux sessions ouvertes par Merja.

- Une demande que Merja ne sait pas régler d'ici s'affiche avec « Répondre dans le terminal ».
- Le bouton Conversation est grisé, avec la raison, si l'outil ne garde pas de journal lisible, si rien n'a encore été écrit, ou si
  plusieurs conversations peuvent être celle de ce terminal. Merja ne devine pas.
- Un terminal sans agent reste un terminal.

### Dicter un message

Le micro, dans le champ du chat ou par ⌘D, écrit ce que vous dites. Entrée termine, Échap abandonne. Le texte arrive dans
le champ, à l'endroit du curseur : relisez-le, il ne part jamais seul. Cinq minutes au plus par dictée.

La première fois, choisissez qui transcrit. Le réglage se retrouve dans **Réglages**, **Dictée**, et vaut aussi pour
l'iPhone.

| Service | Ce qu'il faut |
|---|---|
| OpenAI | une clé d'API, l'usage est facturé par OpenAI |
| Groq | une clé d'API, l'usage est facturé par Groq |
| Wispr Flow | une clé d'API, accordée sur demande ; l'abonnement à l'app n'en donne pas |
| Mon serveur | l'adresse d'un service compatible : whisper.cpp, faster-whisper, LocalAI… |

- **L'adresse est vue depuis votre serveur.** S'il transcrit lui-même : `http://127.0.0.1:8080`. Si c'est votre Mac, son
  adresse Tailscale. Sans https, seuls votre serveur, son réseau local et Tailscale sont acceptés.
- Merja essaie le service avant de l'enregistrer, et envoie quelques mots du métier (commit, worktree, Claude Code…) pour
  qu'ils soient bien écrits. Aucun nom de projet ne part.
- La clé reste sur votre serveur et ne se relit pas. L'enregistrement n'est gardé ni par l'app ni par l'agent.
- Si la transcription échoue, « Réessayer » renvoie le même enregistrement.

macOS demande l'accès au micro la première fois. Avec une app non signée par Apple, il peut le redemander après une mise
à jour.

Essayé avec un micro simulé et de faux services ; avec de vrais comptes et sur un vrai Mac, cela reste à prouver.

### Choisir la réflexion de l'IA

**Nouvelle session** accepte une première demande. En la lisant, Merja conseille combien l'IA doit réfléchir et dit pourquoi, par exemple
« Moyen : une fonction bien définie. » Un autre niveau se choisit d'un clic, comme le modèle. Un niveau déjà enregistré dans l'outil
reste choisi, et le conseil s'affiche à côté.

Le même choix existe pour une tâche programmée, un ticket confié et le panneau de la barre de menus. Les agents d'une équipe suivent la
même règle, chacun d'après sa tâche. Dans une conversation, le niveau en cours est près du champ : cliquez pour en changer.

[Ce que permet chaque outil](outils.md#la-réflexion-de-lia).

### Mettre des demandes à la suite

Pendant que l'agent travaille, ⌘Entrée ou le bouton à côté d'« Envoyer » met votre message à la suite. Chaque demande part
quand la précédente est finie, sous-agents compris. L'envoi est fait par votre serveur : fermez le Mac, la suite continue.

La liste est au-dessus du champ. Pour chaque demande : modifier (elle revient dans le champ), envoyer maintenant, retirer.
La suite s'arrête d'elle-même, et dit pourquoi, quand :

- une question ou une autorisation attend votre réponse ;
- vous arrêtez l'agent, ici ou dans le terminal ;
- l'outil est fermé ou la session interrompue : elle continue après la réouverture ;
- un envoi n'a pas de réponse sûre : Merja ne renvoie jamais une demande de lui-même.

**À la limite du compte**, la suite attend l'heure de retour, puis Merja envoie « Continue » pour reprendre le travail
arrêté, et le reste après. Sans suite en cours, le bouton « Reprendre à … » le programme. Si l'heure est inconnue, Merja
réessaie toutes les 30 minutes. Un changement de compte relance la suite sans attendre.

Cinquante demandes au plus par session. Un sous-agent encore annoncé au travail 30 minutes après la réponse de l'agent ne
retient plus la suite. Essayé avec un outil simulé ; la reprise après une vraie limite reste à prouver.

### Attendre sans boucle

Quand un agent attend les contrôles d'une pull request, un serveur ou une autre session, Merja surveille à sa place et lui écrit quand
c'est prêt. L'attente est affichée au-dessus du champ, avec son heure limite ; **Ne plus attendre** l'arrête. Dans la liste, la session
affiche « Reprendra seul ». [Ce que permet chaque outil](outils.md#attendre-sans-boucle).

### Ce qui a été contrôlé

Quand l'agent a rendu la main après avoir modifié du code, une ligne sous sa dernière réponse dit ce qui a vraiment tourné depuis, par
exemple `Tests réussis · Types réussis · Lint pas lancé`. Un clic montre la commande, l'heure et les comptes. **Lancer les contrôles**
met à la suite la demande de lancer ce qui manque. [Ce que veut dire chaque état](piloter.md#preuve-de-fin).

### Continuer dans une nouvelle session

Une longue conversation se relit en entier à chaque réponse. **Continuer dans une nouvelle session**, dans le menu d'une session ou quand la
limite du compte est atteinte, demande à l'agent une reprise courte : but, décisions, fait, reste à faire, fichiers, pièges, contrôles.
Vous la relisez et la corrigez, vous choisissez l'IA et le compte, puis une session neuve part avec, dans le même dossier.

- C'est du texte : une conversation commencée avec Claude peut continuer avec Codex, ou l'inverse.
- Si l'agent ne peut pas répondre, limite atteinte par exemple, Merja prépare la reprise à partir de la conversation et le dit.
- L'ancienne conversation reste telle quelle. Chacune affiche un lien vers l'autre.

### Changement de sujet

Quand une demande n'a pas de rapport avec une conversation déjà longue, l'agent le signale et une carte propose **Ouvrir une nouvelle
session**, **Copier** ou **Continuer ici**. La demande est déjà écrite, il n'y a rien à recopier.

La carte n'apparaît que si une session neuve coûterait moins : jamais dans une conversation courte, dans une équipe ni dans une tâche
programmée. Après **Continuer ici**, plus rien n'est proposé pendant les demandes suivantes ; après deux refus, plus du tout dans cette
session. [Ce que permet chaque outil](outils.md#continuer-ailleurs).

### Réutiliser une demande

Le signet à côté du champ ouvre **Demandes enregistrées**. Tapez pour filtrer, puis Entrée : la demande s'ajoute à votre
brouillon, rien ne part. « Enregistrer cette demande » garde ce que vous venez d'écrire.

Elles sont gardées sur le serveur, les mêmes sur tous les Mac et iPhone reliés. Chacune vaut partout ou pour un projet. Elles se
modifient dans **Réglages**, où un bouton en fait aussi une [tâche programmée](#tâches-programmées). Deux cents au plus.
L'[app iPhone](iphone.md#retrouver-programmer-revenir-en-arrière) les propose aussi.

### Travailler dans une copie, ou en équipe

Deux agents dans le même dossier écrivent dans les mêmes fichiers. Le menu « + » d'un projet propose « Dans une copie ou en
équipe… » pour l'éviter. Il faut un projet Git avec au moins un commit.

- **Dans une copie.** L'agent reçoit son propre dossier (`git worktree`) et sa propre branche, à partir de la branche principale
  de GitHub, relue juste avant. Donnez-lui un nom, « Page de réservation » par exemple, et la branche s'appelle
  `page-de-reservation`. Un nom déjà pris est refusé. Sans nom, Merja en choisit un. Si le
  serveur ne peut pas lire GitHub, rien n'est créé et l'app propose de partir de la branche locale. Avec un agent plus ancien, la copie part du
  dernier commit local et reprend une branche du même nom.
- **En équipe.** L'agent qui dirige en lance d'autres, jusqu'à six, chacun dans sa copie. Il est prévenu quand l'un d'eux a
  fini, relit sa branche, demande des corrections, puis réunit le travail. Décrivez-lui le résultat voulu, il répartit.
  Ses agents se rangent sous lui dans la barre latérale : ouvrez leur conversation et écrivez-leur à tout moment. Un
  membre qui attend une autorisation vous la demande à vous. Avec Claude Code et Codex.

Les copies sont dans `~/worktrees`, au nom du projet et de la branche. À savoir :

- vos modifications pas encore enregistrées n'y sont pas, ni les fichiers que Git ignore : `.env`, `node_modules`. L'agent
  réinstalle les dépendances s'il en a besoin ;
- chaque agent d'une équipe consomme sur votre compte, comme une session que vous auriez ouverte.

**Nommer une copie** : sur la page du projet, le menu « … » de sa ligne ouvre « Nom et note ». Le nom remplace la branche ou le
dossier partout où la copie est montrée : page du projet, sessions, onglets, apps en développement, relecture, tâches programmées. La
branche reste écrite là où vous enregistrez un commit. « Revenir au nom automatique » efface le nom et garde la note. Le dossier
principal peut aussi avoir un nom ; dans la liste des projets, il garde sa branche. Le nom et la note sont sur le serveur, les mêmes
sur tous vos appareils, et suivent un changement fait par [un autre programme](piloter.md#copies-et-worktrees). Il faut un agent
0.6.0 ou plus récent.

**Retirer une copie** : en terminant sa session, ou depuis le même menu. Merja refuse si elle contient du travail non
enregistré, si une session y est ouverte ou si un autre programme y travaille. Sa branche part avec elle seulement si Merja l'a créée et qu'elle est déjà
réunie ailleurs.

Essayé avec des outils simulés ; une équipe de vrais agents reste à prouver.

### Approuver un dossier

Claude Code et Codex demandent une fois par dossier s'ils peuvent y travailler. La question s'affiche dans
le chat, avec trois réponses : « Approuver ce dossier », « Approuver tous les dossiers » et « Ne pas ouvrir », qui
ferme l'outil. « Approuver tous les dossiers » vaut pour les dossiers suivants ouverts depuis Merja, avec les deux
outils. Ce choix se reprend dans les réglages, sous « Outils IA ».

Les fichiers d'un dossier approuvé peuvent lancer du code sans demander. N'activez ce choix que si vous
connaissez les projets que vous ouvrez.

### Suivre les sous-agents

Les sous-agents de Claude Code et de Codex apparaissent sous leur session, dans la barre latérale : ceux qui
travaillent, avec leur durée, et ceux qui ont fini depuis moins de dix minutes. Un clic ouvre leur
conversation. Au-delà de six, une ligne donne le nombre des autres.

### Questions et sessions en attente

Une session qui attend une réponse porte « à répondre » dans la barre latérale. Certaines commandes
ouvrent un menu propre à l'outil, `/model` par exemple : l'app propose alors de passer au terminal. Une
session Claude Code ouverte avec une version antérieure de Merja se lit dans le chat, mais ses
autorisations se règlent au terminal jusqu'à sa réouverture.

Quand Claude Code ou Codex est quitté, le terminal revient à un shell et le chat ne fait plus que se lire :
aucun message n'y est envoyé. « Rouvrir » relance l'outil sur la même conversation. Si un programme tourne
encore dans ce terminal, quittez-le d'abord.

## Voir les branches

À droite d'une session, et sur la page du projet, un dessin montre les branches Git : où chacune s'écarte,
où elle rejoint la sienne, et où en est le dossier. Il se met à jour toutes les cinq secondes.

- Le gros point ouvert est le commit du dossier. Au-dessus, en pointillé, le travail pas encore enregistré.
- La branche du dossier et la branche principale sont toujours là, avec les six autres les plus récentes. Le
  nombre des autres est indiqué dessous.
- Un petit dossier signale une branche ouverte dans un autre dossier (`git worktree`), par exemple par
  un sous-agent.

Ce dessin ne change rien au dépôt. Fusions et changements de branche se font au terminal ou en le demandant à
l'agent. Les commits se font aussi depuis Merja :

## Relire et enregistrer

Avant d'enregistrer le travail d'un agent, relisez-le. **Relire et enregistrer** se trouve sous les modifications, à droite
d'une session et sur la page du projet ; pour une copie de travail, sur sa ligne.

1. Chaque fichier montre ce qui a été ajouté et retiré. Au-delà de 3 000 lignes, il se lit sur le serveur.
2. **Demander une correction** ouvre la conversation avec le nom du fichier. Complétez la phrase, puis envoyez.
3. Décochez ce qui doit attendre, écrivez le message, puis enregistrez (⌘Entrée).

- Seul ce que vous avez lu est enregistré. Si un agent a modifié un fichier entre-temps, Merja vous le fait relire.
- Les contrôles du projet (hooks Git) s'appliquent. S'ils refusent, leur réponse s'affiche et vous pouvez la confier à
  l'agent. Rien n'est enregistré à moitié.
- Le commit porte le nom réglé dans Git sur le serveur. Il y reste : rien n'est envoyé à GitHub.
- Cet écran n'annule aucune modification : voir [Revenir en arrière](#revenir-en-arrière). Une fusion en cours se termine
  dans le terminal.

## Revenir en arrière

Avant chaque demande à Claude Code ou Codex, Merja garde l'état des fichiers du projet dans Git. **Revenir avant cette
demande**, sur un message du chat, ou **Retour en arrière**, dans le menu de la session, montre d'abord les fichiers qui
changeront. **Revenir à cet état** les rétablit.

- **La conversation ne recule pas.** L'agent se souvient de ce qu'il a fait. Un message pour le prévenir attend dans la
  saisie et ne part que si vous l'envoyez.
- **Un retour s'annule** : « Annuler ce retour » reprend l'état d'avant.
- Ni la branche, ni les commits, ni l'index ne changent.
- Le retour est refusé tant qu'une session du même dossier travaille ou attend une réponse. Une commande lancée dans un
  simple terminal n'est pas détectée.
- Si d'autres sessions partagent le dossier, l'app les nomme : ce qu'elles ont changé depuis sera aussi défait.

Ce qui est gardé, et ses limites :

- il faut un dépôt Git avec au moins un commit ;
- les fichiers ignorés par Git, les sous-modules et les dépôts imbriqués ne sont jamais touchés ;
- un fichier non suivi de plus de 20 Mo n'est pas gardé. Au-delà de 500 Mo ou de 20 000 fichiers non suivis, aucun état
  n'est gardé ;
- 40 états par session, pendant 14 jours. Ils disparaissent quand vous terminez la session ;
- la demande n'attend pas plus de 3 secondes, 1,5 seconde quand elle est tapée dans Claude Code. Passé ce délai, elle
  part sans état gardé ;
- pour une demande tapée dans le terminal de Codex, l'état est pris quand le tour commence, sans le texte ;
- des permissions d'un fichier, seul le droit d'exécution est rétabli ;
- les états sont des références `refs/merja/points` du dépôt : un `git push` ordinaire les laisse, `git push --mirror` les
  envoie et `git log --all` les montre. Désinstaller l'agent ne les retire pas.

L'[app iPhone](iphone.md#retrouver-programmer-revenir-en-arrière) a aussi cet écran. Essayé avec des outils simulés et de vrais dépôts Git ; sur un Mac et avec de vrais agents,
cela reste à prouver.

## Tâches programmées

**Tâches programmées**, au bas de la barre latérale. Une tâche envoie une demande à Claude Code ou Codex à l'heure dite :
**Une fois**, **Certains jours** ou **Chaque mois**. C'est le serveur qui la lance, Mac fermé compris.

- Elle ouvre une session ordinaire : **les autorisations attendent votre réponse**.
- Elle travaille **Dans le dossier**, ou **Dans une copie**, toujours la même, avec sa branche.
- Un mois plus court passe son dernier jour. L'heure est celle du fuseau de l'appareil qui a enregistré la tâche.
- Un serveur éteint : avec plus d'une heure de retard, le passage est noté manqué. Il est aussi manqué si le précédent dure
  encore.
- Les 20 derniers passages sont gardés, avec leur état et le début de la réponse.
- Au passage suivant, la session du précédent est fermée si personne ne la regarde et que rien n'y travaille ni n'attend.
- **Lancer maintenant** ne change pas le prochain passage. Supprimer une tâche garde ses sessions et sa copie.

Cinquante tâches au plus. Essayé avec un faux Claude Code ; avec un vrai agent et sur plusieurs jours, cela reste à prouver.

## Retrouver une conversation

La palette ⌘K, ou ⌘⇧F, cherche dans les conversations Claude Code et Codex du serveur, tous comptes confondus, à partir de
trois caractères. Les majuscules et les accents ne comptent pas. Une conversation trouvée contient tous les mots. La choisir
montre sa session, ou la rouvre dans son dossier et avec son compte. Le dossier doit encore exister.

Le serveur lit les journaux des outils, sans rien envoyer à une IA. Seuls les messages et les réponses sont cherchés.
La liste s'arrête à 30 conversations, ou après 3 secondes de lecture. L'app dit alors « Les plus anciennes n'ont pas été
lues ».

## Résumé du jour

**Résumé du jour**, au bas de la barre latérale, montre une journée au fuseau de votre Mac. Les flèches passent d'un jour à
l'autre. Par projet : les conversations, avec la dernière demande et le début de la réponse, puis les commits, 50 au plus.
Viennent aussi les tâches programmées du jour et la consommation par compte, comptée au fuseau du serveur. Ce sont des faits
lus dans les journaux, sans résumé rédigé par une IA. Un clic sur une conversation montre ou rouvre sa session.


## Ouvrir une app en développement

Quand une app tourne sur le serveur (`npm run dev`, par exemple), sa ligne apparaît sous son projet, avec sa
branche et le numéro de son port. Un clic l'ouvre dans le navigateur par défaut du Mac. Chaque copie de
travail (`git worktree`) a la sienne. Le bouton se trouve aussi sur la page du projet, à côté d'une session
et dans la recherche.

- Merja relie un port de ce Mac à celui du serveur, à travers SSH. Rien n'est ouvert sur Internet, et
  aucun autre appareil n'y a accès.
- Le numéro est le même sur le Mac. S'il y est déjà pris, Merja en choisit un autre.
- Le port du Mac est rendu quand l'app s'arrête, après une heure sans visite, ou en quittant Merja.
- L'icône `{ }` signale une app sans page d'accueil, le plus souvent une API.

Seules les apps lancées par votre utilisateur, depuis un dossier de projet, sont reconnues. Un port publié
par Docker appartient à root : il n'apparaît pas. Une app en HTTPS non plus.

## Sons

Quatre moments s'entendent : votre message est parti, un agent attend votre réponse, un agent a terminé, une erreur ou une
limite. **Réglages**, **Sons** coupe tout, règle le volume et choisit l'un des cinq styles. Chaque moment peut prendre le son
d'un autre style, ou aucun. Un choix se fait entendre aussitôt.

- Un seul son quand plusieurs sessions changent ensemble, la question d'abord.
- Rien à l'ouverture de l'app, pour une session qui vient d'être ouverte, ni pour un sous-agent.
- Un message tapé directement dans le terminal ne fait pas de son au départ.
- Les sons continuent fenêtre fermée, tant que Merja est dans la barre de menus.

Les sons sont créés pour Merja, par le calcul : `node scripts/sounds.mjs` les réécrit d'après `scripts/sounds/recipes.mjs`.

## Dans la barre de menus

L'icône de Merja dit ce que font les agents, même fenêtre fermée.

| Icône | Sens |
|---|---|
| logo | aucun agent au travail |
| bulle avec trois points animés | un agent travaille |
| bulle pleine avec « ? » | une question ou une autorisation attend votre réponse |
| bulle avec une coche | un agent a fini depuis votre dernière visite |

Fermer la fenêtre ne quitte pas Merja : ⌘Q ou « Quitter Merja » le font. L'animation s'arrête si « Réduire les
animations » est activé sur le Mac. L'icône ne suit que Claude Code et Codex.

### Le panneau

Un clic sur l'icône ouvre un panneau, sans quitter l'application en cours, plein écran compris. Il réunit les sessions de
tous les serveurs : « À répondre », « Au travail », « Terminé » et « Sessions récentes ».

- Les questions et les autorisations se règlent directement dans la liste.
- Une conversation s'ouvre dans le panneau : lire, écrire, joindre une image, dicter.
- « Nouvelle demande » : un projet ou le dossier personnel, Claude Code ou Codex, le texte, puis « Envoyer ».
- Une session de terminal s'ouvre dans Merja. « Ouvrir dans Merja » y emmène la conversation et son brouillon. Sinon,
  chaque fenêtre garde ses brouillons.
- Clavier : flèches entre les lignes, ⌘N nouvelle demande, ⌘D dictée, ⌘[ retour, ⌘W ferme. Échap revient en arrière,
  puis ferme. Il n'arrête pas l'agent.
- Un clic ailleurs ferme le panneau. Un second clic sur l'icône aussi.

Clic droit ou Ctrl+clic sur l'icône : « Ouvrir Merja » ou « Quitter Merja ».

Constaté sur un Mac de GitHub (macOS 15) : le panneau s'ouvre sans faire passer Merja au premier plan, y compris par-dessus
une app en plein écran, il reçoit Échap et se ferme quand une autre app prend la main. À prouver sur un Mac à la main : les
clics sur l'icône, la saisie avec accents, le collage et l'envoi, deux écrans ou un autre bureau, l'image jointe, la
première dictée, VoiceOver et « Ouvrir dans Merja » avec un brouillon.

## Autres outils IA

Dans Réglages, « Outils IA » propose aussi des outils d'autres éditeurs.

- Avec le compte de leur éditeur : Antigravity, Gemini CLI, Mistral Vibe, Kimi Code, MiniMax Code, Qwen Code, Grok Build, GitHub Copilot, Kiro, Junie, Devin, Amp, Droid et Auggie
- Avec le modèle de votre choix : OpenCode, Goose, Cline, Kilo Code, Crush et Pi

Chacun est installé par la méthode officielle de son éditeur et s'ouvre dans un terminal, où il vous guide pour vous connecter. Mistral Vibe et Gemini CLI ont aussi la [conversation](#chat-ou-terminal), lue dans leurs journaux. Les autres restent dans le terminal. La consommation est réservée à Claude Code et Codex. Merja ne lit pas la connexion de ces outils.

Les outils distribués par npm reçoivent un Node.js à part, dans `~/.local/share/merja-tools`. Votre propre Node.js ne change pas. Ce dossier reste sur le serveur si vous retirez Merja.

La conversation de Mistral Vibe a été essayée avec un vrai compte. Celle de Gemini CLI ne l'a été qu'avec un outil simulé : Google n'y accepte plus les comptes personnels. Pour les autres outils, seuls l'installation et le premier écran ont été essayés.

## Mettre à jour les outils

À la main, avec « Mettre à jour ». Si des sessions Merja se servent de l'outil, l'app les nomme et demande votre accord. Elle les ferme, met à jour, puis les rouvre : Claude Code et Codex à la même conversation, les autres outils par un nouveau lancement. Une réponse en cours serait interrompue. Pendant l'opération, aucune session ne s'ouvre sur cet outil.

Automatiquement, en cochant « Mettre à jour mes outils automatiquement » dans les réglages. La case est décochée par défaut. L'agent vérifie toutes les 30 minutes, même quand le Mac est fermé. Il ne met un outil à jour que si aucune session ne s'en sert, dans Merja ou ailleurs sous votre utilisateur. Après une tentative, il attend 24 heures avant de rejouer la même.

« Alléger les captures d'écran », coché par défaut, fait lire à Claude Code et à Codex des captures plus petites, sans modifier les fichiers. [Quand et avec quels modèles](outils.md#les-captures-décran).

Certaines copies ne sont pas mises à jour par Merja, par exemple un outil npm que vous avez installé vous-même. Un autre outil sans commande de mise à jour ni paquet npm se met à jour à la main seulement.

## Plusieurs comptes

Si vous avez plusieurs comptes Claude Code ou Codex, ajoutez-les dans Réglages, « Outils IA », « Ajouter un compte ». Chacun garde sa connexion, ses réglages, ses skills et ses serveurs MCP. Le compte d'origine s'appelle « Principal ». Un compte trouvé dans `~/.claude-accounts` ou `~/.codex-accounts` s'ajoute avec « Ajouter ». Le menu d'un compte permet de le renommer ou de l'oublier : son dossier reste sur le serveur.

**Sous chaque session**, une ligne montre le compte utilisé et ses limites : une barre pour les 5 heures, une pour les 7 jours. Le pourcentage s'écrit à partir de 80 %. Une barre vide en pointillé veut dire que l'outil n'a pas encore donné le chiffre. Avec un seul compte, seules les barres s'affichent.

**À l'ouverture d'une session**, la liste montre pour chaque compte ce qu'il reste sur 5 heures et sur 7 jours, et l'heure de renouvellement. Merja présélectionne un compte et dit pourquoi :

1. celui dont la limite se renouvelle bientôt, s'il lui reste au moins 30 % : ce reste serait perdu. « Bientôt » veut dire dans l'heure pour les 5 heures, dans un jour et demi environ pour les 7 jours ;
2. sinon celui qui a le plus de marge ;
3. si tous sont à leur limite, celui qui revient le premier.

Un compte presque vide passe après les autres, même si son autre limite se renouvelle bientôt : moins de 15 % sur 5 heures, ou moins de 10 % sur 7 jours. Vous pouvez toujours en choisir un autre.

Les limites des comptes Claude se lisent sans session ouverte. L'agent interroge Claude Code à l'ouverture de cet écran et après une limite atteinte, au plus une fois toutes les cinq minutes par compte. « Inconnu » veut dire que l'outil n'a rien donné.

**Quand un compte atteint sa limite**, un bandeau propose de continuer avec un autre. L'outil se ferme, puis rouvre la même conversation sous l'autre compte. Le message « Continue » est prêt, vous l'envoyez quand vous voulez. Le même passage se fait à tout moment depuis le menu de la session, si elle ne travaille pas. Rien ne bascule tout seul.

À savoir avant de changer de compte :

- la conversation est copiée dans le dossier de l'autre compte ; l'original reste à sa place ;
- un sous-agent encore au travail est arrêté, l'app le signale avant ;
- le premier message peut coûter plus cher, car le nouveau compte relit toute la conversation sans cache ;
- si la conversation a déjà continué séparément sous l'autre compte, Merja refuse plutôt que d'écraser ;
- les [conditions d'OpenAI](https://openai.com/policies/row-terms-of-use/) interdisent de contourner les limites d'usage. Celles d'[Anthropic](https://www.anthropic.com/legal/consumer-terms) ne parlent pas du passage d'un abonnement à un autre. Vérifiez que votre usage est permis.

Le passage a été essayé avec les vrais Claude Code et Codex face à un modèle simulé, pas encore entre deux vrais abonnements ni sur une vraie limite atteinte.

## Connexion des comptes

Pendant les 3 derniers jours avant l'expiration annoncée par Claude Code, un bandeau propose « Se reconnecter ». La connexion se fait dans un terminal. Le bandeau apparaît aussi quand un compte dont des sessions se servent est déconnecté.

Codex n'annonce aucune date : il n'y a pas d'alerte à l'avance pour lui.

## Serveurs MCP

L'écran « MCP et consignes » affiche l'état de chaque serveur, demandé à `claude mcp list` et à `codex mcp list`. Le résultat sert pendant 10 minutes. « Vérifier maintenant » relance la vérification, ce qui démarre les serveurs locaux.

Quand un serveur est « À reconnecter », le bouton ouvre la connexion dans un terminal. Vous autorisez l'accès, puis collez dans le terminal l'adresse de la page obtenue. Une reconnexion menée au bout avec un vrai service n'est pas encore vérifiée.

Pour Codex, « Compte relié » dit qu'un compte est enregistré, sans que la connexion soit essayée. Les adresses et les arguments des serveurs ne sortent pas de l'agent pendant cette vérification.

## Pull requests

Une pull request propose des changements à un projet : quelqu'un les relit, puis les fusionne. L'écran « Pull requests » réunit celles de tous vos projets hébergés sur github.com. Il apparaît dans la barre latérale dès qu'un projet y a son dépôt distant.

Merja passe par [`gh`](https://cli.github.com), l'outil officiel de GitHub, sur votre serveur :

1. s'il manque, « Installer gh » le pose dans votre dossier personnel, sans droits d'administrateur ;
2. « Se connecter à GitHub » ouvre un terminal : validez le choix proposé avec Entrée, puis recopiez le code sur github.com/login/device.

`gh` garde l'accès au compte. Merja ne lit ni ce fichier ni le jeton.

Pour chaque pull request, vous voyez ce qui la bloque, la description, les fichiers modifiés et la discussion. Ensuite :

- **Donner votre avis** : approuver, demander une correction ou commenter. L'avis est publié à votre nom, sur la version que vous avez lue. GitHub ne permet pas d'approuver sa propre pull request.
- **Fusionner** : proposé seulement quand GitHub l'accepte et que votre compte en a le droit. Merja ne contourne jamais une règle du dépôt, et GitHub refuse la fusion si de nouveaux commits sont arrivés entre-temps. La branche proposée n'est pas supprimée.
- **Faire relire par une IA**, ou **Faire corriger** quand la vôtre est bloquée : une session Claude Code ou Codex s'ouvre avec une demande déjà écrite. Rien ne part avant que vous l'envoyiez.

À savoir :

- les dépôts GitLab, Bitbucket et GitHub Enterprise ne sont pas pris en charge ;
- Merja montre les 30 pull requests modifiées en dernier par dépôt et les 100 premiers fichiers de chacune, et le dit quand il en manque ;
- commenter une ligne précise ou ouvrir une pull request se fait encore sur GitHub, ou en le demandant à l'agent ;
- `gh` n'est pas mis à jour par Merja.

La lecture a été essayée sur des dépôts publics. Un avis et une fusion n'ont été essayés que face à un faux `gh`, pas encore sur le vrai dépôt d'une équipe.

### Tickets

Le même écran a un onglet **Tickets** : les tickets ouverts de vos projets, ceux qui vous sont confiés en premier. Il faut
`gh` installé et connecté, comme pour les pull requests.

**Confier à un agent** ouvre une session Claude Code ou Codex dans une copie du projet, sur sa propre branche, avec le
ticket et vos consignes. La demande lui dit de corriger, de vérifier, puis d'ouvrir une pull request sans jamais la
fusionner. C'est une consigne : Merja ne bloque pas la commande. Ses autorisations restent à donner.

- N'importe qui peut écrire un ticket. Merja le présente à l'agent comme une donnée : le risque d'instructions cachées est
  réduit, pas supprimé. Relisez le ticket avant de le confier.
- Merja montre les 30 tickets modifiés en dernier par dépôt et les 50 derniers commentaires. Un texte très long est coupé
  avant d'être confié.
- Tant que sa session existe, un ticket ne se confie pas une seconde fois.

Essayé face à un faux `gh` ; sur un vrai dépôt, cela reste à prouver.

## État des services

Quand un outil ne répond plus, la panne vient parfois de son fournisseur. L'écran « État des services » lit les pages de statut officielles des outils installés sur votre serveur, et celle de GitHub.

- Un incident chez un fournisseur s'affiche en tête, avec son message d'origine, souvent en anglais.
- La session affichée reçoit un bandeau si son outil est touché. « Plus tard » l'écarte jusqu'au prochain incident.
- « Aucune panne annoncée » ne prouve pas que tout va bien : un fournisseur met parfois du temps à publier.

| Lu par Merja | Lien seulement | Aucune page publiée |
|---|---|---|
| Claude Code, Codex, Kimi Code, Mistral Vibe, Grok Build, GitHub Copilot, Devin, Amp, Droid, Kilo Code, GitHub | Gemini CLI, Antigravity, MiniMax Code, OpenCode, Cline, Kiro, Junie | Qwen Code, Auggie, Goose, Crush, Pi |

Votre Mac lit ces pages directement, toutes les cinq minutes quand Merja est à l'écran, chaque minute pendant un incident. Rien sur vous ni sur vos projets n'est envoyé.

## Consommation par projet

L'écran Consommation répartit les jetons par projet, d'après le dossier où chaque conversation a tourné.
Ce qui a tourné ailleurs est compté sous « Hors projet ». La page d'un projet montre sa propre part, et le
panneau à droite d'une session rappelle celle des 7 derniers jours. Ce sont des jetons, pas un
pourcentage de vos limites : les outils ne donnent pas ce chiffre par projet.

## Au départ d'une session

Sur la page d'un projet, **Mesurer** montre ce qu'une session y pèse avant tout travail : consignes, outils intégrés, skills et serveurs
MCP. Rien n'est mesuré sans votre clic, et aucun modèle n'est appelé. Dépliez une ligne pour voir chaque élément, et combien de sessions
s'en sont servies ; son interrupteur le coupe pour ce projet et le rétablit. Un élément jamais utilisé est signalé avec **Couper ici**.
Vos réglages ne sont pas modifiés. [Ce que permet chaque outil](outils.md#le-poids-de-départ).

## Consommer moins

À chaque réponse, un agent relit toute la conversation. Le cache rend cette relecture moins chère, sans la
rendre gratuite. L'écran Consommation montre la part relue du cache et ce qui coûte :

- **Réglages** : cache coupé ou raccourci, outils MCP décrits à chaque message, résumé automatique coupé.
  « Rétablir » retire ce seul réglage du fichier indiqué. Un réglage placé dans un fichier du shell est
  signalé, jamais modifié.
- **Habitudes mesurées** : conversations longues, reprises après une longue pause, changements de modèle.
- **Consignes de plus de 200 lignes** : l'app prépare une demande à Claude, que vous relisez avant de
  l'envoyer.

Dans une longue conversation Claude Code, une pastille au-dessus du message propose de repartir à neuf ou
de résumer. Les seuils (100 000 tokens par réponse en moyenne, 150 000 dans une conversation) sont ceux de
Merja. La même pastille propose de [continuer dans une nouvelle session](#continuer-dans-une-nouvelle-session).

## Skills

Une skill apprend un savoir-faire à un agent. L'écran Skills en conseille quelques-unes, ouvre sept
banques et accepte l'adresse de tout dépôt GitHub public.

Avant d'installer, l'app montre l'auteur, la licence, les fichiers et des avertissements : programmes
fournis, commandes lancées d'office, autorisations accordées d'avance. Ils ne remplacent pas la lecture :
l'agent suivra ce que dit la skill. Un plugin déguisé en skill est refusé.

La skill est copiée pour tous vos comptes Claude Code, pour Codex, ou les deux. Elle se met à jour et se
retire depuis « Installées ». Merja ne touche jamais à une skill qu'il n'a pas installée.

## Raccourcis

| Action | Mac |
|---|---|
| Aller à une session, un projet ou une action | ⌘K |
| Nouvelle session, nouveau terminal | ⌘N, ⌘T |
| Fermer l'onglet (la session continue) | ⌘W |
| Onglet suivant, précédent | Ctrl+Tab, Ctrl+Maj+Tab |
| Onglet 1 à 9 | ⌘1 à ⌘9 |
| Rechercher dans la session | ⌘F |
| Chercher dans les conversations | ⌘⇧F |
| Barre latérale, modifications du projet | ⌘B, ⌘I |
| Passer du chat au terminal | ⌘J |
| Dicter un message, terminer la dictée | ⌘D |
| Mettre le message à la suite, enregistrer ce qui est relu | ⌘Entrée |
| Réglages | ⌘, |
| Aller à la ligne sans valider, avec Claude Code ou Codex | Maj+Entrée |

## Apparence

Réglages, Apparence : « Comme le Mac », « Clair » ou « Sombre ». Le choix vaut pour toute l'app, terminaux
et menus compris, et reste en place au prochain lancement.

## Langue

L'app parle français, anglais et arabe, et s'ouvre dans la langue du système ; pour toute autre langue, en anglais. Réglages,
Langue en change, menus compris. En arabe, l'écran se lit de droite à gauche, sauf le code, les chemins et le terminal ; ce
que dit l'agent du serveur y reste en anglais. [Comment marchent les langues](langues.md).

## Ce que l'app garde sur le Mac

| Donnée | Emplacement |
|---|---|
| Clé SSH dédiée, jeton de l'agent, identités attendues du serveur | Trousseau macOS |
| Adresse, utilisateur, empreintes | `~/Library/Application Support/fr.hugoinformatique.merja/servers.json` |
| Apparence choisie | `appearance.json`, dans le même dossier |
| Mises à jour automatiques | `auto-update.json`, dans le même dossier |
| Dernières nouveautés montrées | `seen-version.json`, dans le même dossier |
| Mot de passe du serveur | nulle part |

« Retirer ce serveur », dans les réglages, ferme les sessions ouvertes, désinstalle l'agent, retire la
clé SSH du serveur et efface ces données. Les projets restent sur le serveur.

### Venir de l'app précédente

À sa première ouverture, Merja copie les serveurs et les réglages de l'app qui portait l'ancien nom, puis reprend les secrets
dans le Trousseau. macOS peut demander d'autoriser cet accès, puis le micro, car il voit une autre app. La disposition des
panneaux repart de zéro. Une app mise à jour sur place garde son ancien nom de fichier : renommez-la dans le Finder si vous le
souhaitez. Ce passage n'a pas encore été essayé sur un Mac.

## Mises à jour de l'app et de l'agent

L'app publiée cherche une nouvelle version dans les Releases GitHub, au démarrage puis toutes les
demi-heures. Une petite fenêtre propose alors « Mettre à jour » : l'app s'installe et se relance. « Vérifier
maintenant », dans les réglages, cherche sans attendre.

Avec « Installer les mises à jour automatiquement », décoché par défaut, l'installation se fait en arrière-plan.
Rien ne se ferme : la nouvelle version s'ouvre au lancement suivant, ou avec « Relancer maintenant ».

Une app compilée sans clé de mise à jour ne contacte personne et le dit dans ses réglages.

Pour signer et publier une mise à jour, voir [publier une version](publier.md#mises-à-jour-de-lapp).

L'agent du serveur se met à jour depuis l'app, avec retour automatique à l'ancienne version en cas
d'échec. Les sessions restent ouvertes. « Revenir à la version … », dans les réglages, remet la version précédente si le
serveur la garde encore.

Les tâches programmées, le retour en arrière, la recherche, le résumé du jour, les demandes enregistrées et les tickets
demandent un agent à jour.

### Quoi de neuf

Après une mise à jour, une fenêtre montre les nouveautés, une seule fois. Une première installation n'en affiche pas.
« Voir ce qui change », sur la petite fenêtre de mise à jour, les montre avant d'installer. Elles restent dans **Réglages**,
bouton **Nouveautés**. « Essayer » mène à l'écran concerné, quand il y en a un.

## Développer

L'interface s'ouvre dans un navigateur face à un VPS simulé : vrai agent, vrai tmux, home jetable.

```bash
. scripts/env.sh
cargo build -p merja-agent -p merja-client --bins --example bridge
cd apps/desktop && npm ci
../../target/debug/examples/bridge --demo   # premier terminal
npm run dev:bridge                          # second terminal, http://127.0.0.1:1420
npm test && npm run test:app                # tests unitaires, puis parcours dans Chromium
```

Ce pont n'entre pas dans l'app livrée.

## Dépanner

| Symptôme | À faire |
|---|---|
| « L'identité du serveur a changé » | normal après une réinstallation du serveur : le retirer puis l'ajouter. Sinon, ne pas continuer |
| « Hors ligne » alors que le serveur répond | [dépanner l'agent](agent.md#dépanner) |
| Le serveur ne répond plus après plusieurs essais de connexion | l'adresse est peut-être bannie : attendre une heure, passer par une autre connexion Internet, ou lever le bannissement depuis la console de l'hébergeur |
| Un site ou un service ne répond plus après la protection | [ouvrir son port](#protéger-le-serveur) dans le pare-feu |
| Tunnel refusé | le serveur interdit `AllowTcpForwarding` : passer par Tailscale. Ouvrir une app en développement demande ce tunnel, même avec Tailscale |
| Une app en développement n'apparaît pas | la lancer depuis le dossier du projet, pas par Docker, et vérifier qu'elle répond en HTTP sur le serveur |
| Journal de l'app | lancer `Merja.app/Contents/MacOS/merja-desktop` dans un terminal, avec `MERJA_LOG=debug` |
