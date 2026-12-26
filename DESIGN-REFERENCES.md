# Références d'interface Relay (nom provisoire)

Date : 2026-12-22. Recherche faite avant tout code d'interface. Stack visée : React et TypeScript dans Tauri (`ARCHITECTURE.md`).
Les mesures sont estimées à l'oeil sur des vignettes (800 px de large pour Refero), pas relevées dans les fichiers sources.

## Recherches exécutées

| Service | Requête | Résultat |
|---|---|---|
| 21st | barre latérale projets et sessions | Utile : arbre imbriqué, pied avec quota |
| 21st | command palette | Utile |
| 21st | stepper, checklist d'onboarding | Utile |
| 21st | jauge de quota avec réinitialisation | Utile |
| 21st | fichiers modifiés avec statistiques | Très utile |
| 21st | bannière de mise à jour | Moyen |
| 21st | états vides | Moyen, très génériques |
| Refero | terminal Warp avec onglets | Inutile pour Warp (Linear, Weavy) |
| Refero | barre latérale Linear | Très utile |
| Refero | palette Raycast avec raccourcis | Utile |
| Refero | machines Tailscale (2 requêtes) | Aucune capture Tailscale |
| Refero | ajout de serveur, commandes, attente | Très utile |
| Refero | limites 5 h et semaine | Moyen, aucun écran à fenêtres 5 h / 7 j |
| Refero | client git, fichiers et commits | Faible (GitHub web daté) |
| Refero | réglages MCP avec statut | Utile |
| Refero | hors ligne, reconnexion | Faible |
| Refero | terminal avec sessions d'agent | Utile (Factory) |
| Subframe | app développeur calme, barre latérale, terminal | Faible : surtout des landing pages. Aucun projet touché |
| Palate | guide, 1 recherche, 1 capture (trunk.io) | Faible : landing pages, pas d'écrans d'application |
| Bencho | registre, `context-meter.json`, LICENSE | Rien à intégrer (voir plus bas) |
| 21st | liste de réglages de sécurité avec état | Moyen : structure de ligne seulement |
| Refero | bilan de sécurité, état de chaque protection | Utile (Lovable) |
| Bencho | registre, bloc `checklist` | Rien à intégrer, des cases natives suffisent |

## Références retenues par écran

### 1. Onboarding en 5 étapes
- [Laravel Cloud, choix du dépôt](https://refero.design/pages/0dd5675a-c17b-452d-a66c-a161ad111e2a) : colonne centrée d'environ 340 px, étapes verticales reliées par un filet. Les étapes faites tiennent sur une ligne grise avec pastille verte, seule l'étape courante se déplie. On en tire la structure des 5 étapes.
- [Appwrite, ajout de plateforme](https://refero.design/pages/b25dbf20-e7ea-4d1a-92c6-80449a5f800c) : phrases numérotées, blocs de commande à bordure 1 px avec copie à droite, panneau séparé « en attente de connexion ». On en tire « commande montrée puis exécutée », l'état vivant restant à côté.
- [Alloy, connexion GitHub](https://refero.design/pages/52067991-c4e1-4bf6-b208-1601edffacc9) : 3 lignes, pastille faite / courante / à venir, une action alignée à droite par ligne. Bon modèle pour « terminaux IA à connecter » (Claude Code, Codex) et la vérification finale.
- Composant : [Onboarding Checklist](https://21st.dev/@ssychui/components/onboarding-checklist), liste nue avec compteur 0/4, sans carte.

### 2. Fenêtre principale
- [Linear, liste d'issues](https://refero.design/pages/58ac6637-2009-4f3e-86c3-382b0dbfd942) : barre latérale d'environ 18 % de la largeur, plus sombre que le contenu ; contenu dans un panneau en retrait bordé de 1 px ; lignes compactes ; intertitres gris en casse normale ; ligne active en aplat discret à coins arrondis ; onglets en boutons bordés au-dessus de la liste.
- [Linear, thème clair](https://refero.design/pages/ab6ce0f5-7d32-4e4e-bdd4-d47a817c1d3e) : fond latéral gris très pâle, panneau blanc ; menu de statut avec raccourci chiffré à droite de chaque entrée.
- [AI Sidebar](https://21st.dev/@my/components/ai-sidebar) : arbre dossier puis fichiers, retrait régulier, élément actif en fond pâle. Modèle projets puis sessions, limité à 2 niveaux.
- [Factory, connexion à la machine](https://refero.design/pages/23865dd7-b87c-4344-9299-d8c5b83a6220) : barre haute fine, à droite un point vert suivi de « remote / workspace ». On en tire un indicateur serveur permanent et textuel.

### 3. Projet
- [Changed Files](https://21st.dev/@aadixc0de/components/changed-files) : une ligne par fichier avec lettre M/A/R/D colorée, chemin en monospace au dossier grisé et troncature par le début, totaux +/- alignés à droite. À reprendre presque tel quel, sans les 5 carrés de proportion.
- [Laravel Cloud, applications](https://refero.design/pages/7274812a-fea8-4aa5-957b-3440b64580f3) : en-tête de projet avec dépôt à droite, sous-ligne avec environnement, message du dernier commit et ancienneté. Modèle pour « derniers commits » et sessions du projet (en liste, pas en cartes).
- Clonage : [sélecteur de dépôt Alloy](https://refero.design/pages/52067991-c4e1-4bf6-b208-1601edffacc9), champ de recherche dans un menu court.

### 4. Consommation
- [Laravel Cloud, usage](https://refero.design/pages/32ce8929-8320-466b-b9ca-3d20a8fc1788) : libellé à gauche, valeur « X of Y » au-dessus d'une barre fine, date de réinitialisation à droite ; une valeur absente s'écrit par un simple tiret gris dans le tableau.
- [Rate Limit Meter](https://21st.dev/@astralyxdev/components/rate-limit-meter) : « resets in 22 minutes » en haut à droite, grand reste chiffré, barre qui ne change de couleur que près de la limite.
- Ce qu'on en tire : une ligne par compte et par terminal, deux barres 5 h et 7 j côte à côte. « Indisponible » écrit en toutes lettres sur piste hachurée, jamais une barre à 0 %.

### 5. MCP, skills, consignes (lecture seule)
- [MWM, intégrations](https://refero.design/pages/95f14d2a-61fe-4fc0-a368-af7c876c04b5) : un seul conteneur, lignes séparées par des filets, icône, nom, une phrase, statut à droite (connecté, à configurer).
- [Spyglass, MCP](https://refero.design/pages/00bef0e8-14db-47ce-9d1e-b6e00d9ab9a7) : état vide en zone pointillée avec une phrase sur la marche à suivre.

### 6. Réglages
- [Laravel Cloud, API et MCP](https://refero.design/pages/883cfa5b-14ed-4ad8-90e7-f1805c7ae98a) : navigation latérale simple, lignes d'objets avec métadonnées en gris (créé par, dernière utilisation, expiration) et menu « … ». Modèle pour les appareils.
- [Weekrise, appareils](https://refero.design/pages/63b5bded-2ea1-4504-bdf8-7cde7920082d) : tableau clé / valeur à filets, très lisible pour un non-spécialiste. Modèle pour la fiche serveur.

### 7. États et mise à jour
- [Connexion échouée](https://refero.design/pages/63c14841-9e57-469f-96bd-bfce360dde34) : erreur en bandeau pâle juste au-dessus du bouton « réessayer ». L'erreur reste près de l'action.
- [Project Banner](https://21st.dev/@shugar/components/project-banner) : bandeau d'une ligne, icône, fait, action en lien. Modèle pour hors ligne et reconnexion.
- [Update Available Banner](https://21st.dev/@felipemenezes098/components/banner-04) : titre avec version, « Later » discret et « Update now » plein. À réduire à une ligne.
- [Offline Empty State](https://21st.dev/@bundui/components/empty8) : utile pour le seul cas où rien n'a jamais été chargé.
- Session interrompue : non trouvé. Proposition à valider : garder la sortie du terminal visible, grisée, avec une ligne « Session interrompue à 14:02, reprendre ».

### 8. Palette de commandes
- [Raycast, store](https://refero.design/pages/d907406e-b209-461b-a53a-bf87e3c406b6) : champ sans cadre en tête, lignes d'environ 34 px (icône, titre, description grise), sélection en aplat avec touche Entrée affichée.
- [Linear, apprentissage de la palette](https://refero.design/pages/7be65bdd-5156-44c6-94c1-61cd115b0d83) : puce de contexte au-dessus du champ, raccourci par ligne ; la palette s'enseigne pendant l'onboarding.
- [Command Palette](https://21st.dev/@infiniterraetincelle/components/command-palette) : groupes, touches à droite, pied « naviguer, ouvrir, fermer ».

### Protection du serveur
- [Lovable, sécurité](https://refero.design/pages/4999e3a0-adee-4d18-b722-c58f42727bcc) : une seule liste à cocher et un seul bouton pour tout corriger. Le bandeau vert et les étiquettes « Critical » sont écartés.
- [Server Settings Toggle](https://21st.dev/@cnippet-dev/components/v-toggle-14) : libellé, puis état en une ligne. Une carte par réglage : écartée.
- Subframe et Palate non consultés pour cet écran : leurs catalogues sont des pages de présentation.

## Bencho
Licence MIT (nom et mascotte exclus). `context-meter` dépend de `framer-motion` et de `bencho-tokens` : écarté, un quota est une valeur avec échéance, pas une répartition, et la dépendance ne se justifie pas. Aucun autre bloc retenu (les descriptions seules ont été lues).

## Écarté
- Grilles de cartes (Linear intégrations, Enode, Intercom) : contraire à la demande.
- Modales illustrées et onboarding à dégradés (Discord, Doppler, Delphi, Clay) : dégradés violets, blobs, ton jeu.
- Jauges isométriques ou illustrées (21st) et graphiques d'usage (Cartesia, Gladia) : décor sans réponse à « combien me reste-t-il ».
- Palettes 21st sur fond violet ou avec panneau d'aperçu dégradé.
- Modale bloquante hors ligne (Twist) : on doit pouvoir continuer à lire.
- Intertitres en petites capitales, fréquents sur 21st et OpenAI : interdits.
- Landing pages Subframe et Palate : bon goût de page, peu transposable à une app.

## Direction retenue

**Matière : Liquid Glass**, adoptée le 23/12/2026 après un premier essai sur Mac.
La structure et les parcours ci-dessous ne changent pas, seule la matière change. Règles suivies :

- **Le verre porte la navigation et les commandes, jamais le contenu.** Barre latérale et trajet de
  l'onboarding : verre du système, le bureau passe au travers. Onglets et boutons : capsules flottantes,
  le contenu s'efface en passant dessous. Menus, fenêtres, palette : verre épais.
- **Un terminal se lit des heures** : sous une session, la feuille est opaque.
- **Coins emboîtés** : fenêtre 16 pt (celle du Mac), panneau 14, ligne 9. Commandes en capsule.
- **Une seule action teintée par écran**, en ardoise. Le reste est neutre.
- **Listes groupées** : un bloc arrondi, sans filets.
- **Contraste renforcé ou transparence réduite** : tout redevient opaque.

Sur macOS 26 et suivants, la fenêtre repose sur `NSGlassEffectView` (`windowEffects` de Tauri,
`liquidGlassRegular`) ; avant, sur le matériau `sidebar` d'AppKit. Ce verre natif ne se voit que sur un
Mac : ici, `styles/desktop.css` simule un bureau pour les essais, et n'entre pas dans l'app livrée.

**Structure : A, « Atelier »**, tranchée le 22/12/2026 : barre latérale, onglets, panneau en retrait, inspecteur
repliable. Elle est lisible par un non-technicien et laisse le terminal au centre.

Ce qui la distingue de ses références, pour ne pas refaire Linear :

- **Le fil.** Une ligne relie deux points : pleine quand la liaison tient, pointillée quand elle est
  rompue. Elle structure l'onboarding, devient l'icône de l'app et reste en tête de barre latérale.
- **Un état factuel sous chaque projet** : « actif », « 12 min », « interrompue », tiré de la dernière
  sortie réelle du terminal. Pas de statut deviné comme « l'agent réfléchit ».
- **Le nom de la session est la tâche en cours**, telle que Claude Code ou Codex l'annonce.

Valeurs exactes : `apps/desktop/src/styles/tokens.css`. Ardoise `#2f5070` en clair, `#a6c3de` en sombre.

### Recherche du 23/12/2026

Aucun code tiers ouvert ni repris. Règles d'Apple relevées dans les sessions 310 et 323 de la WWDC25 et
dans « Adopting Liquid Glass ».

- 21st : [barre latérale flottante](https://21st.dev/@automateflows/components/liquid-glass-expandable-sidebar)
  (grands rayons, ligne active en pastille claire), la plus utile ;
  [barre d'onglets](https://21st.dev/@floodesign/components/liquid-glass-tab-bar),
  [bouton](https://21st.dev/@aakashmehra/components/liquid-glass-button). Boutons chromés écartés.
- Refero : [Sana AI](https://refero.design/pages/06b3d81b-1439-48df-b92f-3d2b1ecdbcce) (panneau flottant
  par-dessus le contenu), [Programa](https://refero.design/pages/81d58784-4b24-4be0-9a28-5c2baa92c490)
  (palette), style [Raycast](https://refero.design/styles/41e57a6c-c054-4b57-814b-2eb963e4077a).
- Subframe et Palate : apport faible. Bencho : 45 blocs parcourus, rien d'intégré.

### Recherche du 23/12/2026, matière organique et mode chat

But : moins de contours, une matière vraiment liquide, surtout au lancement d'une session, et
un mode chat. Aucun code tiers repris : le moteur de formes est écrit pour l'app (`ui/liquid.ts`).

- **Liquide**, 21st : [Goo Menu](https://21st.dev/@louisstudios/components/goo-menu) et
  [Liquid Glass Navbar](https://21st.dev/@gughigug/components/liquid-glass-navbar) (une sélection qui
  s'étire et se rejoint), [Metaball Loader](https://21st.dev/@louisstudios/components/metaball-loader) et
  [Voice Orb](https://21st.dev/@emiralbayrak038/components/voice-orb) (une silhouette vivante pour
  l'attente), [Morphing Dialog](https://21st.dev/@ibelick/components/morphing-dialog) (une fenêtre qui
  naît du bouton touché). Le filtre SVG « gooey » de ces composants n'est pas repris : il floute le texte
  et ne se combine pas au verre dans WebKit. Les contours sont calculés.
- **Étapes et sous-agents**, 21st : [Tool Call](https://21st.dev/@aadixc0de/components/tool-call),
  [Agent Tool Timeline](https://21st.dev/@dhxwhy/components/agent-tool-timeline-chat-input),
  [AI Agent Lanes](https://21st.dev/@kokonutd/components/kokonut-ai-agent-lanes).
- **Questions et autorisations**, 21st :
  [Questionnaire](https://21st.dev/@aadixc0de/components/questionnaire),
  [Question Tool](https://21st.dev/@serafimcloud/components/question-tool),
  [AI Tool Approval](https://21st.dev/@kokonutd/components/ai-tool-approval).
- **Refero** : [Hark](https://refero.design/pages/dccf4ae1-4098-4f4d-b61b-ab257f45caf9), retenu pour ses
  surfaces fondues sans contour et sa saisie en pilule ;
  [Factory](https://refero.design/websites/734), écarté pour ses cartes à contours.
- Subframe et Palate : rien de retenu. Bencho : `liq-toggle` et `context-meter` lus, écartés car ils
  dépendent de `framer-motion`.

Règles qui en sortent :

- **Une surface se détache par sa densité**, jamais par un trait. Les filets entre lignes ont disparu.
- **Le liquide raconte un trajet** : la fenêtre se rassemble en goutte, qui devient la zone de saisie ou
  s'ouvre sur le terminal ; la sélection coule d'une ligne à l'autre. Rien ne bouge au clavier.
- **Une goutte vivante veut dire « au travail »**, et rien d'autre.
- **Dans le chat, la réponse prime** : les étapes tiennent sur une ligne et se déplient.
- **Le travail de l'agent est un courant**, pas une pile de cadres : chaque étape est une goutte enfilée
  sur un même filet d'eau, un sous-agent une goutte plus grosse. Une étape nouvelle se détache de la
  précédente. Seuls le code et les messages gardent une surface.
- **L'anneau de focus est pour le clavier.** À la souris, un champ actif se reconnaît à sa densité ; avec
  le contraste renforcé, l'anneau reste toujours.

### Recherche du 23/12/2026, skills et choix du serveur

| Service | Requête | Résultat |
|---|---|---|
| 21st | annuaire d'extensions avec installation | Faible : boutons de magasins d'applications |
| 21st | question d'accueil avec options | Utile : [Questionnaire](https://21st.dev/@aadixc0de/components/questionnaire), une question, des lignes, un titre et une précision |
| Refero | annuaire d'intégrations | Utile : recherche, catégories, puis liste (Linear, Vercel, Missive). Grilles de cartes écartées |
| Refero | conseil d'une offre après un questionnaire | Très utile, voir plus bas |
| Refero | parcours de choix d'une machine | Faible : suivi de déploiements |
| Subframe | questionnaire guidé | Faible : landing pages (Pear, Midnight) |
| Palate | hébergeur avec choix guidé | Faible : landing pages |
| Bencho | registre (45 blocs) | Rien à intégrer : `magnet-select` et `budget-donut` demandent framer-motion |

- **Skills** : lignes groupées par usage, pas de cartes. L'aperçu sort de la ligne touchée.
- [Zendesk, taille de l'équipe](https://refero.design/pages/83d2fdb8-2d45-43fe-b10e-234288bd2e02) : une question par écran, puis « obtenir un conseil ».
- [Zara, conseil de taille](https://refero.design/pages/62c90ad1-578a-4eb8-929f-9d95bcac47b7) : une seule réponse en grand, la raison en dessous, une issue pour l'affiner. Modèle de « Prenez 8 Go de mémoire ».
- [Laravel Cloud, choix de puissance](https://refero.design/pages/fe4d1f15-c1a6-4b4a-abc5-7a43f1274146) : configuration à gauche, prix à droite, une ligne par offre.

**Relecture par un second regard, sur captures.** Corrigé : prix de promotion affiché avec le prix qui suit, nombre de cœurs sous le conseil signalé, commandes `sudo` expliquées, « tokens » et « MCP » définis, coût présenté comme une valeur au tarif de l'API, descriptions de skills sur deux lignes. Laissé tel quel : « J'ai mon serveur » sous les offres, puisqu'il sert après l'achat, et la date du prix sur chaque ligne, qui varie selon l'hébergeur.

## Sous-agents, branches et barre de menus

Recherche ciblée du 23/12/2026 sur 21st, pour deux ajouts dans une interface déjà dessinée. Refero, Palate et
Subframe n'ont pas été consultés de nouveau.

- [Branching Tree Nav](https://21st.dev/@arunachalam/components/branching-tree-nav) : trait vertical et coude arrondi vers chaque ligne. Retenu pour les sous-agents, dans l'axe de l'icône de la session.
- [Branches](https://21st.dev/@hello_54e122be/components/branches) : couloirs et courbes entre commits. Retenu pour l'idée ; le tracé est recalculé, sans bibliothèque.

Choix : la branche du dossier prend l'accent, la principale reste neutre, quatre teintes sourdes pour les
autres, gris pour celles qui n'existent plus. Le nom est écrit en toutes lettres : la couleur ne porte jamais
le sens seule. Seul un commit nouveau s'anime. Dans la barre de menus, une même bulle pour les trois états ; la
seule forme pleine est celle qui demande une réponse.

## État des services et pull requests

Recherche du 24/12/2026, avant le premier code de ces deux écrans.

| Service | Requête | Résultat |
|---|---|---|
| 21st | page de statut avec incidents | Frises de disponibilité sur 60 ou 90 jours (Uptime Card, Status Bar). Écartées : Relay n'a pas cet historique |
| 21st | relecture d'une pull request | Très utile : [Pull Request Card](https://21st.dev/@aadixc0de/components/pull-request-card), fichiers, vérifications, accord, fusion, une ligne chacun puis une seule action |
| Refero | liste de pull requests | GitHub seulement : liste dense à étiquettes et arbre de fichiers. Gardé : fichiers repliables |
| Refero | page de statut | Utile : [Zendesk](https://refero.design/pages/7957c520-682f-4b22-ba1d-d86b77ed661c), la réponse en une phrase, le détail ensuite |
| Palate | outil de développeur calme | Faible : pages d'accueil (Lovable, Checkly) |
| Subframe | relecture entre collègues | [Interfere](https://interfere.com/) : le problème en tête, l'activité ensuite |
| Bencho | registre | Rien à intégrer : effets isolés |

- **État des services** : une phrase répond d'abord, « vos fournisseurs n'annoncent aucune panne ». Seul ce qui
  va mal prend une couleur ; le reste est écrit en gris, sans pastille verte.
- Le message du fournisseur est cité tel quel, avec son heure, et n'est pas traduit.
- **Pull requests, liste** : trois groupes selon ce qui est attendu de la personne, et non selon l'état GitHub.
  Un seul mot d'état par ligne, le plus bloquant. Ni étiquettes ni avatars.
- **Pull requests, détail** : trois lignes (vérifications, relectures, fusion) puis une seule action en avant,
  « Donner votre avis » ou « Fusionner » selon le moment. La fusion absente est expliquée, jamais grisée.
- Les fichiers se replient, ouverts d'office jusqu'à trois. Les échanges réglés sont rangés à part.

## App iPhone

Recherche du 24/12/2026, avant le premier code de l'app.

| Service | Requête | Résultat |
|---|---|---|
| Refero | étapes d'un agent, conversation mobile | Très utile : [étapes de Meta AI](https://refero.design/screens/aab32531-b454-462a-833b-525436228dca) (un filet relie les gestes), [Dot](https://refero.design/screens/34e5c6a5-678a-4523-b79b-81e2cba4a51a) (réponse sans bulle), blocs de code de ChatGPT |
| 21st | carte à décider d'un geste | [Swipe Deck](https://21st.dev/@ddoemonn/components/swipe-deck) et [sa variante](https://21st.dev/@starc007/components/beui-swipe-deck) : la suivante se devine derrière |
| Bencho | registre | Idée de `slide-confirm`, réécrite : une décision lourde demande une longue course |
| Subframe, Palate | app mobile de suivi | Rien retenu |

- **Accueil** : une phrase, pas un tableau de bord. Ce qui attend une réponse passe avant ce qui travaille.
- **Le geste** : autoriser à droite, refuser à gauche. Un cran haptique à 112 points marque la décision, et la carte prend
  la couleur de l'issue. Les boutons restent visibles : le geste est un raccourci, pas une devinette.
- **La goutte** : pleine et bleue au travail, ambre quand elle attend, cochée à la fin. La même dans l'app, l'île et les
  widgets. C'est la seule chose qui bouge d'elle-même, et seulement au travail.
- **L'île** : fermée, la goutte et le temps ; ouverte, la demande et deux réponses. Jamais plus d'une phrase.
- **Conversation** : les réponses de l'agent sans bulle, ses gestes réunis en une ligne qui se déplie.
- **Verre** : barres, composeur et touches seulement. Le contenu reste sur des surfaces pleines.

## Serveurs, dictée, file de demandes et relecture

Recherche du 25/12/2026, avant le premier code de ces quatre écrans.

| Service | Requête | Résultat |
|---|---|---|
| 21st | choix d'un espace en tête de barre latérale | [Animated Sidebar](https://21st.dev/@starc007/components/animated-sidebar), [SidebarShowcase](https://21st.dev/@ruixen.ui/components/sidebar-showcase) : le nom, un double chevron |
| 21st | saisie avec pièces jointes et voix | [Prompt Input](https://21st.dev/@aadixc0de/components/prompt-input) pour les pièces ; rien d'utile sur la voix |
| 21st | file de messages | Très utile : [Queued Messages](https://21st.dev/@aadixc0de/components/queued-messages), les messages en attente au-dessus du champ |
| 21st | relecture d'un diff | [Diff Viewer](https://21st.dev/@aadixc0de/components/diff-viewer), [Diff Review](https://21st.dev/@ds-spec/components/diff-review), [Commit](https://21st.dev/@syeddhasnainn/components/commit) |
| Refero | fichiers modifiés | [GitHub](https://refero.design/pages/4b64c360-ee73-4c4e-91e2-1c7a9b923f8b) (liste à gauche, « Viewed »), [Factory](https://refero.design/pages/3125417b-eb19-41db-83d8-6ea1cd50194b) (panneau à côté de la conversation) |
| Refero | tâches confiées à un agent | [Factory](https://refero.design/pages/57adf515-b9df-4d69-b1e5-635094067a1e) : une ligne par tâche, l'état en un mot |
| Refero | dictée sur iPhone | Très utile : [Voicenotes](https://refero.design/screens/c1ef1e43-4ff1-4f8c-9c4c-abd5d7d4a4f5) : annuler, l'onde, valider |
| Subframe, Palate | mêmes sujets | Pages d'accueil seulement, rien retenu |
| Bencho | registre | `voice-note` et `checklist` lus, rien à intégrer |

- **Serveurs** : un seul endroit, le nom du serveur affiché. Ce qui attend ailleurs s'y compte ; le reste ne se signale pas.
- **Dictée** : l'enregistrement prend la place du champ, avec trois éléments, annuler, l'onde, valider. L'onde suit la vraie
  voix : plate, elle dit que le micro n'entend rien. Le texte arrive dans le champ, jamais envoyé.
- **Suite** : posée sur la saisie, dans le même verre, une ligne par demande. L'état tient en une phrase, qui dit ce que la
  suite attend. Les actions d'une ligne n'apparaissent qu'au survol ou au clavier ; sur iPhone, un menu.
- **Copies et équipes** : trois choix en toutes lettres, avec ce que chacun change. Une équipe se lit par le retrait sous
  celle qui la dirige. Pas de nouvelle recherche : l'écran reprend les listes de Relay.
- **Relecture** : une seule colonne, les fichiers l'un sous l'autre comme dans les pull requests de Relay, plutôt que la liste à
  gauche de GitHub. La case est à côté de la ligne : choisir n'est pas déplier. Le message et le bouton restent en bas
  pendant la lecture, sur un fond plein. Un refus montre la réponse du projet, sans la cacher derrière un détail.
- **App en développement sur iPhone** : les gestes et la barre de Safari, sans autre décor. Le seul bouton de Relay est celui
  qui montre la page à l'agent. Pas de nouvelle recherche : l'écran suit les barres d'iOS.

## Tâches programmées, historique, tickets et nouveautés

Recherche du 26/12/2026, avant le premier code de ces écrans.

| Service | Requête | Résultat |
|---|---|---|
| 21st | tâches programmées | Très utile : [Cron Scheduler](https://21st.dev/@infiniterraetincelle/components/cron-scheduler), la liste, le réglage, les prochains passages et les derniers |
| 21st | historique de conversations, recherche | [Thread List](https://21st.dev/@aadixc0de/components/thread-list) (groupes par jour), [Command Palette](https://21st.dev/@adobe/components/tailwind-commandpalette) |
| 21st | nouveautés d'une version | [Tabbed Changelog](https://21st.dev/@olewandowski1/components/changelog-2), [Changelog](https://21st.dev/@mohammadshehadeh/components/changelog-01) : titre puis une phrase ; pastilles écartées |
| Refero | tâches confiées à une IA | [Hark](https://refero.design/pages/9943c441-fe13-424d-aef9-65c6f4c51739) (le nom, puis « une fois le 20 octobre à 17:10 »), [Perplexity](https://refero.design/pages/c79384ee-a9ee-418a-9216-6251954dc2c4) (demande, lieu, rythme et heure sur une ligne) |
| Refero | versions à restaurer | [Typefully](https://refero.design/pages/ce6fa2dc-56de-475f-aef5-54dcb5f6a1c7) : on lit la version avant de la reprendre ; [Memotron](https://refero.design/pages/081af76d-a4f3-4077-8a02-e568551d803d) : l'heure à gauche, le fait à droite |
| Refero | résumé d'une journée | [Sunsama](https://refero.design/pages/e449651f-7688-4668-ac69-41a1a17010ff) : le jour pour titre, les faits marquants, le temps à part |
| Refero | nouveautés après une mise à jour | [Suno](https://refero.design/pages/c00f4b29-7d5c-4422-bb3e-2f6ba94dd5cd), [Linear](https://refero.design/pages/15ebd004-2fff-4aa6-a931-e0a5202a4864), [historique de l'App Store](https://refero.design/pages/08930dc4-13ed-42f8-b2ba-fd1b564a71cb) |
| Subframe, Palate | journal de versions d'un outil de développement | Pages d'accueil seulement, rien retenu |
| Bencho | registre (45 blocs) | `context-meter` et `slide-confirm` regardés dans la liste, rien à intégrer |

- **Tâches programmées** : une ligne dit le nom, le rythme en toutes lettres et le prochain passage. Jamais d'expression cron à
  l'écran. Le réglage se lit comme une phrase : quoi, où, quand. Un passage manqué ou refusé se dit sur la ligne.
- **Demandes enregistrées** : pas d'écran à part. Elles s'ouvrent depuis la saisie, là où elles servent, et se rangent dans les Réglages.
- **Retour en arrière** : chaque demande envoyée est un point. On voit d'abord ce qui sera défait, fichier par fichier, puis on confirme.
  Le retour est lui-même un point : il s'annule.
- **Recherche** : dans la palette ⌘K, sous les commandes, pas une seconde fenêtre. L'extrait montre les mots trouvés.
- **Résumé du jour** : la date pour titre, puis les projets dans l'ordre du travail. Des faits lus dans les journaux, aucun
  commentaire et aucun graphique : une journée calme donne une page courte.
- **Tickets** : dans la vue des pull requests, en deuxième onglet, avec les mêmes lignes. Une seule action forte, confier à un agent.
- **Quoi de neuf** : du texte, un titre et une phrase par nouveauté, puis les corrections et la sécurité plus serrées. Ni pastille,
  ni image, ni série de cartes. « Essayer » mène à l'écran.

## Montre

Recherche du 26/12/2026, avant le premier code de l'app de la montre.

| Service | Requête | Résultat |
|---|---|---|
| Refero | réponse vocale, gros bouton micro, aperçu avant envoi | Un écran d'écoute avec un seul bouton rond (TikTok) : rien d'autre à l'écran que le geste attendu |
| 21st | réponse vocale sur montre | [Dictation Button](https://21st.dev/@aadixc0de/components/dictation-button), pensé pour le web : rien repris |
| Subframe, Palate | produits à la voix, fond sombre | Des pages de présentation, pas d'écran de montre : rien retenu |
| Bencho | registre | `voice-note`, `slide-confirm` : un glissé se prête mal à un écran de 40 mm, rien repris |

- **Un geste** : la session la plus utile, trois lignes de son dernier message, puis le micro sur toute la largeur.
- **La dictée est celle du système** ; le texte reste trois secondes à l'écran avec « Annuler », puis part. Avec
  VoiceOver, rien ne part sans toucher « Envoyer ». Les boutons d'autorisation suivent le même chemin : un doigt qui
  glisse sur le poignet n'autorise rien.
- **Mêmes couleurs et même goutte** que l'app iPhone, en sombre.

## Les deux directions étudiées

### A. Atelier (trois zones, calme et familier)
1. Structure : barre latérale 232 px (projets, sessions), onglets, terminal dans un panneau en retrait, inspecteur repliable.
2. Typographie : SF Pro 13 px pour l'interface, SF Mono 12,5 px pour terminal et chemins.
3. Couleurs : clair `#FFFFFF`, latéral `#F2F3F5`, ardoise `#46627F` ; sombre `#16181C`, latéral `#1D2025`, ardoise `#8CA9C7`.
4. Densité : moyenne à forte, lignes de 28 px, filets 1 px, icônes Phosphor régulières.
5. Signature : « fil continu » sous chaque session, qui dit où elle tourne et depuis quand, même Mac fermé.
6. Risque : ressembler à un clone de Linear ; barre latérale chargée avec beaucoup de projets.

### B. Régie (le terminal d'abord)
1. Structure : pas de barre latérale fixe ; rail horizontal de sessions, palette ⌘K au centre du parcours, projet et consommation en tiroirs.
2. Typographie : SF Pro Display 20 à 24 px pour les titres, SF Mono pour les noms de session et toutes les données.
3. Couleurs : clair `#FAFAF8`, texte 2 `#62625E`, sarcelle `#0F6F6B` ; sombre `#101113`, texte 2 `#9C9C97`, sarcelle `#5CC3BB`.
4. Densité : très forte sur le rail, beaucoup d'air dans les tiroirs, presque aucun cadre.
5. Signature : chaque session du rail montre sa dernière ligne de terminal (attend une réponse, travaille, terminé).
6. Risque : projets et fonctions moins découvrables pour un public non technicien ; aperçu à filtrer (secrets affichés).

## Limites
- Refero ne propose que web et iOS : aucune capture native de Warp, Tailscale, Termius, Things, Arc ou Tower obtenue. Rien n'est affirmé sur ces apps.
- Aperçus 21st regardés sans lire ni essayer le code ; compatibilité et accessibilité non vérifiées.
- Contrastes calculés pour les paires accent ou texte secondaire sur leur fond (5,1 à 9,0 : 1), pas pour les filets ni les états.
- Aucun écran trouvé pour les limites 5 h / 7 jours ni pour une session interrompue : ces deux motifs sont à concevoir et à tester.
- Verre natif de macOS non évalué ici : seulement compilé. Mise en page contrôlée dans WebKit 27 sous
  Linux, flous contrôlés dans Chromium. À valider sur un Mac.

### Recherche du 26/12/2026, fenêtre « Quoi de neuf »

Faite après le premier jet, pour le vérifier. Aucun code tiers repris.

- Refero, la plus utile : [Linear, fenêtre Changelog](https://refero.design/pages/ababae11-b1a2-4fdd-bae3-17e69869cbeb),
  le neuf en entier puis améliorations et corrections à part. [Apollo](https://refero.design/pages/d8e2ae7d-58c9-4846-a88c-8b3fbb560277) :
  pied fixe et deux actions. Les images et liens dans le texte sont écartés.
- 21st : [liste de changements](https://21st.dev/@shadcnstore/components/changelog-4) et
  [changelog](https://21st.dev/@mohammadshehadeh/components/changelog-01) ; leurs pastilles colorées sont écartées.
- Palate et Subframe : apport nul, leurs catalogues sont des pages de présentation. Bencho : registre lu, aucun bloc utile.

Retenu : une colonne, titre et date sur une ligne, nouveautés décrites, le reste en listes denses, pied toujours visible.

## Panneau de la barre de menus

Recherche du 26/12/2026.

| Service | Requête | Résultat |
|---|---|---|
| 21st | « menu bar popover with task list and inline reply » | [Notification Panel](https://21st.dev/@uvain/components/notification-panel) : réponse dans la ligne, groupes |
| Refero | « menu bar popover inbox with quick reply » | [Missive](https://refero.design/pages/a807dbf1-b8fe-4595-b20c-bab5e5997b74) : densité, lignes plates |
| Subframe, Palate, Bencho | | rien retenu |

