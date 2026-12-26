# Publier une version

[English](../en/publishing.md) · [Index](README.md) · [L'app](app.md)

Le workflow `release.yml` produit un `.dmg` pour Apple Silicon et Intel. Une étiquette `v…` le dépose dans l'onglet Releases avec un fichier `SHA256SUMS`, et avec la mise à jour que lisent les apps installées si la clé existe. Lancé à la main, il garde seulement un artefact.

```bash
scripts/version.sh 1.2.3        # change la version partout
# compléter CHANGELOG.md, relire .github/release-notes.md, puis commit
git tag v1.2.3 && git push origin main v1.2.3
```

## Signature Apple (facultative)

Sans les secrets ci-dessous, le workflow produit un .dmg sans certificat Apple : c'est le cas
aujourd'hui. La signature n'a pas encore été essayée. Dès qu'ils seront **tous** présents, il signera et
notariera sans autre changement. S'il en manque une partie, il s'arrêtera en les nommant.

À créer dans GitHub, *Settings → Secrets and variables → Actions*. Aucune valeur ne doit entrer dans
le dépôt.

| Secret | Contenu | Où l'obtenir |
|---|---|---|
| `APPLE_CERTIFICATE` | certificat *Developer ID Application* exporté en .p12, encodé en base64 | Trousseau d'accès du Mac |
| `APPLE_CERTIFICATE_PASSWORD` | mot de passe choisi à l'export du .p12 | choisi par vous |
| `APPLE_SIGNING_IDENTITY` | nom complet du certificat, `Developer ID Application: … (…)` | `security find-identity -v -p codesigning` |
| `APPLE_API_ISSUER` | identifiant de l'émetteur (*Issuer ID*) | App Store Connect, *Users and Access → Integrations* |
| `APPLE_API_KEY` | identifiant de la clé (*Key ID*) | même page |
| `APPLE_API_PRIVATE_KEY` | contenu du fichier .p8 de la clé | même page, téléchargeable une seule fois |

Le workflow écrira la clé .p8 dans un fichier temporaire du runner et passera son chemin à Tauri
(`APPLE_API_KEY_PATH`).

## Mises à jour de l'app

L'app installée lit `https://github.com/<compte>/<dépôt>/releases/latest/download/latest.json`, sans compte
ni jeton. **Le dépôt doit être public** : sur un dépôt privé, GitHub répond que le fichier n'existe pas et
l'app dit qu'elle n'a pas pu chercher de mise à jour.

L'updater de Tauri n'accepte qu'une archive signée. Cette clé est indépendante d'Apple.

| Réglage GitHub | Type | Contenu |
|---|---|---|
| `TAURI_SIGNING_PRIVATE_KEY` | secret | clé privée créée par `npx tauri signer generate -w relay.key` |
| `TAURI_SIGNING_PRIVATE_KEY_PASSWORD` | secret | son mot de passe |
| `RELAY_UPDATE_PUBKEY` | variable | contenu du fichier `.pub` créé avec la clé |

Gardez une copie de la clé privée et de son mot de passe hors de GitHub. Sans elle, les apps déjà installées
ne peuvent plus être mises à jour ; avec elle, n'importe qui peut signer une version qu'elles accepteront.

Sans ces réglages, le `.dmg` est produit quand même et l'app ne cherche aucune mise à jour. Une version
compilée sans la clé doit être remplacée une fois à la main.

Le workflow vérifie la signature avant d'écrire `latest.json`. Le passage d'une version à la
suivante a été essayé sur un Mac, de la 0.1.0 à la 0.2.1.

## App iPhone

L'app installée par TestFlight annonce une nouvelle version à l'ouverture. TestFlight ne la prévient pas : elle lit le même
`latest.json` que l'app Mac, les deux apps ayant toujours le même numéro. Attendez donc que la version iPhone soit dans
TestFlight avant de poser l'étiquette `v…`, sinon l'annonce arrive trop tôt.

`ios-release.yml` compile l'app iPhone et l'envoie à TestFlight, pour les testeurs internes seulement. Il se lance
à la main depuis `main`. Il n'a **pas encore été essayé** : les versions de test
sont envoyées par [Xcode Cloud](iphone.md#avec-xcode-cloud).

À faire une fois, dans le compte développeur :

1. *Certificates, Identifiers & Profiles → Identifiers* : créer le groupe d'apps `group.<identifiant>`, puis quatre
   App ID : `<identifiant>`, `<identifiant>.island` et `<identifiant>.notice`, rattachés à ce groupe, et
   `<identifiant>.watchkitapp` pour la montre, sans groupe ni capacité. Ce dernier doit exister avant le premier envoi : sans
   lui, l'export serait sans doute refusé, iPhone compris (à prouver ;
   [aide d'Apple](https://developer.apple.com/help/account/identifiers/register-an-app-id)). Le premier a
   aussi *Push Notifications* et *Time Sensitive Notifications*. L'identifiant du projet est
   `fr.hugoinformatique.relay.ios`.
2. *App Store Connect → Apps* : créer l'app avec ce premier identifiant.
3. *App Store Connect → Users and Access → Integrations* : une clé d'API avec le rôle *Admin*, que demande la
   signature gérée par Apple.

Secrets GitHub : `APPLE_API_ISSUER`, `APPLE_API_KEY` et `APPLE_API_PRIVATE_KEY`, les mêmes que ci-dessus, et
`APPLE_TEAM_ID`. La variable `RELAY_IOS_BUNDLE_ID` remplace l'identifiant du projet si besoin.

La clé d'envoi des notifications (APNs) est une autre clé `.p8`. Elle va sur votre serveur, jamais dans GitHub :
[iphone.md](iphone.md#envois-du-serveur).

## Rendre un dépôt public

1. Avant, lancer `gitleaks git` ou un outil équivalent : tout l'historique devient lisible, pas seulement les
   fichiers actuels. Les journaux et les artefacts des workflows aussi, comme les commits de branches supprimées.
2. Après, activer *Settings → Advanced Security → Private vulnerability reporting*, sur lequel compte
   `SECURITY.md`.
3. Protéger la branche `main` et les étiquettes `v*`, puisqu'une étiquette publie une version.
4. Télécharger le `.dmg` depuis un navigateur sans compte GitHub et l'ouvrir sur un Mac.
