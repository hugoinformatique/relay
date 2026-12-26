# The iPhone app

[Français](../fr/iphone.md) · [Index](README.md) · [The Mac app](app.md) · [The agent](agent.md)

The app talks directly to the agent on your server, over its Tailscale address. No Relay service sits in
between. It requires iOS 26.1. Its interface is in French.

**Status on 26/12/2026**: tried in a simulator, on the demo and against a fake agent, then installed on a real
iPhone through TestFlight, in internal testing. It is not open to the public. What remains to be proven is listed [below](#not-proven-yet).

## Connect a server

1. Install Tailscale on the iPhone and sign in with the account you use on the Mac.
2. Open Relay on the iPhone and leave the welcome screen open. It announces the server it found: check its name, then tap
   *Oui, relier*.

### How the server is found

iOS does not let an app see the other machines of the Tailscale network. So the server calls the iPhone, on port 7411,
and only an iPhone of the same owner. The Mac app does it too, as long as it is open. The iPhone app only listens on its
welcome screen and in its scanner, and never outside its Tailscale address.

It takes a few seconds after *Ajouter un iPhone* on the Mac or `relay-agent pair`. Otherwise up to ten seconds on the first
day, then up to a minute. Calls stop once a second device is connected: for another iPhone, use *Ajouter un iPhone*.

If your Tailscale access rules keep your servers from calling your devices, leave the Mac app open, or add a rule that
allows port 7411 to your devices. A server with a Tailscale tag (`tag:…`) knows its owner from the devices already
connected through Tailscale.

### With a code

1. Show the code, either way:
   - on the server, in a terminal: `relay-agent pair`;
   - on the Mac: *Réglages → Appareils autorisés → Ajouter un iPhone*.
2. In Relay on the iPhone, scan the code. It works once and expires after five minutes.

Without a camera, copy the link under the code and paste it in the app's scanner.

The code holds the address, the fingerprint of the agent's certificate and a single-use code. The iPhone gets
its own token, kept in this device's Keychain. It can be revoked from the Mac or from another device.

### With the Mac off

The iPhone does not need the Mac. The agent is a service on the server: it runs with the Mac closed, keeps sessions open
and sends notifications by itself. It starts again with the server if the latter keeps your services after you log out
(“linger”), which the installation checks. The iPhone reaches it over Tailscale, connected on both sides. A server linked to the Mac through a plain SSH tunnel has no address for the iPhone:
`relay-agent pair` says so.

The Mac app installs the agent it carries. If it is older than the one on the server, it replaces it and the iPhone loses
live tracking and notifications: keep both apps on the same version.

To do without the Mac from the start, [install the agent by hand](agent.md#commands), then run `relay-agent pair`.

« Essayer la démonstration » opens the app on recorded data, without a server.

## Manage your agents

| Where | What you can do |
|---|---|
| **Agents** | see who works and at which step, answer, open, rename, stop, reopen or end a session |
| **Conversation** | read and write, attach images, dictate, line up requests, unfold the steps and changed files, `/` commands, follow a subagent, change account |
| **Terminal** | the same session, with Esc, Tab, Ctrl, the useful signs and a joystick for the arrows; pinch changes the size |
| **Projets** | Git state, apps in development, changed files, commits, branches, worktrees, new session in this folder |
| **Relectures** | pull requests: checks, files, discussion, review, merge, review by an AI; GitHub issues |
| **Consommation** | what each account has left, recommended account, tokens per day and per project |

Installing a tool, adding an account or protecting the server still happens on the Mac.

**Dictate.** Tap the microphone in the field, speak, then tap the check mark. The text joins your draft and is never sent on
its own. By default the iPhone transcribes by itself, sending nothing to Apple. To recognise technical words better, choose
a service in **Réglages** (settings), **Dictée** (dictation): [the same as on the Mac](app.md#dictate-a-message), with a
shared setting.

**Line up.** While the agent works, the button at the end of the field keeps your request for later. Your server will send
it, iPhone on or off. Tap "…" on a request to edit it, send it now or remove it:
[the same rules as on the Mac](app.md#line-up-requests).

**A copy, or a team.** In a new session, "Façon de travailler" (way of working) gives the agent its own copy of the project, or
lets it lead other agents that each have theirs: [as on the Mac](app.md#work-in-a-copy-or-as-a-team). The project page lists
the team under the one that leads it. To remove a copy, swipe it left.

**Review and commit.** A session's "…" menu and the project page show what the agent changed, file by file. Ask for a fix,
or choose the files, write a message and commit: [the same rules as on the Mac](app.md#review-and-commit). For a working
copy, swipe its row left.

**See the app being built.** When an agent starts the site or app it is coding, a button opens it from its conversation, and
the project page lists all the ones that are running. You browse it as in Safari, live reload included. A page that calls
its API through `localhost` finds it too, if the API was started from the same folder. **Montrer à l'agent** (show the agent)
captures the screen so you can [annotate it](#annotate-a-screenshot). Nothing becomes public: the page goes through the agent's
encrypted connection, and the iPhone opens a port for itself only, for the length of the visit. Each project keeps its own
sign-ins and preferences; they are erased when you remove the server. The server needs an agent as recent as the app.

A terminal has a single size, that of the last screen that opened it. Opening it on the iPhone also shrinks it on
the Mac. The app says so when the other screen has taken over, and offers to fit the terminal again.

## Annotate a screenshot

**Montrer à l'agent** opens the screenshot under the title *Annoter* (annotate). One finger draws in red, two fingers zoom and
move. You can undo the last stroke, erase everything, and type or dictate a note. When several sessions are possible, pick the
one to receive it.

The agent receives the screenshot with the strokes, your note, the path of the page (without the address or its parameters)
and the size of the screen. It is sent right away, without taking your draft along. If a question is waiting for an answer,
the screenshot and its text go into the message field. A failed send leaves the drawing on screen.

## Find, schedule, rewind

These screens need an agent as recent as the app. They follow the Mac's rules.

- **Daily summary.** *Aujourd'hui* (today), at the top of the Agents page: conversations, commits, scheduled tasks and usage,
  with arrows to change day. Days follow the iPhone's time zone; usage follows the server's. *Réglages → Rappel quotidien*
  (daily reminder) sends, at the time you choose (6 pm by default), a local notification that holds nothing about the day.
- **[Scheduled tasks](app.md#scheduled-tasks).** At the top of the Agents page: create them, pause them, run them now, read
  their latest runs. The server starts them, even with the iPhone off.
- **[Saved requests](app.md#reuse-a-request).** In the add button left of the field: picking one adds it to your draft,
  nothing is sent. They are managed in **Réglages** (Settings), where a swipe schedules one.
- **Search.** The field of the Agents page shows open sessions, then, from three characters on, the server's
  [conversations](app.md#find-a-conversation). Tapping one reopens it.
- **[Rewind](app.md#rewind).** The "…" menu of a Claude Code or Codex session, or a long press on one of your requests. You
  see what will change before you confirm, and the rewind can be undone.
- **[Issues](app.md#issues).** In Relectures (reviews), *Tickets* tab, those assigned to you first. *Confier à un agent* (hand
  to an agent) opens a session in a copy of the project. GitHub is signed in from the Mac.

## Hands-free and Siri

**Mains libres** (hands-free), in a session's menu or in the message field's menu, opens a spoken conversation with Claude
Code or Codex. Relay listens, sends after a pause, waits for the agent, reads a summary of the reply, then listens again. It
needs dictation: the chosen service, or the iPhone's own recognition.

- "Stop" quits. "Suite" reads the rest of a long reply. The voice and the recognised words are French.
- Questions are answered by voice, with a number, a choice or a few words. After three failed tries, or for a secret answer,
  they wait on screen.
- **Voice approves nothing**: a permission request or a plan is read aloud, then waits for your finger.
- Touching the drop ends your sentence, interrupts the reading or resumes after a pause. Three silences in a row, or
  removed earphones, pause it.
- Keep Relay open: locked or in the background, the app no longer reads. The loop resumes when you come back.

**Siri**, without opening the app. The phrases are French:

- "Demander à un agent avec Relay" (ask an agent) sends a request;
- "Dernière réponse de Relay" (last reply) says the last reply, or that the agent is waiting for you. Nothing gets approved
  from there.

With no session named, Siri takes the last one that moved; for the last reply, a waiting session comes first. With Relay's
Face ID lock on, Siri refuses these two commands. Otherwise they are meant to work with the iPhone locked, once it has been
unlocked since startup.

Tried in a simulator, on the demo. On a real iPhone, all of this is still to be proven.

## Answer with one gesture

A permission request slides: right to allow, left to refuse. You feel a notch when the gesture becomes decided;
going back cancels it. The buttons do the same.

- A request too long to be read in full where it is shown cannot be allowed there. The island and the widget then
  only offer « Refuser » and « Lire et répondre ».
- « Toujours autoriser » only exists behind a button, with what it allows written out.
- *Réglages → Protection* adds Face ID before allowing. Approval then happens in the app only: the island and
  the widget keep nothing but the refusal, and notifications open the session.

## Dynamic Island, Lock Screen and widgets

A single Live Activity sums up the whole server: the most important session, its step, its time and the waiting
request. It offers the short answers. With the phone locked, iOS asks for Face ID before sending.

- App open: it keeps the activity up to date itself.
- App closed: your server writes it, provided it has the [push key](#pushes-from-the-server).
- An activity lives eight hours at most; Relay starts another one before that if an agent is still working.

There are also two widgets (agents, account limits), a “Nouvelle session” button for Control Center, and Siri
shortcuts: « Que font mes agents dans Relay ». To send a request by voice, see
[Hands-free and Siri](#hands-free-and-siri).

**Continue.** The notification of an agent that has finished has a *Continuer* button: type or dictate what comes next, iOS
asks you to unlock, and the message is sent without opening the app. If it does not leave, a notification says so and the text
is kept in the conversation's field. After an uncertain send nothing can be resent with one gesture: check the conversation.
The button is absent when Relay is not sure which session is concerned.

## Apple Watch

The watch app needs watchOS 26. It goes through the iPhone: it never reaches the server and receives neither a token nor an
address.

- It shows up to six running conversations, those waiting first, and the last reply.
- Tap *Parler* (talk) and dictate. The message leaves after three seconds, time enough to cancel. With VoiceOver, nothing is
  sent without a gesture.
- It answers questions, and allows or refuses when the rules of the request permit. Otherwise it sends you to the iPhone.
  With *Face ID avant d'autoriser* (Face ID before allowing), approval happens on the iPhone.
- iPhone out of reach: the message waits and leaves later. You can cancel it as long as it has not left.
- A message is sent only once. If the server never answers, it shows *Envoi incertain* (uncertain send) and does not resend
  it by itself.

Tried through screenshots in a simulator, with made-up data. On a real watch, all of it is still to be proven.

## CarPlay

Prepared but **inactive**: Apple must grant the entitlement first. The car would list the running conversations; tapping one
opens a [hands-free](#hands-free-and-siri) conversation. Nothing can be approved in the car, and with Relay's Face ID lock on
nothing is available. Switching to another CarPlay app suspends the conversation; microphone permission is granted on the
iPhone. None of these screens has ever run: not yet proven.

Once the entitlement is granted:

1. On the developer portal, turn on the CarPlay capability for voice-based conversational apps on the app's identifier, then
   regenerate the profiles.
2. Set `RELAY_CARPLAY = 1` in `apps/ios/Config/Relay.xcconfig`. If `Local.xcconfig` forces `RELAY_APP_ENTITLEMENTS`, remove
   that line.
3. Build with Xcode 26.4 or later.

## Pushes from the server

Notifying an iPhone whose app is closed goes through Apple. Your server writes to Apple itself, with a key from
your developer account.

1. On developer.apple.com, *Certificates, Identifiers & Profiles → Keys*, create a key with *Apple Push
   Notifications service (APNs)*. The `AuthKey_….p8` file can only be downloaded once.
2. Put it in Files on the iPhone, then *Réglages → Envois du serveur*: choose it, fill in *Key ID* and *Team ID*.
3. Send a test notification.

What to know:

- The content is encrypted (AES-256-GCM) with a key only this iPhone and your server know. Apple sees a generic
  text, « Un agent vous attend », the time and the size of the message.
- The `.p8` key stays on the server, in a file only your user can read, and never comes back out. It allows
  sending notifications to **all** the apps of your developer account: keep it on a server you trust, and revoke
  it at Apple if in doubt.
- It must come from the account that signed the app. With an app signed by someone else, pushes are impossible:
  there is no shared relay.

A request settled in under three seconds notifies no one. A task under twenty seconds starts no activity.

## Build

You need a Mac with Xcode 26.4 or later, even with CarPlay inactive (check the version set in Xcode Cloud), and Xcode 27 for an iPhone running iOS 27. The app was compiled with
Xcode 26.6, and archived with Xcode 27.3. `apps/ios/Relay.xcodeproj` opens as is.

For a real iPhone, create `apps/ios/Config/Local.xcconfig`, ignored by Git:

```
DEVELOPMENT_TEAM = your Team ID
RELAY_BUNDLE_ID = your.identifier
```

The identifier and the app group `group.<identifier>` must exist in your account. Xcode creates them on the first
run with automatic signing. On the first build, Xcode asks you to trust the `SwiftTermBuildInfoPlugin` plugin: accept, it
writes the version of the terminal. Publishing: [publishing.md](publishing.md#iphone-app).

### With Xcode Cloud

Apple's developer membership includes 25 compute hours per month. The app arrives through TestFlight, without a cable. You
need an active membership and admin rights on the GitHub repository.

1. In Xcode, clone the repository and pick your branch: a ZIP folder will not do, Xcode Cloud reads the address of the
   repository from Git. Run the app once on the iPhone first, which creates the identifiers and the app group.
2. In *Signing & Capabilities*, target *Relay*, write the identifier in full: Xcode does not always read it from an
   `.xcconfig` file.
3. *Report navigator → Cloud → Get Started*: choose *Relay*, then *Edit Workflow*. In *Branch Changes*, replace the default
   branch with yours (*Custom Branches*). Keep only the *Archive* action, set to *TestFlight (Internal Testing Only)*.
4. Grant access to GitHub and let Xcode create the app record. Its name must be free on the App Store: if it is taken, pick
   another one, the name under the icon does not change. Start the first build.
5. In App Store Connect, on the app's *TestFlight* tab, create an internal testing group with yourself in it. It must exist
   before the next step.
6. Edit the workflow: *Post-Actions → TestFlight Internal Testing*, with that group. Later builds arrive on their own; add
   the first one to the group by hand.
7. On the iPhone, install TestFlight with the same Apple account.

If the archive succeeds but the export fails (“Exporting for App Store Distribution failed”), a capability is missing at
Apple, which Xcode Cloud does not always create by itself. On the *Identifiers* page of your developer account: the group
`group.<identifier>`, selected under *App Groups* for the app, `.island` and `.notice`; the `.watchkitapp` App ID, with no capability; *Push Notifications* and *Time
Sensitive Notifications* for the app only. Then start the build again.

`ci_scripts/ci_post_clone.sh` gives your team to the project and trusts SwiftTerm's plugin. Package versions are pinned in
`Package.resolved`: keep this file in Git, Xcode Cloud stops without it.

### With a free Apple account, or one not approved yet

Apple does not open its pushes to free accounts: Xcode would refuse to sign the app as is. Write this in
`Local.xcconfig` instead:

```
RELAY_BUNDLE_ID = your.identifier.trial
RELAY_APP_ENTITLEMENTS = Config/Extension.entitlements
```

1. In Xcode, *Settings → Accounts*: add your Apple account.
2. *Relay* project, *Signing & Capabilities* tab: choose your team for *Relay*, *RelayIsland*,
   *RelayNotice* and *RelayWatch*.
3. Plug in the iPhone, turn on *Settings → Privacy & Security → Developer Mode*, then run the app.
4. On the first launch, trust your account in *Settings → General → VPN & Device Management*.

The app expires after seven days: run it again from Xcode. The island and notifications only live while the app is open.
The trial identifier keeps the real one free for the paid account. Once that account is approved, remove both lines,
choose the new team and link the server again.

```bash
apps/ios/scripts/test-kit.sh              # Swift core, on Linux (Docker)
node apps/ios/scripts/types.mjs           # models, after an API change; --check verifies
apps/ios/scripts/record.py                # demo answers, against the real agent
bash apps/ios/scripts/build.sh simulateur # on a Mac
bash apps/ios/scripts/try.sh light        # tests and screenshots in a simulator
bash apps/ios/scripts/build.sh montre     # watch app; try.sh montre takes the screenshots
```

Without a Mac, push a `ci/ios…` branch: `ios.yml` builds, tries in light and dark, and keeps the screenshots for
five days. On a private repository, one Mac minute at GitHub counts ten times as much as one Linux minute: a line
`Essais : test4Ile` in the commit message only runs that test.

## Troubleshoot

| What the app says | What to do |
|---|---|
| Le serveur ne répond pas | open Tailscale on the iPhone and check that it is connected |
| Just after installing, tapping *Autoriser* (allow) in the island does nothing | wait a few seconds and tap again: iOS has not registered the app's buttons yet (seen in a simulator). Nothing gets approved by mistake |
| L'identité du serveur a changé | expected after reinstalling the agent: remove the server and connect it again. Otherwise, do not go on |
| Cet iPhone n'est plus autorisé | access was revoked: connect again |
| Pushes stay « En attente » | allow notifications; an app installed by Xcode and a TestFlight app do not use the same Apple service, Relay detects it when registering |

## Not proven yet

- Finding the server on a real iPhone: the agent was tried with a fake phone at a real Tailscale address, the app in a
  simulator.
- Announcing a new version, which opens TestFlight: the window was tried in a simulator, without TestFlight.
- Reading the QR code with the camera, connecting through the real Tailscale tunnel, and resuming when moving from Wi-Fi
  to mobile data. In the simulator, the connection goes through an address in the same range.
- Real pushes through Apple: island with the app closed, notifications, restart before eight hours.
- Face ID, haptics, gestures and smoothness under a real finger.
- Keychain shared between the app and its extensions, which requires a signed app.
- An app in development opened on a real iPhone, on mobile data, with a heavy project. In the simulator, the page goes
  through a fake agent.
- Dictation: the microphone, the iPhone's own recognition and a real service. The simulator plays a sample dictation.
- Installing with a free Apple account.
- Hands-free: the microphone and silence detection, in a car too, Bluetooth, an incoming call, the voice, the proximity
  sensor, coming back after locking.
- Siri commands, locked iPhone included.
- Daily summary, daily reminder, scheduled tasks, saved requests, search, rewind and issues on a real iPhone, with real
  agents.
- Annotation: drawing with a finger then zooming with no stray stroke, sending after a zoom, real dictation, VoiceOver.
- "Continuer" from a real notification, on the iPhone and on the watch.
- Apple Watch: link with the iPhone, waking the iPhone app, delayed sending, dictation, approvals, signing.
- CarPlay: everything, for lack of Apple's entitlement and of a car.
