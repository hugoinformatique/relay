# Brief de la page Relay

Écrit le 24/12/2026, avant le code. Premier jet.

## 1. Public, besoin, action

- **Public** : des gens qui font déjà travailler Claude Code ou Codex sur leur Mac, et qui arrivent depuis un message sur X.
- **Besoin** : laisser tourner un agent sans garder le Mac ouvert.
- **Action** : comprendre en dix secondes grâce à la démonstration. Le téléchargement n'existe pas encore : la page le dit et ne montre aucun bouton mort. Tout se règle dans `src/site.config.ts`.

## 2. Sources

Tout vient de `README.md`, `docs/fr/app.md` et du code de l'app. Aucun chiffre d'usage, aucun avis, aucun nom de client.

À ne pas écrire : « sécurisé à 100 % », une date de sortie, un nombre d'utilisateurs, « validé sur Mac » pour ce qui ne l'est pas. La liste des points non vérifiés est sur la page.

## 3. Architecture

1. Crépuscule : l'accroche et la démonstration.
2. Nuit : ce que fait le serveur, une question qui attend, les sous-agents, les branches.
3. Aube puis jour : la même session en chat ou en terminal, l'app en développement, les limites.
4. Protection du serveur, outils, prérequis, questions.
5. Retour du soir.

## 4. Direction : « Une nuit avec Relay »

La page descend de la nuit vers le jour. Les couleurs viennent de l'app : bleu pétrole, ambre, bleu noir, puis bleu pâle et pêche. Pas de violet. Les captures sont sombres la nuit et claires le jour, et le fond de la nuit est exactement celui de l'app (`#15191d`) : les captures s'y posent sans cadre.

- **Titrage et texte** : Familjen Grotesk, une seule famille. Ses fins de lettres coulent, comme les formes de l'app.
- **Matière** : capsules et grands rayons, aucun contour.
- **Images** : uniquement de vraies captures de l'app, avec des données fictives.

## 5. Animations signature

1. **Le Mac qui se ferme** : une réglette va de 22:40 à 07:00. Le couvercle se rabat, le ciel passe à la nuit, le serveur avance, le Mac se rouvre sur le travail fait. Elle joue seule une fois, se met en pause et se rejoue.
2. **Le fil** : le logo de Relay relie le Mac au serveur. Plein quand ils sont reliés, pointillé quand le Mac est fermé, comme dans l'app.
3. **Le ciel** : il suit l'heure dans la démonstration, puis la page elle-même va de la nuit au jour.

Pas de 3D WebGL : un couvercle qui pivote se fait avec une perspective CSS, plus légère et nette à toutes les tailles.

`prefers-reduced-motion` : rien ne part seul, le Mac passe d'ouvert à fermé sans pivoter. Sans JavaScript : Mac ouvert, étapes toutes visibles.

## 6. Écart avec les sites récents

| | Cinq dernières entrées du carnet | Ici |
|---|---|---|
| Titrage | Outfit, Dela Gothic One, Big Shoulders, Sofia Sans, Archivo | Familjen Grotesk |
| Palette | fond clair ou noir et un accent | un ciel qui change, du bleu noir à la pêche |
| Animations | nom, toit jouable, croquis, pièce 3D, cotes | couvercle, fil, heure |

Le bleu ardoise revient souvent dans le carnet. Il reste ici parce que c'est la couleur de l'app. `ardechebati07` passe aussi d'un temps à un autre, mais par un jeu de réparation et en aplats illustrés.

## 7. Réception

Vérifié le 24/12/2026, dans Chromium sous Linux :

- types, build et tests de la démonstration ;
- rendu à 1440, 768 et 375 px, sans débordement de 320 à 1920 px, titre sur deux lignes partout ;
- lecture automatique, pause, reprise, réglette et bascule au clavier, ancres ;
- mouvement réduit et page sans JavaScript ;
- contraste de chaque texte sur le fond réellement affiché, le soir, la nuit et le matin ;
- relecture visuelle par un relecteur distinct.

Pas vérifié : Safari, Firefox et un vrai téléphone.

## 8. Avant la mise en ligne

Remplir `src/site.config.ts` : adresse publique, téléchargement, dépôt, compte X. Sans adresse, la page reste hors des moteurs de recherche et n'annonce pas d'image de partage.
