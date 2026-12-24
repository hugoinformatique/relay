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
2. Nuit : un bento de huit cases qui tient dans un écran d'ordinateur et commence par celle du serveur.
3. Lever du jour, puis le mur des 55 logos et l'IA locale, annoncée comme prévue.
4. Protection du serveur, prérequis, questions.
5. Retour du soir.

## 4. Direction : un couchant liquide

Deuxième version. La première (un portable dessiné qui se fermait) a été rejetée ; le dégradé du bas de page a plu et porte maintenant toute la page : jour, pêche, ambre `#c99b78`, bleu `#4f7d8d`, pétrole `#1d4454`, nuit `#0f1d25`.

- **Titrage et texte** : Familjen Grotesk, une seule famille.
- **Matière** : aucun contour. Des cases qui se fondent par un col, avec un écart constant. La même géométrie (`src/scripts/liquid.ts`) dessine le bento et le mur de logos.
- **Images** : l'app dans une vraie capture. Les petites vues du bento reprennent son contenu, simplifié et réécrit en HTML pour rester net à toutes les tailles.

- **Bento** : huit cases en largeur, sur trois colonnes dont les coupes ne tombent pas en face. Il fait 678 px de haut à 1512 px de large, contre environ 1 400 pour la version à cinq rangées, jugée trop grosse. Chaque titre tient sur une ligne, à toutes les tailles, avec une phrase courte au plus sous la plupart. Deux paires sont reliées en diagonale, dans deux sens opposés : le serveur descend vers la question qui attend, le redémarrage remonte vers la session. Les autres cases sont seules. Sur téléphone, les deux paires restent reliées par un passage sur le côté. Le mot de passe, déjà traité dans la partie sur la protection, n'a plus sa case. Un essai de capsules sur une seule ligne, une ouverte à la fois, a été rejeté.

## 5. Animations signature

1. **La nuit tombe** : au défilement, l'horizon descend et s'éteint pendant qu'un bord de nuit, courbe et net, traverse la fenêtre du clair au sombre. La session, elle, est toujours là. Aucun défilement détourné.
2. **Le relais** : dans le bento, une seule petite vue joue à la fois, puis passe la main à la suivante (`src/scripts/relay.ts`), dans l'ordre de lecture et parmi celles qu'on voit. Chacune montre sa fonction : une goutte passe de la session à ses sous-agents par un col, la conversation repasse le sien après l'arrêt, les commits s'allument de gauche à droite, le chat devient terminal. Le pointeur lance la case qu'il survole ; dès qu'on répond à la question ou qu'on choisit une vue, la case ne bouge plus toute seule. La lumière coule par le col quand une paire joue.
3. **Le mur respire** : les ronds flottent, la nappe se creuse autour d'eux avec un écart constant et le couchant coule dedans. Tout ballotte un peu au défilement, et la matière s'écarte sous le doigt ou le pointeur. Les logos suivent leur case, de quelques pixels seulement : ils restent lisibles.

Le ciel et le bento sont dessinés par un petit shader WebGL sans bibliothèque (`src/scripts/sky.ts`), à demi-définition, 30 images par seconde au plus, arrêté hors de l'écran. Le mur emploie le même moteur en WebGL 2, à pleine définition et 60 images par seconde au plus ; son mouvement est calculé à part (`src/scripts/pool.ts`). Le mur en SVG reste dessous : même forme au repos, il prend le relais sans WebGL 2 ou sans JavaScript.

`prefers-reduced-motion` : lumière et mur immobiles, la fenêtre change par simple fondu. Sans WebGL : dégradés CSS. Sans JavaScript : ciel fixe, cases séparées, tout le texte reste lisible.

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
- le bento : titres sur une ligne et aucun texte qui déborde ou se croise à 23 largeurs, une vue à la fois, arrêt au premier geste, rien hors de l'écran, hauteur stable, mouvements des sous-agents, des branches, du redémarrage et de l'adresse décomposés image par image ;
- le mur : mouvement, arrêt hors de l'écran, retour au SVG si le contexte graphique est perdu, passage du téléphone à l'ordinateur ;
- contraste des textes sur les pixels réellement affichés à 1440, 820 et 390 px ;
- relecture visuelle par un relecteur distinct, avant l'animation du mur et la nouvelle grille du bento.

Sur un vrai iPhone, le mur s'affichait correctement avant son animation. Pas vérifié : l'animation du mur sur un vrai téléphone, Safari sur ordinateur, Firefox, et la fluidité des shaders sur une vraie carte graphique.

## 8. Avant la mise en ligne

Remplir `src/site.config.ts` : adresse publique, téléchargement, dépôt, compte X. Sans adresse, la page reste hors des moteurs de recherche et n'annonce pas d'image de partage.
