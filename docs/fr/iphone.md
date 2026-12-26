# L'app iPhone

[English](../en/iphone.md) · [Index](README.md) · [L'app Mac](app.md) · [L'agent](agent.md)

L'app parle directement à l'agent de votre serveur, par son adresse Tailscale. Aucun service de Relay n'est
entre les deux. Elle demande iOS 26.1.

**État au 26/12/2026** : essayée dans un simulateur, sur la démonstration et face à un faux agent, puis installée
sur un vrai iPhone par TestFlight, en test interne. Elle n'est pas ouverte au public. Ce qui reste à prouver est listé [plus bas](#pas-encore-prouvé).

## Relier un serveur

1. Installez Tailscale sur l'iPhone et connectez-le au compte que vous utilisez sur le Mac.
2. Ouvrez Relay sur l'iPhone et laissez l'écran d'accueil affiché. Il annonce le serveur trouvé : vérifiez son nom,
   puis touchez *Oui, relier*.

### Comment le serveur est trouvé

iOS ne laisse pas une app voir les autres machines du réseau Tailscale. C'est donc le serveur qui appelle l'iPhone, sur
le port 7411, et seulement un iPhone du même propriétaire. L'app Mac le fait aussi, tant qu'elle est ouverte. L'app
iPhone n'écoute que sur son écran d'accueil et dans son scanner, jamais ailleurs que sur son adresse Tailscale.

L'attente est de quelques secondes après *Ajouter un iPhone* sur le Mac ou `relay-agent pair`. Sinon elle est de dix
secondes le premier jour, puis d'une minute. Dès qu'un second appareil est relié, les appels cessent : pour un autre
iPhone, passez par *Ajouter un iPhone*.

Si vos règles d'accès Tailscale empêchent vos serveurs d'appeler vos appareils, gardez l'app Mac ouverte, ou ajoutez une
règle qui autorise le port 7411 vers vos appareils. Un serveur qui porte une étiquette Tailscale (`tag:…`) reconnaît son
propriétaire aux appareils déjà reliés par Tailscale.

### Avec un code

1. Affichez le code, au choix :
   - sur le serveur, dans un terminal : `relay-agent pair` ;
   - sur le Mac : *Réglages → Appareils autorisés → Ajouter un iPhone*.
2. Dans Relay sur l'iPhone, scannez le code. Il sert une fois et expire en cinq minutes.

Sans appareil photo, copiez le lien sous le code et collez-le dans le scanner de l'app.

Le code contient l'adresse, l'empreinte du certificat de l'agent et un code à usage unique. L'iPhone reçoit
son propre jeton, rangé dans le Trousseau de cet appareil. Il se révoque depuis le Mac ou un autre appareil.

### Mac éteint

L'iPhone n'a pas besoin du Mac. L'agent est un service du serveur : il tourne Mac fermé, garde les sessions ouvertes et
envoie lui-même les notifications. Il redémarre avec le serveur si celui-ci garde vos services après la déconnexion
(« linger »), ce que l'installation vérifie. L'iPhone le joint par Tailscale, connecté des deux côtés. Un serveur relié au Mac par un simple tunnel SSH n'a pas d'adresse pour l'iPhone :
`relay-agent pair` le dit.

L'app Mac installe l'agent qu'elle contient. Si elle est plus ancienne que celui du serveur, elle le remplace et l'iPhone
perd le suivi en direct et les notifications : gardez les deux apps dans la même version.

Pour se passer du Mac dès le départ, [installez l'agent à la main](agent.md#commandes), puis `relay-agent pair`.

« Essayer la démonstration » ouvre l'app sur des données enregistrées, sans serveur.

## Gérer ses agents

| Où | Ce que vous pouvez faire |
|---|---|
| **Agents** | voir qui travaille et à quelle étape, répondre, ouvrir, renommer, arrêter, rouvrir ou terminer une session |
| **Conversation** | lire et écrire, joindre des images, dicter, mettre des demandes à la suite, déplier les étapes et les fichiers modifiés, commandes `/`, suivre un sous-agent, changer de compte |
| **Terminal** | la même session, avec Échap, Tab, Ctrl, les signes utiles et un joystick pour les flèches ; pincer change la taille |
| **Projets** | état Git, apps en développement, fichiers modifiés, commits, branches, copies de travail, nouvelle session dans ce dossier |
| **Relectures** | pull requests : vérifications, fichiers, discussion, avis, fusion, relecture par une IA ; tickets GitHub |
| **Consommation** | ce qui reste à chaque compte, compte conseillé, jetons par jour et par projet |

Installer un outil, ajouter un compte ou protéger le serveur se fait toujours depuis le Mac.

**Dicter.** Touchez le micro du champ, parlez, puis la coche. Le texte rejoint votre brouillon et ne part jamais seul. Par
défaut, l'iPhone transcrit lui-même, sans rien envoyer à Apple. Pour mieux reconnaître les mots techniques, choisissez un
service dans **Réglages**, **Dictée** : [les mêmes que sur le Mac](app.md#dicter-un-message), avec un réglage partagé.

**Mettre à la suite.** Quand l'agent travaille, le bouton au bout du champ garde votre demande pour après. Votre serveur
l'enverra, iPhone éteint ou non. Touchez « … » sur une demande pour la modifier, l'envoyer maintenant ou la retirer :
[les mêmes règles que sur le Mac](app.md#mettre-des-demandes-à-la-suite).

**Une copie, ou une équipe.** Dans une nouvelle session, « Façon de travailler » donne à l'agent sa propre copie du projet, ou
le laisse diriger d'autres agents qui ont chacun la leur : [comme sur le Mac](app.md#travailler-dans-une-copie-ou-en-équipe).
La page du projet range l'équipe sous celle qui la dirige. Pour retirer une copie, glissez-la vers la gauche.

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
sur le Mac. L'app l'indique quand l'autre écran a repris la main, et propose d'adapter le terminal.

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
  ouvre une session dans une copie du projet. GitHub se connecte depuis le Mac.

## Mains libres et Siri

**Mains libres**, dans le menu d'une session ou celui du champ, ouvre une conversation à la voix avec Claude Code ou Codex.
Relay écoute, envoie après un silence, attend l'agent, lit un résumé de la réponse puis réécoute. Il faut la
dictée : le service réglé, ou la reconnaissance de l'iPhone.

- « Stop » quitte. « Suite » lit la suite d'une longue réponse. La voix et les mots reconnus sont en français.
- Les questions se répondent à la voix, par un numéro, un choix ou quelques mots. Après trois essais sans succès, ou pour
  une réponse secrète, elles attendent à l'écran.
- **La voix n'autorise rien** : une autorisation ou un plan est lu, puis attend votre doigt.
- Toucher la goutte finit votre phrase, interrompt la lecture ou reprend après une pause. Trois silences de suite, ou des
  écouteurs retirés, mettent en pause.
- Gardez Relay ouvert : verrouillée ou rangée, l'app ne lit plus. La boucle reprend au retour.

**Siri**, sans ouvrir l'app :

- « Demander à un agent avec Relay » envoie une demande ;
- « Dernière réponse de Relay » dit la dernière réponse, ou que l'agent vous attend. Rien ne s'autorise d'ici.

Sans session nommée, Siri prend la dernière à avoir bougé ; pour la dernière réponse, une session qui attend passe
devant. Si le verrou Face ID de Relay est actif, Siri refuse ces deux commandes. Sinon elles sont prévues iPhone verrouillé,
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

## Dynamic Island, écran verrouillé et widgets

Une seule activité en direct résume tout le serveur : la session la plus importante, son étape, son temps et la
demande qui attend. Elle propose les réponses courtes. Téléphone verrouillé, iOS demande Face ID avant d'envoyer.

- App ouverte : elle la tient à jour elle-même.
- App fermée : c'est votre serveur qui l'écrit, à condition d'avoir la [clé d'envoi](#envois-du-serveur).
- Une activité vit au plus huit heures ; Relay en relance une avant, si un agent travaille encore.

Il y a aussi deux widgets (agents, limites des comptes), un bouton « Nouvelle session » pour le centre de
contrôle, et des raccourcis Siri : « Que font mes agents dans Relay ». Pour envoyer une demande à la voix, voir
[Mains libres et Siri](#mains-libres-et-siri).

**Continuer.** La notification d'un agent qui a fini porte un bouton *Continuer* : écrivez ou dictez la suite, iOS demande le
déverrouillage, et le message part sans ouvrir l'app. S'il ne part pas, une notification le dit et le texte est gardé dans le
champ de la conversation. Après un envoi incertain, rien ne se renvoie d'un geste : vérifiez la conversation. Le bouton
manque quand Relay n'est pas sûr de la session concernée.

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
verrou Face ID de Relay rien n'est disponible. Passer à une autre app CarPlay suspend la conversation ; l'autorisation du
micro se donne sur l'iPhone. Aucun de ces écrans n'a été exécuté : à prouver.

Une fois le droit accordé :

1. Sur le portail développeur, activez sur l'identifiant de l'app la capacité CarPlay des apps vocales de conversation, puis
   régénérez les profils.
2. Mettez `RELAY_CARPLAY = 1` dans `apps/ios/Config/Relay.xcconfig`. Si `Local.xcconfig` impose
   `RELAY_APP_ENTITLEMENTS`, retirez cette ligne.
3. Compilez avec Xcode 26.4 ou plus récent.

## Envois du serveur

Prévenir un iPhone dont l'app est fermée passe par Apple. Votre serveur lui écrit lui-même, avec une clé de
votre compte développeur.

1. Sur developer.apple.com, *Certificates, Identifiers & Profiles → Keys*, créez une clé avec *Apple Push
   Notifications service (APNs)*. Le fichier `AuthKey_….p8` ne se télécharge qu'une fois.
2. Mettez-le dans Fichiers sur l'iPhone, puis *Réglages → Envois du serveur* : choisissez-le, complétez
   *Key ID* et *Team ID*.
3. Envoyez une notification d'essai.

Ce qu'il faut savoir :

- Le contenu part chiffré (AES-256-GCM), avec une clé que seuls cet iPhone et votre serveur connaissent. Apple
  voit un texte générique, « Un agent vous attend », le moment et la taille de l'envoi.
- La clé `.p8` reste sur le serveur, dans un fichier lisible par votre seul utilisateur, et n'en ressort pas.
  Elle permet d'envoyer des notifications à **toutes** les apps de votre compte développeur : gardez-la sur un
  serveur de confiance, et révoquez-la chez Apple au moindre doute.
- Elle doit venir du compte qui a signé l'app. Avec une app signée par quelqu'un d'autre, les envois sont
  impossibles : il n'existe pas de relais commun.

Une demande réglée en moins de trois secondes ne prévient personne. Une tâche de moins de vingt secondes ne
lance pas d'activité.

## Compiler

Il faut un Mac avec Xcode 26.4 ou plus récent, même CarPlay inactif (vérifiez la version réglée dans Xcode Cloud), et Xcode 27 pour un iPhone passé à iOS 27. L'app a été compilée avec
Xcode 26.6, et archivée avec Xcode 27.3. `apps/ios/Relay.xcodeproj` s'ouvre directement.

Pour un vrai iPhone, créez `apps/ios/Config/Local.xcconfig`, ignoré par Git :

```
DEVELOPMENT_TEAM = votre Team ID
RELAY_BUNDLE_ID = votre.identifiant
```

L'identifiant et le groupe d'apps `group.<identifiant>` doivent exister dans votre compte. Xcode les crée au
premier lancement avec la signature automatique. À la première compilation, Xcode demande d'approuver le plugin
`SwiftTermBuildInfoPlugin` : acceptez, il écrit la version du terminal. Publier : [publier.md](publier.md#app-iphone).

### Avec Xcode Cloud

L'abonnement développeur d'Apple comprend 25 heures de compilation par mois. L'app arrive par TestFlight, sans câble. Il
faut une adhésion active et les droits d'administration du dépôt GitHub.

1. Dans Xcode, clonez le dépôt et choisissez votre branche : un dossier ZIP ne convient pas, Xcode Cloud lit l'adresse du
   dépôt dans Git. Lancez d'abord l'app une fois sur l'iPhone, ce qui crée les identifiants et le groupe d'apps.
2. Dans *Signing & Capabilities*, cible *Relay*, écrivez l'identifiant en toutes lettres : Xcode ne le lit pas toujours
   dans un fichier `.xcconfig`.
3. *Report navigator → Cloud → Get Started* : choisissez *Relay*, puis *Edit Workflow*. Dans *Branch Changes*, remplacez la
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

`ci_scripts/ci_post_clone.sh` donne votre équipe au projet et approuve le plugin de SwiftTerm. Les versions des paquets
sont figées dans `Package.resolved` : gardez ce fichier dans Git, Xcode Cloud s'arrête sans lui.

### Avec un compte Apple gratuit, ou pas encore validé

Apple n'ouvre pas ses envois à un compte gratuit : Xcode refuserait de signer l'app telle quelle. Écrivez plutôt ceci
dans `Local.xcconfig` :

```
RELAY_BUNDLE_ID = votre.identifiant.essai
RELAY_APP_ENTITLEMENTS = Config/Extension.entitlements
```

1. Dans Xcode, *Settings → Accounts* : ajoutez votre compte Apple.
2. Projet *Relay*, onglet *Signing & Capabilities* : choisissez votre équipe pour *Relay*, *RelayIsland*,
   *RelayNotice* et *RelayWatch*.
3. Branchez l'iPhone, activez *Réglages → Confidentialité et sécurité → Mode développeur*, puis lancez l'app.
4. Au premier lancement, autorisez votre compte dans *Réglages → Général → VPN et gestion de l'appareil*.

L'app expire au bout de sept jours : relancez-la depuis Xcode. L'île et les notifications ne vivent que lorsque l'app est
ouverte. L'identifiant d'essai laisse le vrai libre pour le compte payant. Une fois celui-ci validé, retirez ces deux
lignes, choisissez la nouvelle équipe et reliez le serveur de nouveau.

```bash
apps/ios/scripts/test-kit.sh              # cœur Swift, sous Linux (Docker)
node apps/ios/scripts/types.mjs           # modèles, après un changement de l'API ; --check vérifie
apps/ios/scripts/record.py                # réponses de la démonstration, face au vrai agent
bash apps/ios/scripts/build.sh simulateur # sur un Mac
bash apps/ios/scripts/try.sh light        # essais et captures dans un simulateur
bash apps/ios/scripts/build.sh montre     # app de la montre ; try.sh montre la capture
```

Sans Mac, poussez une branche `ci/ios…` : `ios.yml` compile, essaie en clair et en sombre, et garde les captures
cinq jours. Sur un dépôt privé, une minute de Mac chez GitHub compte dix fois plus qu'une minute de Linux : une ligne
`Essais : test4Ile` dans le message du commit ne lance que cet essai.

## Dépanner

| Ce que dit l'app | Que faire |
|---|---|
| Le serveur ne répond pas | ouvrir Tailscale sur l'iPhone et vérifier qu'il est connecté |
| L'identité du serveur a changé | normal après une réinstallation de l'agent : retirer le serveur, le relier de nouveau. Sinon, ne pas continuer |
| Cet iPhone n'est plus autorisé | l'accès a été révoqué : relier de nouveau |
| Juste après une installation, toucher *Autoriser* dans l'île ne fait rien | attendre quelques secondes et recommencer : iOS n'a pas encore recensé les boutons de l'app (constaté dans un simulateur). Rien n'est autorisé par erreur |
| Les envois restent « En attente » | autoriser les notifications ; une app installée par Xcode et une app TestFlight n'utilisent pas le même service d'Apple, Relay le détecte à l'inscription |

## Pas encore prouvé

- Serveur trouvé tout seul sur un vrai iPhone : l'agent a été essayé avec un faux téléphone à une vraie adresse Tailscale,
  l'app dans un simulateur.
- Annonce d'une nouvelle version, qui ouvre TestFlight : la fenêtre est essayée dans un simulateur, sans TestFlight.
- Lecture du QR code par l'appareil photo, liaison à travers le vrai tunnel de Tailscale et reprise en passant du Wi-Fi
  au réseau mobile. Dans le simulateur, la liaison passe par une adresse de la même plage.
- Envois réels par Apple : île app fermée, notifications, relance avant huit heures.
- Face ID, retour haptique, gestes et fluidité sous un vrai doigt.
- Trousseau partagé entre l'app et ses extensions, qui demande une app signée.
- Une app en développement ouverte sur un vrai iPhone, en réseau mobile, avec un gros projet. Dans le simulateur, la page
  passe par un faux agent.
- Dictée : le micro, la reconnaissance de l'iPhone et un vrai service. Le simulateur joue une dictée d'exemple.
- Mains libres : le micro et la détection du silence, en voiture compris, le Bluetooth, un appel entrant, la voix, le
  capteur de proximité, le retour après verrouillage.
- Commandes Siri, iPhone verrouillé compris.
- Résumé du jour, rappel quotidien, tâches programmées, demandes enregistrées, recherche, retour en arrière et tickets sur un
  vrai iPhone, avec de vrais agents.
- Annotation : dessin au doigt puis zoom sans trait parasite, envoi après un zoom, vraie dictée, VoiceOver.
- « Continuer » depuis une vraie notification, sur l'iPhone et sur la montre.
- Apple Watch : liaison avec l'iPhone, app de l'iPhone réveillée, envoi différé, dictée, autorisations, signature.
- CarPlay : tout, faute du droit d'Apple et d'une voiture.
- Installation avec un compte Apple gratuit.
