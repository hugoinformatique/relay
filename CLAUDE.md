# Relay

App Mac (Tauri 2), app iPhone (SwiftUI) et agent Linux (Rust) pour travailler avec des agents IA sur un VPS.
Architecture et décisions : `ARCHITECTURE.md`. Avancement : `PLAN.md`. Limites : `ROOT-LIMITS.md`.

## Commandes

```bash
. scripts/env.sh                      # toujours, avant cargo
cargo fmt --check && cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace                # vrais tmux et git, homes jetables, crontab factice
scripts/build-tmux.sh && scripts/build-agent.sh
./target/debug/relay-agent openapi > api/openapi.json   # après tout changement de l'API, puis npm run types
scripts/test-release.sh               # versions, signature des mises à jour, choix du mode Apple
node scripts/licenses.mjs             # après tout changement de dépendance, réécrit THIRD-PARTY-LICENSES.txt

cargo build -p relay-agent -p relay-client --bins --example bridge   # avant les parcours
cd apps/desktop
npm run typecheck && npm run lint && npm test
npm run test:app                      # parcours Playwright face au vrai agent
cargo run -p relay-client --example glyphs > planche.ppm   # dessins de la barre de menus
README_SHOTS=dossier npx playwright test readme   # refait les images de docs/images (PNG, à passer en WebP)
cd src-tauri && cargo-zigbuild clippy --target aarch64-apple-darwin -- -D warnings   # coque Mac
```

```bash
apps/ios/scripts/test-kit.sh                 # cœur Swift sous Linux (Docker) ; types.mjs après un changement de l'API
git push origin HEAD:refs/heads/ci/ios       # compile et essaie l'app iPhone sur un Mac de GitHub (ios.yml)
```

`cargo test -p relay-agent --test terminal -- --ignored` compare de vrais Claude Code et Codex.
`scripts/test-security.sh debian:13` applique la protection à un vrai système jetable : sur GitHub (`security.yml`), jamais sur
une machine partagée. Les autres tests lisent un faux système par `RELAY_SYSTEM` (`dev/admin.sh`).

## Carte

- `crates/relay-protocol` : types de l'API, source du contrat. `/v1` ne fait que s'enrichir.
- `crates/relay-agent` : `http/` routes, `tmux/` terminaux, `sessions.rs` cycle de vie, `git/`, `usage/`,
  `aiconfig/`, `tools.rs` et `accounts.rs`, `install.rs`, `service.rs`, `update.rs`. `chat/` : le mode
  chat, lu dans les journaux et les hooks de Claude Code, et dans le service de Codex ; `folder.rs` lit à
  l'écran la demande d'approbation d'un dossier. `advice/` :
  réglages coûteux. `library/` : skills lues dans des dépôts GitHub nus, `catalog.json` les conseille.
  `assistants/` : outils des autres éditeurs, un `catalog.json` et un logo chacun, terminal seulement.
  `handover.rs` et `usage/moves.rs` : conversation continuée sous un autre compte, usage réparti entre eux.
  `sockets.rs` : ports ouverts, lus dans `/proc` ; `ports.rs` : apps en développement. `security.rs` : protection du serveur, et `security/apply.sh` que l'utilisateur lance avec `sudo`. `github/` : pull requests par `gh`, dont le jeton n'est jamais lu (`gh.js` le remplace dans la démo : jamais le vrai dans un test). `upkeep.rs` : installation et mise à jour des outils, automatique ou non. `aiconfig/health.rs` : état MCP.
- `crates/relay-client` : cœur de l'app sans Tauri. `core.rs` commandes, `ssh.rs`, `install.rs`,
  `link.rs` liaison, `forward.rs` app du serveur ouverte dans le navigateur du Mac, `terminal.rs` reprise, `offers/` offres de VPS (catalogue daté), `services/` état des fournisseurs (pages de statut), `web.rs` lecture de ces pages publiques,
  `pulse.rs` et `glyph.rs` icône de la barre de menus. `dev/` et `examples/bridge.rs` : VPS simulé, jamais livré.
  `dev/claude.js` y joue Claude Code : les messages « question », « autorisation », « plan » et
  « limite » les déclenchent ; `~/.demo/ask-folder` lui fait demander l'approbation du dossier.
- `apps/desktop/src` : `app/` fenêtre, `features/` écrans, `ui/` composants, `lib/fr/` tous les textes.
- `apps/ios` : `RelayKit` cœur sans interface (`API.swift` est généré), `Shared` compilé dans l'app et ses extensions,
  `Island` activité en direct et widgets, `Notice` déchiffre les notifications, `Demo` réponses enregistrées par
  `scripts/record.py`, `scripts/fake-agent.mjs` faux agent des essais. Agent : `live.rs` et `push/`. `Watch` : la montre ;
  `App/CarPlay` : inactif par défaut.
- 0.5 : agent `routines`, `prompts`, `points`, `history`, `github/issues` ; Mac `features/panel` et `src-tauri/src/panel.rs`.
- `apps/desktop/src-tauri` : coque mince (Trousseau, menu, barre de menus, updater). Ne se compile que pour macOS.

## Branches

`main` publiée, `agent/linux`, `mac/app`, `ios/app`, `site/landing` : voir `CONTRIBUTING.md`. Tout envoi sur `ios/app` lance Xcode Cloud,
compté sur 25 heures par mois. Une étiquette `v…` publie une version.

## Règles

- Jamais de root, sauf `security/apply.sh` et la commande de `needs.rs`, lancées par l'utilisateur dans un terminal où il tape son mot de passe. Rien hors du home, jamais d'écoute hors `127.0.0.1` et Tailscale (`net::check`).
- Une valeur inconnue vaut `None`, jamais zéro ni une estimation.
- Programmes lancés avec une liste d'arguments ; ni secret ni contenu de terminal dans les journaux.
- Ne jamais ouvrir `auth.json` ni `.credentials.json`.
- Ce qui n'est pas vérifié est écrit « à prouver ».
- Les identités du serveur sont rangées avec les secrets (`secrets.rs::check`) : ne jamais envoyer un
  secret d'après `servers.json` seul.
- Pas de `freezePrototype` dans `tauri.conf.json` : l'interface ne s'affiche plus.
- Interface : tokens de `styles/tokens.css`, direction de `DESIGN-REFERENCES.md`, vouvoiement. Verre :
  classe `glass`, réservée à la navigation et aux commandes. Formes liquides : `ui/liquid.ts`. Ni contour
  ni filet là où une densité suffit. `styles/desktop.css` ne sert qu'au pont.
- Chat et terminal montrent la même session : le chat n'écrit rien dans le journal d'un outil, et une
  demande réglée d'un côté se ferme de l'autre. Rien n'est saisi dans un terminal sans
  `Sessions::holds_terminal` : si l'outil est parti, le shell exécuterait le message.
- Jamais deux modules qui ne diffèrent que par la casse (`Eau.tsx`, `eau.ts`) : le Mac les confond et la
  compilation y échoue, pas ici. `src/names.test.ts` le vérifie.
- Relay conseille un compte, l'utilisateur décide : jamais de bascule automatique.
- Un outil en cours de mise à jour n'ouvre aucune session : passer par `upkeep::ready`.
- Une route ajoutée à l'agent s'ouvre à l'interface dans `core.rs::open_to_interface` (un test le rappelle).
- Contenu d'une skill : lu, jamais exécuté. Prix et stock d'une offre : lus et datés, jamais supposés.
- iPhone : dans `Shared`, tout est `nonisolated` (l'app est isolée sur le fil principal, pas ses extensions). Une demande
  partielle ne s'autorise jamais hors de l'app. `AgentsAttributes` fait partie du contrat : l'agent le nomme.
- Docs en français et en anglais dans le même changement.
- Dépôt destiné au public : ni prénom, ni nom de machine, ni chemin personnel, y compris dans les commits.
