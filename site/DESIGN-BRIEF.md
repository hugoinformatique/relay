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
4. Protection du serveur, une clé de métal taillée sous les yeux, puis ce qu'il faut pour commencer, puis une conversation qui répond à seize questions.
5. Retour du soir.

## 4. Direction : un couchant liquide

Deuxième version. La première (un portable dessiné qui se fermait) a été rejetée ; le dégradé du bas de page a plu et porte maintenant toute la page : jour, pêche, ambre `#c99b78`, bleu `#4f7d8d`, pétrole `#1d4454`, nuit `#0f1d25`.

- **Titrage et texte** : Familjen Grotesk, une seule famille. Seul le titre du haut de page porte un dégradé, du blanc au cuivre du couchant.
- **Matière** : aucun contour. Des cases qui se fondent par un col, avec un écart constant. La même géométrie (`src/scripts/liquid.ts`) dessine le bento et le mur de logos.
- **Images** : l'app dans une vraie capture. Les petites vues du bento reprennent son contenu, simplifié et réécrit en HTML pour rester net à toutes les tailles.

- **Bento** : huit cases en largeur, sur trois colonnes dont les coupes ne tombent pas en face. Il fait 678 px de haut à 1512 px de large, contre environ 1 400 pour la version à cinq rangées, jugée trop grosse. Chaque titre tient sur une ligne, à toutes les tailles, avec une phrase courte au plus sous la plupart. Deux paires sont reliées en diagonale, dans deux sens opposés : le serveur descend vers la question qui attend, le redémarrage remonte vers la session. Les autres cases sont seules. Sur téléphone, les deux paires restent reliées par un passage sur le côté. Le mot de passe, déjà traité dans la partie sur la protection, n'a plus sa case. Un essai de capsules sur une seule ligne, une ouverte à la fois, a été rejeté.
- **Barre** : une bulle de verre qui flotte, comme les commandes de l'app. Verre sombre sur le soir, clair sur le jour. Une goutte y suit la partie qu'on lit et s'étire vers le lien survolé. Sur téléphone, les quatre mots principaux restent visibles, sans menu à ouvrir.
- **Ce qu'il vous faut** : les logos d'Apple et de Linux en grand, écrits en caractères de terminal à même la page, sans boîte ni contour. Quelques signes épars les entourent, jamais sous le texte. Windows, iPhone et Apple Watch sont écrits avec les signes les plus légers et annoncés « Plus tard », sans date. Deux versions rejetées avant : des appareils dessinés, trop sages, puis deux blocs liquides avec les logos à contre-jour.
- **Vos questions** : une conversation à la place de l'accordéon, jugé trop « gabarit ». On tape sa question ou on en choisit une ; elle part du champ, passe par le col et la réponse arrive au-dessus. La recherche (`src/scripts/ask.ts`) compare des mots dans la page, sans IA ni envoi, et la page le dit. Si rien ne correspond, elle le dit aussi au lieu de répondre à côté. Quand la question tapée diffère de la question écrite, celle-ci s'affiche au-dessus de la réponse. Les textes sont dans `src/questions.ts`.

## 5. Animations signature

1. **La nuit tombe** : au défilement, l'horizon descend et s'éteint pendant qu'un bord de nuit, courbe et net, traverse la fenêtre du clair au sombre. La session, elle, est toujours là. Aucun défilement détourné.
2. **Le relais** : dans le bento, une seule petite vue joue à la fois, puis passe la main à la suivante (`src/scripts/relay.ts`), dans l'ordre de lecture et parmi celles qu'on voit. Chacune montre sa fonction : une goutte passe de la session à ses sous-agents par un col, la conversation repasse le sien après l'arrêt, les commits s'allument de gauche à droite, le chat devient terminal. Le pointeur lance la case qu'il survole ; dès qu'on répond à la question ou qu'on choisit une vue, la case ne bouge plus toute seule. La lumière coule par le col quand une paire joue.
3. **Le mur respire** : les ronds flottent, la nappe se creuse autour d'eux avec un écart constant et le couchant coule dedans. Tout ballotte un peu au défilement, et la matière s'écarte sous le doigt ou le pointeur. Les logos suivent leur case, de quelques pixels seulement : ils restent lisibles.
4. **La clé** : une clé de métal arrive pleine, puis se taille d'une entaille par protection. Elle a les cotes d'une vraie clé de porte : 5,5 cm de long, une lame de 8,6 mm rainurée, des dents en V qui se touchent, un épaulement, un anneau percé où le fil de Relay est frappé comme la marque d'un serrurier. Chaque coup détache une goutte de métal qui vole vers son réglage et l'éclaire. Une fois finie, la clé fait un tour sur elle-même et le cinquième texte, le retour automatique, s'éclaire. Elle reflète le couchant du bas de page. La première version, aussi large que la page pour aligner chaque entaille sur son texte, était onze fois plus longue que haute : jugée trop allongée. Au pointeur, elle s'incline et l'entaille du réglage survolé rougeoie ; un clic lui refait faire un tour. Elle remplace une scène abstraite (une peau qui renvoyait des robots), rejetée. Ni cadenas, ni bouclier, ni rouge.
5. **La goutte passe** : du champ à la réponse, à chaque question. Elle gonfle le col au passage (`src/scripts/goo.ts`). La question choisie glisse de sa place jusqu'à sa bulle.
6. **La lumière écrite** : les signes arrivent un à un, de gauche à droite. Puis la lumière s'allume sur le Mac, passe au serveur et s'y attarde (`src/scripts/glyphs.ts`). Sous le pointeur, une loupe.

Le ciel et le bento sont dessinés par un petit shader WebGL sans bibliothèque (`src/scripts/sky.ts`), à demi-définition, 30 images par seconde au plus, arrêté hors de l'écran. Le mur emploie le même moteur en WebGL 2, à pleine définition et 60 images par seconde au plus ; son mouvement est calculé à part (`src/scripts/pool.ts`). Le mur en SVG reste dessous : même forme au repos, il prend le relais sans WebGL 2 ou sans JavaScript. La clé est une forme pleine calculée dans le shader (`src/scripts/key.ts`), sans modèle 3D ni bibliothèque ; une image d'elle prend le relais sans WebGL 2 ou sans JavaScript. Les questions ont leur shader, qui lit la place des blocs dans la page : le texte reste du HTML, et les blocs gardent un fond CSS sans WebGL. Les logos écrits en ont un autre, qui lit leur place et leur tracé dans la page ; sans WebGL 2 ou sans JavaScript, les logos pleins restent affichés.

`prefers-reduced-motion` : lumière, mur et clé immobiles (la clé est montrée finie), la fenêtre change par simple fondu. Sans WebGL : dégradés CSS. Sans JavaScript : ciel fixe, cases séparées, tout le texte reste lisible ; le champ disparaît et les seize réponses s'affichent.

## 6. Écart avec les sites récents

|            | Cinq dernières entrées du carnet                            | Ici                                                                                        |
| ---------- | ----------------------------------------------------------- | ------------------------------------------------------------------------------------------ |
| Titrage    | Outfit, Dela Gothic One, Big Shoulders, Sofia Sans, Archivo | Familjen Grotesk                                                                           |
| Palette    | fond clair ou noir et un accent                             | un ciel qui change, du pétrole à la pêche                                                  |
| Animations | nom, toit jouable, croquis, pièce 3D, cotes                 | nuit qui tombe, lumière qui passe d'une case à l'autre, mur qui respire, clé qui se taille |

Le bleu ardoise revient souvent dans le carnet. Il reste ici parce que c'est la couleur de l'app.

## 7. Réception

Vérifié le 24/12/2026, dans Chromium sous Linux :

- types, build et tests de la géométrie ;
- rendu à 1920, 1440, 820 et 390 px, sans débordement de 320 à 2560 px ;
- la nuit au défilement et son retour, ancres, chat ou terminal et réponse au clavier ;
- mouvement réduit, page sans JavaScript, page sans WebGL ;
- le bento : titres sur une ligne et aucun texte qui déborde ou se croise à 23 largeurs, une vue à la fois, arrêt au premier geste, rien hors de l'écran, hauteur stable, mouvements des sous-agents, des branches, du redémarrage et de l'adresse décomposés image par image ;
- le mur : mouvement, arrêt hors de l'écran, retour au SVG si le contexte graphique est perdu, passage du téléphone à l'ordinateur ;
- la barre : largeur de 320 à 2560 px, ancres, partie lue, teinte du verre et du texte toujours ensemble ;
- la clé : taille complète, tour, survol, mouvement réduit, page sans JavaScript, page sans WebGL, sans débordement à 1920, 1512, 1000, 390 et 320 px ;
- les questions : une trentaine de formulations libres mènent à la bonne réponse, une question sans rapport n'en reçoit pas, clavier, proposition choisie, envoi vide, mot sans fin, deux demandes de suite, aucune requête envoyée, à 1440, 1024 et 390 px ;
- contraste des textes sur les pixels réellement affichés à 1440, 820 et 390 px ;
- les logos écrits : arrivée, passage de la lumière, mouvement réduit, page sans JavaScript, sans débordement à 1920, 1512, 1000, 390 et 320 px ;
- relecture visuelle par un relecteur distinct, avant l'animation du mur, la nouvelle grille du bento, la protection, la barre et les deux dernières parties.

Sur un vrai iPhone, le mur s'affichait correctement avant son animation. Pas vérifié : l'animation du mur, la protection, les deux dernières parties et le verre de la barre sur un vrai téléphone, Safari sur ordinateur, Firefox, et la fluidité des shaders sur une vraie carte graphique.

## 8. Avant la mise en ligne

Remplir `src/site.config.ts` : adresse publique, téléchargement, dépôt, compte X. Sans adresse, la page reste hors des moteurs de recherche et n'annonce pas d'image de partage.
