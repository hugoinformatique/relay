# Origine des fichiers

| Fichier                                     | Origine                                                                                                                            | Droits                               |
| ------------------------------------------- | ---------------------------------------------------------------------------------------------------------------------------------- | ------------------------------------ |
| `src/images/*.png`                          | captures de l'app Relay, faites par `apps/desktop/tests/site.spec.ts` puis `scripts/images.mjs`. Serveur, projets et noms fictifs. | Apache 2.0, comme le dépôt           |
| `src/images/cle.webp`                       | la clé du serveur, capturée depuis son propre shader (`src/scripts/key.ts`)                                                        | Apache 2.0, comme le dépôt           |
| Police des captures                         | Inter et Geist Mono, à la place de San Francisco qui n'existe pas sous Linux. Présentes seulement dans les images.                 | SIL OFL 1.1                          |
| Familjen Grotesk                            | paquet `@fontsource-variable/familjen-grotesk`                                                                                     | SIL OFL 1.1                          |
| `public/favicon.svg`                        | icône de l'app, `apps/desktop/src-tauri/icons/icon.svg`                                                                            | Apache 2.0                           |
| `public/partage.png`                        | image de partage (1200 × 630) : le haut de la page, capturé dans un navigateur                                                     | Apache 2.0                           |
| `src/logos/*.svg`, sauf les quatre suivants | paquet `@lobehub/icons-static-svg` 1.107.0                                                                                         | fichiers sous licence MIT, © LobeHub |
| `src/logos/apple.svg`, `linux.svg`          | paquet `simple-icons` 16.41.0                                                                                                      | fichiers sous CC0 1.0                |
| `src/logos/droid.svg`                       | factory.ai/favicon.svg                                                                                                             | marque de son éditeur                |
| `src/logos/auggie.svg`                      | augmentcode.com/favicon.svg                                                                                                        | marque de son éditeur                |
| Ciel, cases, signes, dessins « Plus tard »  | dessinés dans la page (WebGL, CSS et SVG)                                                                                          | Apache 2.0                           |

Dans les captures, la durée du travail (« 6 h 11 ») remplace les 28 s de l'agent de démonstration. La page annonce des données fictives.

Les logos et les noms sont des marques de leurs éditeurs. Ils servent seulement à désigner les systèmes que Relay demande ou prévoit, les outils qu'il installe et des fournisseurs acceptés par OpenCode, d'après son annuaire [models.dev](https://models.dev) relevé le 24/12/2026. Le bas de page dit que Relay n'a aucun lien avec eux. La licence d'un fichier ne donne pas de droit sur la marque : les règles d'Apple réservent son logo, à revoir avant la mise en ligne. Crush n'a pas de logo dans le paquet : il est cité dans le texte.

La prise en charge d'un modèle local par OpenCode, Goose, Cline, Kilo Code, Crush et Pi vient de leurs documentations, lues le même jour. Elle n'a pas été essayée avec Relay.
