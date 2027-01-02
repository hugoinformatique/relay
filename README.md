<img src="docs/images/logo.svg" width="96" height="96" alt="">

# Merja

Merja est une app Mac et Windows qui fait travailler Claude Code, Codex et d'autres outils IA sur votre propre serveur : vous fermez l'ordinateur, le travail continue

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/images/chat-dark.webp">
  <img src="docs/images/chat-light.webp" alt="Une conversation dans Merja, avec les étapes de l'agent et les fichiers modifiés">
</picture>

[English](README.en.md)

L'app parle français, anglais et arabe et s'ouvre dans la langue du système. Elle se change dans Réglages, Langue (Mac et Windows), ou dans les réglages d'iOS pour Merja (iPhone). L'anglais et l'arabe sont récents : essayés dans un simulateur d'iPhone et sous Linux, pas encore sur un vrai appareil. [Les langues](docs/fr/langues.md).

## Ce que ça change

Vos sessions tournent sur le serveur. Une coupure de réseau ou un Mac en veille ne les arrête pas, et vous retrouvez l'écran là où il en est. Un redémarrage du serveur arrête les programmes : Merja sait alors rouvrir une conversation Claude Code ou Codex.

### Chat ou terminal, sur la même session

Avec Claude Code, Codex, Mistral Vibe et Gemini CLI, vous passez de l'un à l'autre à tout moment, même pour un agent lancé à la main dans un terminal. Le chat déplie les étapes et les fichiers modifiés, et vous y répondez aux questions, aux autorisations et à l'approbation d'un nouveau dossier.

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/images/terminal-dark.webp">
  <img src="docs/images/terminal-light.webp" alt="La même session affichée dans un terminal">
</picture>

### Suivre les agents d'un coup d'œil

Les sous-agents apparaissent sous leur session, et un dessin montre les branches Git qui avancent et se rejoignent. Dans la barre de menus du Mac, l'icône de Merja dit si un agent travaille, attend votre réponse ou a terminé, même fenêtre fermée. Un clic ouvre [un panneau](docs/fr/app.md#le-panneau) pour répondre, écrire ou lancer une demande sans quitter l'application en cours.

Quand une app tourne en développement, un bouton avec son port l'ouvre dans votre navigateur, pour chaque projet et chaque copie de travail. Elle passe par SSH, sans rien exposer sur Internet.

### Faire travailler plusieurs agents

Chaque agent peut avoir sa propre copie du projet, sur sa branche. Un agent peut aussi en diriger d'autres : il répartit le travail, relit et réunit les branches. Une demande se met à la suite, se dicte ou s'accompagne d'images. Avant d'enregistrer, vous relisez chaque fichier modifié, vous demandez une correction ou vous faites le commit. [Comment ça marche](docs/fr/app.md#travailler-dans-une-copie-ou-en-équipe).

### Confier du travail et le reprendre

Sur le Mac et l'iPhone, une [tâche programmée](docs/fr/app.md#tâches-programmées) part à l'heure dite et un ticket GitHub [se confie à un agent](docs/fr/app.md#tickets). La recherche [retrouve une conversation](docs/fr/app.md#retrouver-une-conversation), le [résumé du jour](docs/fr/app.md#résumé-du-jour) dit ce qui s'est fait et les phrases qui reviennent [s'enregistrent](docs/fr/app.md#réutiliser-une-demande). Un changement qui ne convient pas [se défait dans les fichiers](docs/fr/app.md#revenir-en-arrière). Ces fonctions sont essayées avec des outils simulés, pas encore avec de vrais agents.

### Répondre depuis l'iPhone

L'app iPhone montre qui travaille et ce qui attend. Une autorisation se donne d'un glissement, ou depuis la Dynamic Island sans ouvrir l'app. Une [conversation mains libres et deux commandes Siri](docs/fr/iphone.md#mains-libres-et-siri) sont essayées dans un simulateur seulement. Une [app Apple Watch](docs/fr/iphone.md#apple-watch) permet de parler à un agent depuis le poignet, et une capture du site s'[annote au doigt](docs/fr/iphone.md#annoter-une-capture) avant de partir ; les deux restent à prouver sur de vrais appareils. Vous retrouvez aussi la conversation, le terminal, les projets, les pull requests et la consommation. Elle est en test interne par TestFlight, pas encore ouverte au public : vous pouvez la compiler vous-même avec Xcode, ou demander à rejoindre la bêta dans un [ticket](../../issues), sans y écrire votre adresse e-mail. [Ce qu'elle fait et ce qui reste à prouver](docs/fr/iphone.md).

### Savoir d'où vient une panne

Quand Claude Code ou Codex ne répond plus, Merja dit si le fournisseur a annoncé un incident. Il lit les pages de statut officielles des outils que vous avez installés et vous prévient dans la session concernée. [Fournisseurs suivis](docs/fr/app.md#état-des-services).

### Relire et fusionner à plusieurs

Les pull requests GitHub de tous vos projets sont dans un seul écran, celles qui attendent votre avis en premier. Merja montre les vérifications, les relectures et les fichiers modifiés. Vous donnez votre avis, vous fusionnez, ou vous demandez d'abord une relecture à Claude Code ou Codex. [Comment ça marche](docs/fr/app.md#pull-requests).

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/images/pulls-dark.webp">
  <img src="docs/images/pulls-light.webp" alt="Une pull request dans Merja : vérifications, relecture attendue et fichiers modifiés">
</picture>

### Protéger le serveur

Juste après l'installation, Merja montre ce qui protège déjà votre serveur et propose le reste : connexion par clé seulement, pare-feu, bannissement des adresses qui insistent, mises à jour de sécurité. Il vérifie ensuite qu'il peut encore se connecter. Sinon, le serveur revient seul à ses réglages d'avant. Sur Debian et Ubuntu, [avec un compte administrateur](docs/fr/app.md#protéger-le-serveur).

### Voir ce que vous consommez

La consommation est détaillée par compte, par session et par projet. Merja signale aussi les réglages et les habitudes qui coûtent cher.

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/images/consommation-dark.webp">
  <img src="docs/images/consommation-light.webp" alt="Écran Consommation, avec la répartition des jetons">
</picture>

### Passer d'un compte à l'autre

Avec plusieurs comptes Claude Code ou Codex, chaque session affiche le sien et ce qu'il lui reste. À l'ouverture, Merja conseille le compte à utiliser, par exemple celui dont la limite se renouvelle bientôt. Quand l'un atteint sa limite, vous continuez la même conversation avec un autre. [Ce qu'il faut savoir avant](docs/fr/app.md#plusieurs-comptes).

### Skills, serveurs MCP et comptes

Vous installez des skills après les avoir examinées. Vous voyez si vos serveurs MCP répondent, et Merja prévient quand la connexion Claude Code arrive à son terme.

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/images/skills-dark.webp">
  <img src="docs/images/skills-light.webp" alt="Écran Skills, avec les skills conseillées et les banques GitHub">
</picture>

### D'autres outils IA

Des outils d'autres éditeurs s'installent depuis les réglages et s'ouvrent dans un terminal. Mistral Vibe et Gemini CLI ont aussi le chat. La consommation reste réservée à Claude Code et Codex.

- Avec le compte de leur éditeur : Antigravity, Gemini CLI, Mistral Vibe, Kimi Code, MiniMax Code, Qwen Code, Grok Build, GitHub Copilot, Kiro, Junie, Devin, Amp, Droid et Auggie
- Avec le modèle de votre choix : OpenCode, Goose, Cline, Kilo Code, Crush et Pi

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/images/outils-dark.webp">
  <img src="docs/images/outils-light.webp" alt="Réglages des outils IA, avec les outils installés et ceux que l'on peut ajouter">
</picture>

## Télécharger et installer

Il vous faut :

- un Mac sous macOS 13 ou plus récent, Apple Silicon ou Intel, ou un PC sous Windows 10 ou 11 en 64 bits
- un serveur Linux x86_64 ou ARM64 accessible en SSH

Sans ordinateur, l'app iPhone [configure le serveur à elle seule](docs/fr/iphone.md#configurer-un-serveur-sans-ordinateur), avec Tailscale. Elle est encore en test interne.

Les agents ARM64 sont compilés mais n'ont encore jamais été exécutés.

L'app se prend dans l'onglet [Releases](../../releases) du dépôt : le fichier `.dmg` pour un Mac, le fichier `-setup.exe` pour Windows. Vous pouvez aussi [compiler l'app](#compiler-soi-même).

### Première ouverture sur Mac

L'app n'a pas de certificat Apple, donc macOS bloque sa première ouverture.

1. Ouvrez le `.dmg` et glissez Merja dans Applications
2. Ouvrez Merja une fois, puis fermez le message de blocage
3. Dans Réglages Système, ouvrez « Confidentialité et sécurité »
4. En bas de la page, cliquez sur « Ouvrir quand même » et confirmez

Cette marche à suivre est celle de macOS. Nous ne l'avons pas encore vérifiée avec un `.dmg` de Merja. macOS peut aussi redemander l'accès au Trousseau après une mise à jour.

### Première ouverture sur Windows

L'app n'a pas de certificat Microsoft non plus. Si Windows affiche « Windows a protégé votre ordinateur », cliquez sur « Informations complémentaires », puis « Exécuter quand même ». L'installateur ne demande pas de droits d'administrateur. [Ce qui change sur Windows](docs/fr/windows.md).

### Ensuite

Au premier lancement, l'app vous guide : [configurer un serveur](docs/fr/app.md#configurer-un-serveur).

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/images/accueil-dark.webp">
  <img src="docs/images/accueil-light.webp" alt="Accueil de Merja, qui demande où vivront vos projets">
</picture>

### Compiler soi-même

Les deux agents se compilent sous Linux x86_64, l'app sur un Mac avec Node.js 22 et Rust.

```bash
scripts/toolchain.sh        # sous Linux
scripts/build-agent.sh      # sous Linux, produit dist/agent/
./scripts/build-mac.sh      # sur le Mac, avec dist/agent/ copié
```

Détails : [compiler l'app](docs/fr/app.md#compiler-sur-un-mac) et [l'agent](docs/fr/agent.md#compiler).

## Comment ça marche

```mermaid
flowchart LR
  Mac["App Merja sur le Mac"] -- "Tailscale ou tunnel SSH" --> Agent["Agent Merja sur le serveur"]
  Agent --> Tmux["tmux"]
  Tmux --> Outils["Claude Code, Codex, autres outils"]
```

La clé SSH et le jeton de l'agent sont rangés dans le Trousseau du Mac. Le mot de passe du serveur ne sert qu'à déposer la clé et n'est jamais enregistré. L'agent tourne sans root et n'écoute qu'en local et sur Tailscale. L'app exige le certificat de l'agent, dont elle a reçu l'empreinte par SSH à l'installation. Un jeton valide donne un terminal sur le serveur, avec vos droits.

Détails : [architecture](ARCHITECTURE.md) et [limites sans root](ROOT-LIMITS.md).

## État réel du projet

Version à essayer.

Nos vérifications se font sous Linux : agent avec de vrais tmux et Git, interface dans Chromium, mise en page dans WebKit. Sur un Mac, l'app a été compilée et lancée sur un MacBook Air M1, jusqu'au bout de la configuration d'un serveur Debian 13 neuf. Sur Windows, un script installe l'app sur les machines de GitHub et s'en sert face à un vrai Ubuntu : configuration, chat, terminal, coupure, dictée et mise à jour.

Pas encore vérifié :

- le reste de l'app sur un Mac, dont les autres outils IA, les alertes de compte et l'état des serveurs MCP
- la connexion à un vrai compte pour les autres outils IA, et la reconnexion d'un serveur MCP menée au bout
- le chat de l'app face à un vrai Claude Code ou Codex, de bout en bout
- le passage d'une conversation entre deux vrais abonnements
- l'app utilisée à la main sur un PC Windows ([le détail](docs/fr/windows.md#pas-encore-vérifié))
- l'ouverture d'un `.dmg` téléchargé
- l'icône de la barre de menus sur un vrai Mac, et son panneau utilisé à la main (son ouverture est constatée sur un Mac de GitHub)
- les tâches programmées, le retour en arrière et les tickets avec de vrais agents et un vrai dépôt GitHub
- la conversation mains libres en voiture, et Siri avec l'iPhone verrouillé
- l'annotation et les nouveaux écrans iPhone sur de vrais appareils ; CarPlay, préparé mais inactif
- l'annonce d'une panne pendant un vrai incident : elle est essayée avec un incident passé, rejoué
- l'agent sur une machine ARM64

## Développer

```bash
. scripts/env.sh
cargo fmt --check && cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
cargo build -p merja-agent -p merja-client --bins --example bridge
cd apps/desktop && npm ci
npm run typecheck && npm run lint && npm test
npm run test:app
```

Pour ouvrir l'interface face à un serveur simulé, voir [développer](docs/fr/app.md#développer).

## Documentation

- [Index](docs/fr/README.md)
- [L'app](docs/fr/app.md)
- [L'app iPhone](docs/fr/iphone.md)
- [L'agent](docs/fr/agent.md)
- [Publier une version](docs/fr/publier.md)
- [Architecture](ARCHITECTURE.md)
- [Plan](PLAN.md)
- [Limites sans root](ROOT-LIMITS.md)
- [Changements](CHANGELOG.md)
- [Contribuer](CONTRIBUTING.md)
- [Signaler une faille](SECURITY.md)

## Licence

Merja est un logiciel libre, sous [licence Apache 2.0](LICENSE). Les composants qu'il embarque gardent la leur : [liste et textes](THIRD-PARTY-LICENSES.txt).

Les logos des outils appartiennent à leurs éditeurs. Leur origine est notée [avec les fichiers](apps/desktop/src/features/tools/logos/LISEZMOI.md).
