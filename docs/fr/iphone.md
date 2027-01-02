# L'app iPhone

[English](../en/iphone.md) · [Index](README.md) · [L'app Mac](app.md) · [L'agent](agent.md)

L'app parle directement à l'agent de votre serveur, par son adresse Tailscale. Aucun service de Merja n'est
entre les deux. Elle demande iOS 26.1. Elle parle français, anglais et arabe, selon la langue de l'iPhone ; iOS permet
d'en changer pour Merja seule, dans ses propres réglages. L'anglais et l'arabe ont été essayés dans un simulateur, pas encore
sur un vrai iPhone.

**État au 26/12/2026** : essayée dans un simulateur, sur la démonstration et face à un faux agent, puis installée
sur un vrai iPhone par TestFlight, en test interne. Elle n'est pas ouverte au public. Ce qui reste à prouver est listé [plus bas](#pas-encore-prouvé).

## Relier un serveur

1. Installez Tailscale sur l'iPhone et connectez-le au compte que vous utilisez sur le Mac.
2. Ouvrez Merja sur l'iPhone et laissez l'écran d'accueil affiché. Il annonce le serveur trouvé : vérifiez son nom,
   puis touchez *Oui, relier*.

### Comment le serveur est trouvé

iOS ne laisse pas une app voir les autres machines du réseau Tailscale. C'est donc le serveur qui appelle l'iPhone, sur
le port 7411, et seulement un iPhone du même propriétaire. L'app Mac le fait aussi, tant qu'elle est ouverte. L'app
iPhone n'écoute que sur son écran d'accueil et dans son scanner, jamais ailleurs que sur son adresse Tailscale.

L'attente est de quelques secondes après *Ajouter un iPhone* sur le Mac ou `merja-agent pair`. Sinon elle est de dix
secondes le premier jour, puis d'une minute. Dès qu'un second appareil est relié, les appels cessent : pour un autre
iPhone, passez par *Ajouter un iPhone*.

Si vos règles d'accès Tailscale empêchent vos serveurs d'appeler vos appareils, gardez l'app Mac ouverte, ou ajoutez une
règle qui autorise le port 7411 vers vos appareils. Un serveur qui porte une étiquette Tailscale (`tag:…`) reconnaît son
propriétaire aux appareils déjà reliés par Tailscale.

### Avec un code

1. Affichez le code, au choix :
   - sur le serveur, dans un terminal : `merja-agent pair` ;
   - sur le Mac : *Réglages → Appareils autorisés → Ajouter un iPhone*.
2. Dans Merja sur l'iPhone, scannez le code. Il sert une fois et expire en cinq minutes.

Sans appareil photo, copiez le lien sous le code et collez-le dans le scanner de l'app.

Le code contient l'adresse, l'empreinte du certificat de l'agent et un code à usage unique. L'iPhone reçoit
son propre jeton, rangé dans le Trousseau de cet appareil. Il se révoque depuis le Mac ou un autre appareil.

### Configurer un serveur sans ordinateur

Il faut un serveur Linux (un VPS ou une machine chez vous), son utilisateur et son mot de passe, et Tailscale sur l'iPhone.
Sur l'écran d'accueil ou dans les réglages, *Configurer un serveur* :

1. **Choisissez la machine.** Merja propose celles qui répondent en SSH sur votre Wi-Fi, et celles de votre réseau Tailscale
   qui portent un nom courant (`ubuntu`, `raspberrypi`, `proxmox`…). Sinon, tapez son nom ou son adresse IP. `utilisateur@adresse`
   et `adresse:port` sont compris.
2. **Connectez-vous**, avec le mot de passe du serveur. Merja ne l'enregistre pas. Si le serveur n'accepte que les clés, l'app
   en crée une et vous donne la ligne à coller chez votre hébergeur ou dans `~/.ssh/authorized_keys`. Avec Tailscale SSH, rien
   n'est demandé.
3. **Relisez ce que Merja a trouvé**, puis installez. Si Tailscale manque sur le serveur, l'app ouvre un terminal où la
   commande est déjà écrite : c'est vous qui la lancez et qui tapez votre mot de passe.
4. **L'iPhone se relie tout seul**, sans QR code. Il reste à installer Claude Code ou Codex, dans *Réglages → Outils IA*.

Un serveur qui a déjà Merja n'est ni réinstallé ni mis à jour : l'iPhone s'y relie.

**Voir toutes ses machines Tailscale.** iOS ne donne pas cette liste à une app. Pour l'obtenir, créez dans la console de Tailscale
un client OAuth limité à la lecture des appareils (*Trust credentials*, droit *Devices : Core, Read*), puis collez sa clé dans
l'app. Elle sert une fois, à cet instant, et n'est pas enregistrée. Vous pouvez ensuite la révoquer.

**Ce qui protège l'installation.** L'empreinte du serveur est montrée avant tout envoi du mot de passe, et une empreinte qui
change arrête tout. Le serveur télécharge l'agent publié sur GitHub ; l'iPhone vérifie sa signature avant qu'il puisse être
lancé. S'il n'atteint pas GitHub, l'iPhone télécharge l'agent et le lui envoie. L'agent s'installe dans votre dossier personnel,
sans droits administrateur.

**Limites.** Le serveur doit présenter une clé Ed25519 ou ECDSA et accepter AES-GCM, ce que fait OpenSSH par défaut. Une
connexion qui demande un second code n'est pas prise en charge. Il faut `b2sum`, présent sur Debian, Ubuntu et Fedora.

### Mac éteint

L'iPhone n'a pas besoin du Mac. L'agent est un service du serveur : il tourne Mac fermé, garde les sessions ouvertes et
envoie lui-même les notifications. Il redémarre avec le serveur si celui-ci garde vos services après la déconnexion
(« linger »), ce que l'installation vérifie. L'iPhone le joint par Tailscale, connecté des deux côtés. Un serveur relié au Mac par un simple tunnel SSH n'a pas d'adresse pour l'iPhone :
`merja-agent pair` le dit.

L'app Mac installe l'agent qu'elle contient. Si elle est plus ancienne que celui du serveur, elle le remplace et l'iPhone
perd le suivi en direct et les notifications : gardez les deux apps dans la même version.

**Mettre l'agent à jour sans le Mac.** *Réglages → État du serveur* montre la version de l'agent et celle qui est publiée.
« Installer la version … » demande votre accord, puis l'agent la télécharge lui-même, vérifie sa signature et redémarre. Les
sessions continuent. Si la nouvelle version ne tient pas, l'ancienne revient seule et l'écran donne la raison. « Revenir à la
version … » reprend celle d'avant. Il faut un agent publié avec cette possibilité (`agent.release`) : un agent plus ancien se met
à jour une dernière fois depuis le Mac. À prouver avec une vraie publication.

Pour se passer du Mac dès le départ, [configurez le serveur depuis l'iPhone](#configurer-un-serveur-sans-ordinateur).

« Essayer la démonstration » ouvre l'app sur des données enregistrées, sans serveur.

## Gérer ses agents

| Où | Ce que vous pouvez faire |
|---|---|
| **Agents** | voir qui travaille et à quelle étape, répondre, ouvrir, renommer, arrêter, rouvrir ou terminer une session |
| **Conversation** | lire et écrire, joindre des images et des fichiers, dicter, mettre des demandes à la suite, déplier les étapes et les fichiers modifiés, commandes `/`, suivre un sous-agent, changer de compte |
| **Terminal** | la même session, avec Échap, Tab, Ctrl, les signes utiles et un joystick pour les flèches ; pincer change la taille |
| **Projets** | état Git, apps en développement, fichiers modifiés, commits, branches, copies de travail, nouvelle session dans ce dossier |
| **Relectures** | pull requests : vérifications, fichiers, discussion, avis, fusion, relecture par une IA ; tickets GitHub |
| **Consommation** | ce qui reste à chaque compte, compte conseillé, jetons par jour et par projet |

### Préparer le serveur sans le Mac

Dans **Réglages** :

- **Outils IA** : installer Claude Code, Codex ou un assistant d'un autre éditeur, les mettre à jour, laisser le serveur s'en
  charger, approuver d'office les nouveaux dossiers, alléger les captures d'écran. Un échec montre ses dernières lignes. S'il manque un programme au serveur,
  la commande à lancer s'affiche, et un terminal s'ouvre pour y taper votre mot de passe.
- **Comptes** : ajouter un compte, le connecter, renouveler une connexion qui expire.
- **Skills** : les conseillées, les banques, une adresse GitHub collée ; ce qu'une skill contient avant de l'installer, puis la
  mettre à jour ou la retirer. [Mêmes règles que sur le Mac](app.md#skills).
- **MCP et consignes** : l'état de chaque serveur MCP et sa connexion, et la lecture des `CLAUDE.md` et `AGENTS.md`.

**Projets**, **Ajouter un projet** copie un dépôt ou en crée un. **Relectures** installe l'outil de GitHub et le connecte.
**Consommation** signale les réglages qui coûtent cher et les retire.

Une connexion se fait dans un vrai terminal du serveur. Merja y lit l'adresse et le code affichés pour en faire des boutons :
ouvrir la page dans Safari, copier le code, coller la réponse. Il n'en garde rien. Le terminal se ferme avec l'écran.

Restent au Mac : la première installation par SSH, la protection du serveur, qui se vérifie par une nouvelle connexion SSH, et
le code qui relie un nouvel iPhone (ou `merja-agent pair`).

**Conversation ou terminal.** Le bouton en haut de la session passe de l'un à l'autre, et le choix est retenu pour chaque session.
Il apparaît aussi pour un agent lancé à la main ou par un autre programme :
[les mêmes règles que sur le Mac](app.md#chat-ou-terminal).

**Choisir un compte.** Avec plusieurs comptes, une nouvelle session montre ce qu'il reste à chacun et présélectionne le compte
conseillé, avec la raison. La même liste sert à changer de compte en cours de conversation :
[comment Merja conseille](app.md#plusieurs-comptes). *Réglages → Comptes* ajoute un compte trouvé sur le serveur, le renomme ou
l'oublie.

**Choisir la réflexion de l'IA.** Sous la première demande, Merja conseille combien l'IA doit réfléchir, avec la raison. Votre réglage
enregistré dans l'outil reste choisi s'il existe. Le même choix sert aux tâches programmées et aux tickets confiés ; dans une
conversation, il est dans le menu **Plus**. [Ce que permet chaque outil](outils.md#la-réflexion-de-lia).

**Voir ce qui a été contrôlé.** Après une modification du code, une ligne sous la dernière réponse dit quels tests, types, lint et build
ont tourné. Un toucher montre le détail et **Lancer les contrôles**. [Comme sur le Mac](app.md#ce-qui-a-été-contrôlé).

**Voir ce que pèse une session au départ.** Dans un projet, **Au départ d'une session** mesure consignes, skills et serveurs MCP, et coupe
ce qui n'y sert pas. [Comme sur le Mac](app.md#au-départ-dune-session).

**Voir ce qu'un agent attend.** Contrôles d'une pull request, serveur, autre session : l'attente est affichée au-dessus du champ, avec
son heure limite et un bouton **Ne plus attendre**. Merja écrit à l'agent quand c'est prêt, iPhone éteint ou non.

**Continuer dans une nouvelle session.** Dans le menu **Plus** d'une conversation, l'agent écrit une reprise que vous relisez, puis une
session neuve continue le travail, avec la même IA ou une autre. Si une demande n'a pas de rapport avec une longue conversation, une carte
propose de l'ouvrir à part. [Comme sur le Mac](app.md#continuer-dans-une-nouvelle-session).

**Joindre un PDF.** Comme sur le Mac, votre serveur en extrait le texte, et le champ le dit après l'envoi :
[les fichiers joints](app.md#chat-ou-terminal).

**Dicter.** Touchez le micro du champ, parlez, puis la coche. Le texte rejoint votre brouillon et ne part jamais seul. Par
défaut, l'iPhone transcrit lui-même, sans rien envoyer à Apple. Pour mieux reconnaître les mots techniques, choisissez un
service dans **Réglages**, **Dictée** : [les mêmes que sur le Mac](app.md#dicter-un-message), avec un réglage partagé. Avant
le premier envoi, l'iPhone demande votre accord, une fois par service. Si vous refusez, il transcrit seul. Vous changez d'avis
sur le même écran. Un service installé sur votre serveur (`127.0.0.1`) ne demande rien.

**Mettre à la suite.** Quand l'agent travaille, un bouton à côté du micro garde votre demande pour après. Votre serveur
l'enverra, iPhone éteint ou non. Touchez « … » sur une demande pour la modifier, l'envoyer maintenant ou la retirer :
[les mêmes règles que sur le Mac](app.md#mettre-des-demandes-à-la-suite).

**Une copie, ou une équipe.** Dans une nouvelle session, « Façon de travailler » donne à l'agent sa propre copie du projet, ou
le laisse diriger d'autres agents qui ont chacun la leur : [comme sur le Mac](app.md#travailler-dans-une-copie-ou-en-équipe).
La page du projet range l'équipe sous celle qui la dirige. Pour retirer une copie, glissez-la vers la gauche.
« Nom et note », au même endroit ou d'un appui long, lui donne un nom qui remplace sa branche ou son dossier, sur ses sessions aussi.
L'appui long propose de « Revenir au nom automatique » : [les mêmes règles que sur le Mac](app.md#travailler-dans-une-copie-ou-en-équipe).

**Relire et enregistrer.** Le menu « … » d'une session et la page du projet montrent ce que l'agent a changé, fichier par
fichier. Demandez une correction, ou choisissez les fichiers, écrivez un message et enregistrez :
[les mêmes règles que sur le Mac](app.md#relire-et-enregistrer). Pour une copie de travail, glissez sa ligne vers la gauche.

**Voir l'app en cours.** Quand un agent lance le site ou l'app qu'il code, un bouton l'ouvre depuis sa conversation, et la
page du projet liste toutes celles qui tournent. Vous la parcourez comme dans Safari, avec son rechargement à chaud. Une
page qui appelle son API par `localhost` la trouve aussi, si l'API est lancée depuis le même dossier. **Montrer à l'agent**
capture l'écran pour l'[annoter](#annoter-une-capture). Rien ne devient public : la page passe par la liaison chiffrée de
l'agent, et l'iPhone n'ouvre de port que pour lui-même, le temps de la visite. Chaque projet garde à part ses connexions
et ses préférences ; elles s'effacent quand vous retirez le serveur. Le serveur doit avoir un agent aussi récent que l'app.

Un terminal n'a qu'une taille, celle du dernier écran qui l'a ouvert. L'ouvrir sur l'iPhone le rétrécit aussi
sur le Mac, et la taille d'avant revient quand l'iPhone le quitte. L'app l'indique quand l'autre écran a repris la main, et
propose d'adapter le terminal.

## Annoter une capture

**Montrer à l'agent** ouvre la capture sous le titre *Annoter*. Un doigt dessine en rouge, deux doigts agrandissent et
déplacent. Vous pouvez annuler le dernier trait, tout effacer, écrire ou dicter une remarque. Quand plusieurs sessions sont
possibles, choisissez la destinataire.

L'agent reçoit la capture avec les traits, votre remarque, le chemin de la page (sans l'adresse ni ses paramètres) et la
taille de l'écran. L'envoi part tout de suite, sans emporter votre brouillon. Si une question attend sa réponse, la capture et
son texte vont dans le champ du message. Un envoi manqué laisse le dessin à l'écran.

## Retrouver, programmer, revenir en arrière

Ces écrans demandent un agent aussi récent que l'app. Ils suivent les règles du Mac.

- **Résumé du jour.** *Aujourd'hui*, en haut de la page Agents : les conversations, les commits, les tâches programmées et la
  consommation, avec des flèches pour changer de jour. Les jours suivent le fuseau de l'iPhone ; la consommation, celui du
  serveur. *Réglages → Rappel quotidien* envoie à l'heure choisie (18 h par défaut) une notification locale qui ne contient
  rien de la journée.
- **[Tâches programmées](app.md#tâches-programmées).** En haut de la page Agents : en créer, les suspendre, les lancer
  maintenant, relire leurs derniers passages. Le serveur les lance, iPhone éteint compris.
- **[Demandes enregistrées](app.md#réutiliser-une-demande).** Dans le bouton d'ajout à gauche du champ : en choisir une
  l'ajoute au brouillon, rien ne part. Elles se rangent dans **Réglages**, où un glissement les programme.
- **Recherche.** Le champ de la page Agents montre les sessions ouvertes, puis, à partir de trois caractères, les
  [conversations](app.md#retrouver-une-conversation) du serveur. En toucher une la rouvre.
- **[Retour en arrière](app.md#revenir-en-arrière).** Menu « … » d'une session Claude Code ou Codex, ou appui long sur une de
  vos demandes. Vous voyez ce qui changera avant de confirmer, et le retour s'annule.
- **[Tickets](app.md#tickets).** Dans Relectures, onglet *Tickets*, ceux qui vous sont confiés d'abord. *Confier à un agent*
  ouvre une session dans une copie du projet. GitHub se connecte depuis cet onglet.

## Mains libres et Siri

**Mains libres**, dans le menu d'une session ou celui du champ, ouvre une conversation à la voix avec Claude Code ou Codex.
Merja écoute, envoie après un silence, attend l'agent, lit un résumé de la réponse puis réécoute. Il faut la
dictée : le service réglé, ou la reconnaissance de l'iPhone.

- La voix et les mots de commande suivent la langue de l'app. En français, dites « stop », « arrête », « arrête-toi »,
  « stop merja » ou « arrête merja » pour quitter, et « suite », « la suite », « lis la suite », « continue » ou
  « continuer » pour la suite d'une longue réponse. En anglais : « stop », « stop it », « stop merja » ou « merja stop »,
  et « more », « read more », « read the rest », « continue », « go on » ou « keep going ». En arabe : « توقف », « قف »,
  « كفى » ou « اسكت », et « المزيد », « اقرأ الباقي », « أكمل », « تابع » ou « واصل ». La commande doit être la phrase
  entière. La reconnaissance de l'iPhone prend la langue qu'iOS lui donne par défaut ; qu'elle suive une langue
  choisie pour Merja seule est à prouver.
- Les questions se répondent à la voix, par un numéro, un choix ou quelques mots. Après trois essais sans succès, ou pour
  une réponse secrète, elles attendent à l'écran.
- **La voix n'autorise rien** : une autorisation ou un plan est lu, puis attend votre doigt.
- Toucher la goutte finit votre phrase, interrompt la lecture ou reprend après une pause. Trois silences de suite, ou des
  écouteurs retirés, mettent en pause.
- Gardez Merja ouvert : verrouillée ou rangée, l'app ne lit plus. La boucle reprend au retour.

**Siri**, sans ouvrir l'app. Les phrases existent en français, en anglais et en arabe :

- « Demander à un agent avec Merja » envoie une demande ;
- « Dernière réponse de Merja » dit la dernière réponse, ou que l'agent vous attend. Rien ne s'autorise d'ici.

Sans session nommée, Siri prend la dernière à avoir bougé ; pour la dernière réponse, une session qui attend passe
devant. Si le verrou Face ID de Merja est actif, Siri refuse ces deux commandes. Sinon elles sont prévues iPhone verrouillé,
après un premier déverrouillage depuis le démarrage.

Essayé dans un simulateur, sur la démonstration. Sur un vrai iPhone, tout cela reste à prouver.

## Répondre d'un geste

Une demande d'autorisation se glisse : vers la droite pour autoriser, vers la gauche pour refuser. Un cran se
sent sous le doigt quand le geste devient décidé ; revenir en arrière l'annule. Les boutons font la même chose.

- Une demande trop longue pour être lue en entier là où elle s'affiche ne s'y autorise pas. L'île et le widget ne
  proposent alors que « Refuser » et « Lire et répondre ».
- « Toujours autoriser » n'existe que sous un bouton, avec ce qu'il permet écrit en toutes lettres.
- *Réglages → Protection* ajoute Face ID avant d'autoriser. L'autorisation se donne alors dans l'app seulement :
  l'île et le widget ne gardent que le refus, et les notifications ouvrent la session.

## Être prévenu

Au premier lancement, iOS demande l'autorisation des notifications. Refusée, une ligne le rappelle en tête de l'écran
Agents, avec un bouton vers les réglages d'iOS ; elle se ferme. *Réglages → Être prévenu* signale aussi les notifications
urgentes et les activités en direct coupées dans iOS.

Le mode se choisit en premier :

| Mode | Ce que vous recevez |
|---|---|
| **Toujours** | notifications et activité en direct, même app fermée |
| **App ouverte** | tant que l'app est à l'écran ou en arrière-plan ; le serveur la réveille et elle écrit la notification. iOS peut retarder ce réveil, et ne réveille pas une app fermée. Agent avec `push.when` ; un agent plus ancien ne prévient que quand l'app est à l'écran |
| **Jamais** | ni notification ni activité, sur aucun serveur ; les filtres sont masqués |

Il se change aussi par un appui long sur l'icône de l'app, ou par un bouton du centre de contrôle qui passe au mode
suivant. Serveur injoignable, le choix est gardé et lui est transmis à la liaison suivante.

## Sons

Quatre moments s'entendent : votre message est parti, un agent attend votre réponse, un agent a terminé, une erreur ou une
limite. *Réglages → Être prévenu → Sons* coupe tout, règle le volume et choisit l'un des cinq styles, les mêmes que sur le
[Mac](app.md#sons). Chaque moment peut prendre le son d'un autre style, ou aucun. Un choix se fait entendre aussitôt, et
chaque moment s'écoute à part, sons coupés compris.

- **App à l'écran.** Les sons suivent le bouton silencieux et se mélangent à la musique. Un seul quand plusieurs sessions
  changent ensemble, la question d'abord. Rien à l'ouverture ni au retour dans l'app, pour une session neuve, pour un
  sous-agent, ni pendant une dictée ou les mains libres. Une notification du serveur affiché n'ajoute pas un second son.
- **App en arrière-plan ou fermée.** La notification porte le son choisi, au volume de la sonnerie de l'iPhone ; le mode
  silencieux coupe tout. Le volume de Merja ne compte pas, sauf à zéro, qui rend les notifications muettes. Une session en
  cours ne sonne jamais. Agent avec `push.sounds` ; un agent plus ancien garde le son d'iOS.

## Dynamic Island, écran verrouillé et widgets

Une seule activité en direct résume tout le serveur : la session la plus importante, son étape, son temps et la
demande qui attend. Elle propose les réponses courtes. Téléphone verrouillé, iOS demande Face ID avant d'envoyer.

- App ouverte : elle la tient à jour elle-même.
- App fermée : c'est [votre serveur](#envois-du-serveur) qui l'écrit.
- Une activité vit au plus huit heures ; Merja en relance une avant, si un agent travaille encore.
- Une seule activité par serveur : les doublons et celles d'un serveur retiré se terminent quand l'app s'ouvre. Retirée
  d'un geste, elle ne revient pas avant votre prochain retour dans l'app.
- Si l'île ne peut pas ouvrir son contenu, elle dit pourquoi et quoi faire. L'app garde pour cela, à côté du Trousseau,
  une copie de la seule clé de scellement (jamais le jeton d'accès) dans le dossier partagé avec ses extensions, exclue
  des sauvegardes. *Réglages → Envois du serveur* dit par où la dernière lecture est passée.

Il y a aussi deux widgets (agents, limites des comptes), un bouton « Nouvelle session » pour le centre de
contrôle, et des raccourcis Siri : « Que font mes agents dans Merja ». Pour envoyer une demande à la voix, voir
[Mains libres et Siri](#mains-libres-et-siri).

**Continuer.** La notification d'un agent qui a fini porte un bouton *Continuer* : écrivez ou dictez la suite, iOS demande le
déverrouillage, et le message part sans ouvrir l'app. S'il ne part pas, une notification le dit et le texte est gardé dans le
champ de la conversation. Après un envoi incertain, rien ne se renvoie d'un geste : vérifiez la conversation. Le bouton
manque quand Merja n'est pas sûr de la session concernée.

## Apple Watch

L'app de la montre demande watchOS 26. Elle passe par l'iPhone : elle ne joint jamais le serveur et ne reçoit ni jeton ni
adresse.

- Elle montre jusqu'à six conversations en cours, celles qui attendent d'abord, et la dernière réponse.
- Touchez *Parler* et dictez. Le message part après trois secondes, le temps d'annuler. Avec VoiceOver, rien ne part sans
  un geste.
- Elle répond aux questions, et autorise ou refuse quand les règles de la demande le permettent. Sinon elle renvoie à
  l'iPhone. Avec *Face ID avant d'autoriser*, l'autorisation se donne sur l'iPhone.
- iPhone injoignable : le message attend et part plus tard. Vous pouvez l'annuler tant qu'il n'est pas parti.
- Un envoi ne part qu'une fois. S'il reste sans réponse du serveur, elle affiche *Envoi incertain* et ne le renvoie pas seule.

Essayée par des captures dans un simulateur, avec des données inventées. Sur une vraie montre, tout reste à prouver.

## CarPlay

Préparé mais **inactif** : Apple doit d'abord accorder le droit. La voiture montrerait les conversations en cours ; en toucher
une ouvre une conversation [mains libres](#mains-libres-et-siri). Aucune autorisation ne se donne en voiture, et avec le
verrou Face ID de Merja rien n'est disponible. Passer à une autre app CarPlay suspend la conversation ; l'autorisation du
micro se donne sur l'iPhone. Aucun de ces écrans n'a été exécuté : à prouver.

Une fois le droit accordé :

1. Sur le portail développeur, activez sur l'identifiant de l'app la capacité CarPlay des apps vocales de conversation, puis
   régénérez les profils.
2. Mettez `MERJA_CARPLAY = 1` dans `apps/ios/Config/Merja.xcconfig`. Si `Local.xcconfig` impose
   `MERJA_APP_ENTITLEMENTS`, retirez cette ligne.
3. Compilez avec Xcode 26.4 ou plus récent.

## Envois du serveur

Prévenir un iPhone dont l'app est fermée passe par Apple, qui n'accepte un envoi que signé par l'éditeur de l'app. Il n'y a rien
à régler : autorisez les notifications, et votre serveur passe par le **relais de Merja**, qui signe pour lui. Agent avec
`push.relay` ; plus ancien, mettez-le à jour. *Réglages → Envois du serveur* envoie une notification d'essai.

- **Ce que votre serveur chiffre** (AES-256-GCM), avec une clé que seuls cet iPhone et lui connaissent : le nom du serveur, ceux des
  sessions, la commande à autoriser. Ni le relais ni Apple ne peuvent le lire.
- **Ce que le relais et Apple voient** : un texte générique, « Un agent vous attend », le type d'événement, le son, des
  identifiants techniques, le moment et la taille de l'envoi. Le relais voit aussi l'adresse IP de votre serveur.
- **Ce que le relais garde** : rien. Il n'a ni base de données ni journal, et refuse tout message qui contiendrait un texte lisible.
- **Qui peut s'en servir** : l'app Merja sur un vrai iPhone. Elle le prouve une fois auprès d'Apple (App Attest), reçoit un permis et le
  confie à vos serveurs.
- L'avancement d'un travail arrive sur l'île au plus une fois par minute par le relais. Une question, une fin ou une limite
  part tout de suite.

### Avec votre propre clé

Pour une app que vous avez signée vous-même, le relais ne vous reconnaît pas : videz `MERJA_RELAY` dans `Config/Local.xcconfig`, et
votre serveur écrira lui-même à Apple.

1. Sur developer.apple.com, *Certificates, Identifiers & Profiles → Keys*, créez une clé avec *Apple Push
   Notifications service (APNs)*. Le fichier `AuthKey_….p8` ne se télécharge qu'une fois.
2. Mettez-le dans Fichiers sur l'iPhone, puis *Réglages → Envois du serveur* : choisissez-le, complétez
   *Key ID* et *Team ID*.
3. Envoyez une notification d'essai.

La clé `.p8` reste sur le serveur, dans un fichier lisible par votre seul utilisateur, et n'en ressort pas. Elle permet d'envoyer des
notifications à **toutes** les apps de votre compte développeur : gardez-la sur un serveur de confiance, et révoquez-la chez Apple au
moindre doute. Un serveur qui a une clé n'utilise jamais le relais.

Une demande réglée en moins de trois secondes ne prévient personne. Une tâche de moins de vingt secondes ne
lance pas d'activité.

## Compiler

Il faut un Mac avec Xcode 26.4 ou plus récent, même CarPlay inactif (vérifiez la version réglée dans Xcode Cloud), et Xcode 27 pour un iPhone passé à iOS 27. L'app a été compilée avec
Xcode 26.6, et archivée avec Xcode 27.3. `apps/ios/Merja.xcodeproj` s'ouvre directement.

Pour un vrai iPhone, créez `apps/ios/Config/Local.xcconfig`, ignoré par Git :

```
DEVELOPMENT_TEAM = votre Team ID
MERJA_BUNDLE_ID = votre.identifiant
```

L'identifiant et le groupe d'apps `group.<identifiant>` doivent exister dans votre compte. Xcode les crée au
premier lancement avec la signature automatique. À la première compilation, Xcode demande d'approuver le plugin
`SwiftTermBuildInfoPlugin` : acceptez, il écrit la version du terminal. Publier : [publier.md](publier.md#app-iphone).

### Avec Xcode Cloud

L'abonnement développeur d'Apple comprend 25 heures de compilation par mois. L'app arrive par TestFlight, sans câble. Il
faut une adhésion active et les droits d'administration du dépôt GitHub.

1. Dans Xcode, clonez le dépôt et choisissez votre branche : un dossier ZIP ne convient pas, Xcode Cloud lit l'adresse du
   dépôt dans Git. Lancez d'abord l'app une fois sur l'iPhone, ce qui crée les identifiants et le groupe d'apps.
2. Dans *Signing & Capabilities*, cible *Merja*, écrivez l'identifiant en toutes lettres : Xcode ne le lit pas toujours
   dans un fichier `.xcconfig`.
3. *Report navigator → Cloud → Get Started* : choisissez *Merja*, puis *Edit Workflow*. Dans *Branch Changes*, remplacez la
   branche par défaut par la vôtre (*Custom Branches*). Gardez la seule action *Archive*, réglée sur *TestFlight (Internal
   Testing Only)*.
4. Autorisez l'accès à GitHub et laissez Xcode créer la fiche de l'app. Son nom doit être libre sur l'App Store : s'il est
   pris, choisissez-en un autre, celui affiché sous l'icône ne change pas. Lancez la première compilation.
5. Dans App Store Connect, onglet *TestFlight* de l'app, créez un groupe de test interne avec vous dedans. Il doit exister
   avant l'étape suivante.
6. Modifiez le workflow : *Post-Actions → TestFlight Internal Testing*, avec ce groupe. Les compilations suivantes arrivent
   seules ; ajoutez la première au groupe à la main.
7. Sur l'iPhone, installez TestFlight avec le même compte Apple.

Si l'archive réussit mais que l'export échoue (« Exporting for App Store Distribution failed »), il manque un droit chez
Apple, que Xcode Cloud ne crée pas toujours seul. Sur la page *Identifiers* de votre compte développeur : le groupe
`group.<identifiant>`, choisi dans *App Groups* pour l'app, `.island` et `.notice` ; l'App ID `.watchkitapp`, sans capacité ; *Push Notifications* et *Time Sensitive
Notifications* pour l'app seule. Relancez ensuite la compilation.

`ci_scripts/ci_post_clone.sh` donne au projet votre équipe et l'identifiant de votre fiche, et approuve le plugin de SwiftTerm. Les versions des paquets
sont figées dans `Package.resolved` : gardez ce fichier dans Git, Xcode Cloud s'arrête sans lui.

### Avec un compte Apple gratuit, ou pas encore validé

Apple n'ouvre pas ses envois à un compte gratuit : Xcode refuserait de signer l'app telle quelle. Écrivez plutôt ceci
dans `Local.xcconfig` :

```
MERJA_BUNDLE_ID = votre.identifiant.essai
MERJA_APP_ENTITLEMENTS = Config/Extension.entitlements
```

1. Dans Xcode, *Settings → Accounts* : ajoutez votre compte Apple.
2. Projet *Merja*, onglet *Signing & Capabilities* : choisissez votre équipe pour *Merja*, *MerjaIsland*,
   *MerjaNotice* et *MerjaWatch*.
3. Branchez l'iPhone, activez *Réglages → Confidentialité et sécurité → Mode développeur*, puis lancez l'app.
4. Au premier lancement, autorisez votre compte dans *Réglages → Général → VPN et gestion de l'appareil*.

L'app expire au bout de sept jours : relancez-la depuis Xcode. L'île et les notifications ne vivent que lorsque l'app est
ouverte. L'identifiant d'essai laisse le vrai libre pour le compte payant. Une fois celui-ci validé, retirez ces deux
lignes, choisissez la nouvelle équipe et reliez le serveur de nouveau.

```bash
apps/ios/scripts/test-kit.sh              # cœur Swift, sous Linux (Docker)
apps/ios/scripts/test-ssh.sh              # installation d'un serveur : vrai sshd, agent publié (Docker, réseau)
node apps/ios/scripts/types.mjs           # modèles, après un changement de l'API ; --check vérifie
apps/ios/scripts/record.py                # réponses de la démonstration, face au vrai agent
bash apps/ios/scripts/build.sh simulateur # sur un Mac
bash apps/ios/scripts/try.sh light        # essais et captures dans un simulateur
bash apps/ios/scripts/build.sh montre     # app de la montre ; try.sh montre la capture
```

Sans Mac, poussez une branche `ci/ios…` : `ios.yml` compile, essaie en clair et en sombre, et garde les captures
cinq jours. Sur un dépôt privé, une minute de Mac chez GitHub compte dix fois plus qu'une minute de Linux : une ligne
`Essais : test4Ile` dans le message du commit ne lance que cet essai.

L'app se compile une fois, puis huit groupes d'essais se la partagent. Ces Mac n'ont que trois cœurs et un simulateur les
occupe tous : `try.sh` y multiplie les attentes par quatre et signale chaque étape plus lente que prévu (`LENT`). Un appui que le simulateur a perdu (`APPUI PERDU`) et un parcours arrêté par une
panne du simulateur (`REJOUÉ`) repassent une fois ; un parcours qui échoue sur ce que montre l'app, jamais. Avant
de relancer un essai qui échoue, lisez ses journaux : `blocages-*.log` donne la pile de l'app chaque fois que son écran
s'est figé plus d'une seconde et demie, `charge-*.log` ce qui occupait le Mac.

## Dépanner

| Ce que dit l'app | Que faire |
|---|---|
| Le serveur ne répond pas | ouvrir Tailscale sur l'iPhone et vérifier qu'il est connecté |
| L'identité du serveur a changé | normal après une réinstallation de l'agent : retirer le serveur, le relier de nouveau. Sinon, ne pas continuer |
| Cet iPhone n'est plus autorisé | l'accès a été révoqué : relier de nouveau |
| Juste après une installation, toucher *Autoriser* dans l'île ne fait rien | attendre quelques secondes et recommencer : iOS n'a pas encore recensé les boutons de l'app (constaté dans un simulateur). Rien n'est autorisé par erreur |
| Les envois restent « En attente » | autoriser les notifications ; une app installée par Xcode et une app TestFlight n'utilisent pas le même service d'Apple, Merja le détecte à l'inscription |

## Pas encore prouvé

- Configurer un serveur sans ordinateur : essayé sur un vrai iPhone et un vrai VPS, avec la recherche sur le Wi-Fi et sur
  Tailscale. Restent la liste complète par clé, Tailscale SSH, un serveur ARM et un serveur qui n'atteint pas GitHub.
- Serveur trouvé tout seul sur un vrai iPhone : l'agent a été essayé avec un faux téléphone à une vraie adresse Tailscale,
  l'app dans un simulateur.
- Annonce d'une nouvelle version, qui ouvre TestFlight : la fenêtre est essayée dans un simulateur, sans TestFlight.
- Reprise en passant du Wi-Fi au réseau mobile.
- Envois réels par Apple : île app fermée, notifications, relance avant huit heures.
- Retour haptique, gestes et fluidité sous un vrai doigt.
- Trousseau partagé entre l'app et ses extensions, qui demande une app signée, et la copie de secours de la clé.
- Modes de notification : réveil en arrière-plan, notification écrite par l'app, raccourcis de l'icône, bouton du centre de
  contrôle, demande d'autorisation au premier lancement.
- Sons : l'écoute, le volume, le bouton silencieux, le mélange avec la musique, le silence pendant une dictée ou les mains
  libres, et le son d'une notification envoyée par Apple ou écrite par l'app.
- Activités en double ou balayées, sur un vrai iPhone.
- Une app en développement ouverte sur un vrai iPhone, en réseau mobile, avec un gros projet. Dans le simulateur, la page
  passe par un faux agent.
- Dictée : le micro, la reconnaissance de l'iPhone et un vrai service. Le simulateur joue une dictée d'exemple.
- Mains libres : en voiture, avec le Bluetooth, un appel entrant, le capteur de proximité et le retour après verrouillage.
- Commandes Siri, iPhone verrouillé.
- Résumé du jour, rappel quotidien, tâches programmées, demandes enregistrées, recherche, retour en arrière et tickets sur un
  vrai iPhone, avec de vrais agents.
- Annotation : dessin au doigt puis zoom sans trait parasite, envoi après un zoom, vraie dictée, VoiceOver.
- « Continuer » depuis une vraie notification, sur l'iPhone et sur la montre.
- CarPlay : tout, faute du droit d'Apple et d'une voiture.
- Installation avec un compte Apple gratuit.
- Choix du compte, gestion des comptes, fichiers joints et conversation d'un agent lancé à la main, sur un vrai iPhone.
