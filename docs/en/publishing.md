# Publish a version

[Français](../fr/publier.md) · [Index](README.md) · [The app](app.md)

The `release.yml` workflow produces a `.dmg` for Apple Silicon and Intel. A `v…` tag puts it in the Releases tab with a `SHA256SUMS` file, along with the update read by installed apps when the key exists. Run by hand, it only keeps an artifact.

```bash
scripts/version.sh 1.2.3        # changes the version everywhere
# complete CHANGELOG.md, review .github/release-notes.md, then commit
git tag v1.2.3 && git push origin main v1.2.3
```

## Apple signing (optional)

Without the secrets below, the workflow produces a .dmg with no Apple certificate: this is the case
today. Signing has not been tried yet. Once **all** of them exist it will
sign and notarize with no other change. If only some are present it will stop and name the missing ones.

Create them in GitHub under *Settings → Secrets and variables → Actions*. No value may enter the
repository.

| Secret | Content | Where to get it |
|---|---|---|
| `APPLE_CERTIFICATE` | *Developer ID Application* certificate exported as .p12, base64-encoded | Keychain Access on the Mac |
| `APPLE_CERTIFICATE_PASSWORD` | password chosen when exporting the .p12 | chosen by you |
| `APPLE_SIGNING_IDENTITY` | full certificate name, `Developer ID Application: … (…)` | `security find-identity -v -p codesigning` |
| `APPLE_API_ISSUER` | *Issuer ID* | App Store Connect, *Users and Access → Integrations* |
| `APPLE_API_KEY` | *Key ID* | same page |
| `APPLE_API_PRIVATE_KEY` | content of the key's .p8 file | same page, can be downloaded only once |

The workflow will write the .p8 key to a temporary file on the runner and pass its path to Tauri
(`APPLE_API_KEY_PATH`).

## App updates

The installed app reads `https://github.com/<account>/<repository>/releases/latest/download/latest.json`,
without an account or token. **The repository must be public**: on a private one, GitHub answers that the
file does not exist and the app says it could not look for an update.

The Tauri updater only accepts a signed archive. This key is independent from Apple.

| GitHub setting | Type | Content |
|---|---|---|
| `TAURI_SIGNING_PRIVATE_KEY` | secret | private key created by `npx tauri signer generate -w relay.key` |
| `TAURI_SIGNING_PRIVATE_KEY_PASSWORD` | secret | its password |
| `RELAY_UPDATE_PUBKEY` | variable | content of the `.pub` file created with the key |

Keep a copy of the private key and its password outside GitHub. Without it, installed apps can no longer be
updated; with it, anyone can sign a version they will accept.

Without these settings the `.dmg` is still produced and the app looks for no update. A version built
without the key has to be replaced by hand once.

The workflow verifies the signature before writing `latest.json`. Moving from one version to the next was
tried on a Mac, from 0.1.0 to 0.2.1.

## iPhone app

The app installed through TestFlight announces a new version when it opens. TestFlight does not tell it: it reads the same
`latest.json` as the Mac app, since both apps always share one number. So wait until the iPhone version is in TestFlight
before pushing the `v…` tag, or the announcement comes too early.

`ios-release.yml` builds the iPhone app and sends it to TestFlight, for internal testers only. It is started by
hand from `main`. It has **not been tried yet**: test versions are sent by
[Xcode Cloud](iphone.md#with-xcode-cloud).

To do once, in the developer account:

1. *Certificates, Identifiers & Profiles → Identifiers*: create the app group `group.<identifier>`, then four App
   IDs: `<identifier>`, `<identifier>.island` and `<identifier>.notice`, attached to that group, and
   `<identifier>.watchkitapp` for the watch, with no group and no capability. It must exist before the first upload: without
   it the export would probably be refused, iPhone included (not yet proven;
   [Apple's help](https://developer.apple.com/help/account/identifiers/register-an-app-id)). The first one also
   has *Push Notifications* and *Time Sensitive Notifications*. The project's identifier is
   `fr.hugoinformatique.relay.ios`.
2. *App Store Connect → Apps*: create the app with that first identifier.
3. *App Store Connect → Users and Access → Integrations*: an API key with the *Admin* role, required by signing
   managed by Apple.

GitHub secrets: `APPLE_API_ISSUER`, `APPLE_API_KEY` and `APPLE_API_PRIVATE_KEY`, the same as above, and
`APPLE_TEAM_ID`. The `RELAY_IOS_BUNDLE_ID` variable replaces the project's identifier if needed.

The notification key (APNs) is another `.p8` key. It goes on your server, never in GitHub:
[iphone.md](iphone.md#pushes-from-the-server).

## Making a repository public

1. Before, run `gitleaks git` or a similar tool: the whole history becomes readable, not only the current files.
   So do the workflow logs and artifacts, and the commits of deleted branches.
2. After, enable *Settings → Advanced Security → Private vulnerability reporting*, which `SECURITY.md` relies
   on.
3. Protect the `main` branch and `v*` tags, since a tag publishes a version.
4. Download the `.dmg` from a browser with no GitHub account and open it on a Mac.
