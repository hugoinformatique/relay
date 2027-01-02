# Contribuer

[English](#contributing)

Un problème ou une idée : ouvrez un ticket avant un gros changement, pour en parler d'abord. Une faille se
signale en privé, voir [SECURITY.md](SECURITY.md).

1. Préparez l'environnement : [développer](docs/fr/app.md#développer). Tout se développe sous Linux, sauf la
   coque Mac.
2. Respectez les règles de [CLAUDE.md](CLAUDE.md) : elles valent pour tout le monde, avec ou sans IA.
3. Ajoutez un test pour chaque correction et chaque nouveau comportement.
4. Mettez à jour la documentation en français et en anglais, et `CHANGELOG.md`.
5. Lancez les contrôles du [README](README.md#développer). Après un changement de dépendance, lancez aussi
   `node scripts/licenses.mjs`.

## Branches

| Branche | Contenu |
|---|---|
| `main` | version publiée, avec tout le code ; les étiquettes `v…` en partent |
| `agent/linux` | travail en cours sur l'agent du serveur |
| `mac/app` | travail en cours sur l'app Mac |
| `ios/app` | travail en cours sur l'app iPhone |
| `windows/app` | travail en cours sur l'app Windows |
| `site/landing` | page de présentation, jamais fusionnée dans `main` |

Chaque branche de travail part de `main` et y revient par une pull request. Un changement de l'API touche l'agent et
les apps : faites-le dans une seule branche.

Les textes de l'app s'écrivent en français d'abord, puis en anglais et en arabe : voir [les langues](docs/fr/langues.md).

En proposant une modification, vous acceptez qu'elle soit publiée sous la [licence du projet](LICENSE).

---

# Contributing

A problem or an idea: open an issue before a large change, so we can discuss it first. Report a
vulnerability in private, see [SECURITY.md](SECURITY.md#security).

1. Set up the environment: [develop](docs/en/app.md#develop). Everything is developed on Linux, except the
   Mac shell.
2. Follow the rules in [CLAUDE.md](CLAUDE.md) (in French): they apply to everyone, with or without AI.
3. Add a test for every fix and every new behaviour.
4. Update the documentation in French and English, and `CHANGELOG.md`.
5. Run the checks from the [README](README.en.md#develop). After changing a dependency, also run
   `node scripts/licenses.mjs`.

## Branches in this repository

| Branch | Content |
|---|---|
| `main` | published version, with all the code; `v…` tags start from it |
| `agent/linux` | work in progress on the server agent |
| `mac/app` | work in progress on the Mac app |
| `ios/app` | work in progress on the iPhone app |
| `windows/app` | work in progress on the Windows app |
| `site/landing` | presentation page, never merged into `main` |

Each working branch starts from `main` and comes back through a pull request. An API change touches the agent and the
apps: make it in a single branch.

The app's texts are in French, in `apps/desktop/src/lib/fr/`.

By proposing a change, you agree to publish it under the [project licence](LICENSE).
