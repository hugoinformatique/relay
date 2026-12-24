# Brief de la page Relay

Écrit le 24/12/2026, refait le même jour après le rejet de la première version.

## 1. Public, besoin, action

- **Public** : des gens qui font déjà travailler Claude Code ou Codex sur leur Mac, et qui arrivent depuis un message sur X.
- **Besoin** : laisser tourner un agent sans garder le Mac ouvert.
- **Action** : comprendre en dix secondes ce que fait Relay. Le téléchargement n'existe pas encore : la page le dit et ne montre aucun bouton mort. Tout se règle dans `src/site.config.ts`.

## 2. Sources

Tout vient de `README.md`, `docs/fr/app.md` et du code de l'app. Aucun chiffre d'usage, aucun avis, aucun nom de client.

À ne pas écrire : « sécurisé à 100 % », une date de sortie, un nombre d'utilisateurs, « validé sur Mac » pour ce qui ne l'est pas. La liste des points non vérifiés est sur la page.

## 3. Architecture

1. Soir : l'accroche au centre, puis l'app en grand et de face. La nuit tombe quand on défile.
2. Nuit : le relais du serveur en une phrase, puis huit fonctions sur une seule ligne, dont une ouverte à la fois.
3. Lever du jour, puis le mur des 55 logos et l'IA locale, annoncée comme prévue.
4. Protection du serveur, prérequis, questions.
5. Retour du soir.

## 4. Direction : un couchant liquide

Deuxième version. La première (un portable dessiné qui se fermait) a été rejetée ; le dégradé du bas de page a plu et porte maintenant toute la page : jour, pêche, ambre `#c99b78`, bleu `#4f7d8d`, pétrole `#1d4454`, nuit `#0f1d25`.

- **Titrage et texte** : Familjen Grotesk, une seule famille.
- **Matière** : aucun contour. Des cases qui se fondent par un col, avec un écart constant. La même géométrie (`src/scripts/liquid.ts`) dessine la ligne des fonctions et le mur de logos.
- **Images** : l'app dans une vraie capture. Les petites vues des fonctions reprennent son contenu, simplifié et réécrit en HTML pour rester net à toutes les tailles.

- **Fonctions** : des vases communicants, sur une ligne. Huit capsules de hauteurs différentes ; une seule est ouverte, avec sa petite vue, les autres ne gardent que leur nom. Le bento qui précédait, sur cinq rangées, prenait trop de place : environ 1 400 px de haut, contre 646 ici, titre compris. Jusqu'à 1 000 px de large, la ligne devient une pile, toujours avec une seule case ouverte.

## 5. Animations signature

1. **La nuit tombe** : au défilement, l'horizon descend et s'éteint pendant qu'un bord de nuit, courbe et net, traverse la fenêtre du clair au sombre. La session, elle, est toujours là. Aucun défilement détourné.
2. **Le relais** : la lumière de la case ouverte passe par un col dans la suivante et la remplit par le fond ; quand elle est pleine, c'est elle qui s'ouvre (`src/scripts/vessels.ts`). Au bout de la ligne, le relais repart en sens inverse. Chaque petite vue joue une fois en s'ouvrant et montre sa fonction : une goutte tombe de la session vers ses sous-agents, le mot de passe s'évapore, la conversation repasse le col après l'arrêt, une étincelle remonte les branches, le chat devient terminal. Le relais attend tant que le pointeur est sur la case ouverte, et s'arrête dès qu'on en choisit une.
3. **Le mur respire** : les ronds flottent, la nappe se creuse autour d'eux avec un écart constant et le couchant coule dedans. Tout ballotte un peu au défilement, et la matière s'écarte sous le doigt ou le pointeur. Les logos suivent leur case, de quelques pixels seulement : ils restent lisibles.

Le ciel et la ligne des fonctions sont dessinés par de petits shaders WebGL sans bibliothèque (`src/scripts/sky.ts`), arrêtés hors de l'écran. Le mur emploie le même moteur en WebGL 2, à pleine définition ; son mouvement est calculé à part (`src/scripts/pool.ts`). Le mur en SVG reste dessous : même forme au repos, il prend le relais sans WebGL 2 ou sans JavaScript.

`prefers-reduced-motion` : lumière et mur immobiles, la fenêtre change par simple fondu, les fonctions s'ouvrent au clic seulement. Sans WebGL : dégradés CSS. Sans JavaScript : ciel fixe, et les huit fonctions s'affichent ouvertes, en grille.

## 6. Écart avec les sites récents

|            | Cinq dernières entrées du carnet                            | Ici                                                                     |
| ---------- | ----------------------------------------------------------- | ----------------------------------------------------------------------- |
| Titrage    | Outfit, Dela Gothic One, Big Shoulders, Sofia Sans, Archivo | Familjen Grotesk                                                        |
| Palette    | fond clair ou noir et un accent                             | un ciel qui change, du pétrole à la pêche                               |
| Animations | nom, toit jouable, croquis, pièce 3D, cotes                 | nuit qui tombe, lumière qui passe d'une case à l'autre, mur qui respire |

Le bleu ardoise revient souvent dans le carnet. Il reste ici parce que c'est la couleur de l'app.

## 7. Réception

Vérifié le 24/12/2026, dans Chromium sous Linux :

- types, build et tests de la géométrie ;
- rendu à 1920, 1440, 820 et 390 px, sans débordement de 320 à 2560 px ;
- la nuit au défilement et son retour, ancres, chat ou terminal et réponse au clavier ;
- mouvement réduit, page sans JavaScript, page sans WebGL ;
- la ligne des fonctions : une case ouverte à la fois et les autres hors du parcours au clavier, attente pendant la lecture, arrêt au premier choix, rien hors de l'écran, hauteur stable, aucun débordement pour les huit cases à 17 largeurs, passage d'une case à l'autre décomposé image par image ;
- le mur : mouvement, arrêt hors de l'écran, retour au SVG si le contexte graphique est perdu, passage du téléphone à l'ordinateur ;
- contraste des textes sur les pixels réellement affichés à 1440, 820 et 390 px ;
- relecture visuelle par un relecteur distinct, avant l'animation du mur et la ligne des fonctions.

Sur un vrai iPhone, le mur s'affichait correctement avant son animation. Pas vérifié : l'animation du mur et la ligne des fonctions sur un vrai téléphone, Safari sur ordinateur, Firefox, et la fluidité des shaders sur une vraie carte graphique.

## 8. Avant la mise en ligne

Remplir `src/site.config.ts` : adresse publique, téléchargement, dépôt, compte X. Sans adresse, la page reste hors des moteurs de recherche et n'annonce pas d'image de partage.
