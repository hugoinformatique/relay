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

Les textes de l'app sont en français, dans `apps/desktop/src/lib/fr/`.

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

The app's texts are in French, in `apps/desktop/src/lib/fr/`.

By proposing a change, you agree to publish it under the [project licence](LICENSE).
