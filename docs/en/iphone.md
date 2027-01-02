# The iPhone app

[Français](../fr/iphone.md) · [Index](README.md) · [The Mac app](app.md) · [The agent](agent.md)

The app talks directly to the agent on your server, over its Tailscale address. No Merja service sits in
between. It requires iOS 26.1. It speaks English, French and Arabic, following the iPhone's language; iOS lets you
change it for Merja alone, in its own settings. English and Arabic have been tried in a simulator, not on a real iPhone yet.

**Status on 26/12/2026**: tried in a simulator, on the demo and against a fake agent, then installed on a real
iPhone through TestFlight, in internal testing. It is not open to the public. What remains to be proven is listed [below](#not-proven-yet).

## Connect a server

1. Install Tailscale on the iPhone and sign in with the account you use on the Mac.
2. Open Merja on the iPhone and leave the welcome screen open. It announces the server it found: check its name, then tap
   *Yes, connect*.

### How the server is found

iOS does not let an app see the other machines of the Tailscale network. So the server calls the iPhone, on port 7411,
and only an iPhone of the same owner. The Mac app does it too, as long as it is open. The iPhone app only listens on its
welcome screen and in its scanner, and never outside its Tailscale address.

It takes a few seconds after *Add an iPhone* on the Mac or `merja-agent pair`. Otherwise up to ten seconds on the first
day, then up to a minute. Calls stop once a second device is connected: for another iPhone, use *Add an iPhone*.

If your Tailscale access rules keep your servers from calling your devices, leave the Mac app open, or add a rule that
allows port 7411 to your devices. A server with a Tailscale tag (`tag:…`) knows its owner from the devices already
connected through Tailscale.

### With a code

1. Show the code, either way:
   - on the server, in a terminal: `merja-agent pair`;
   - on the Mac: *Settings → Authorized devices → Add an iPhone*.
2. In Merja on the iPhone, scan the code. It works once and expires after five minutes.

Without a camera, copy the link under the code and paste it in the app's scanner.

The code holds the address, the fingerprint of the agent's certificate and a single-use code. The iPhone gets
its own token, kept in this device's Keychain. It can be revoked from the Mac or from another device.

### Setting up a server without a computer

You need a Linux server (a VPS or a machine at home), its user and password, and Tailscale on the iPhone. On the welcome
screen or in the settings, tap *Set up a server*:

1. **Pick the machine.** Merja offers those that answer over SSH on your Wi-Fi, and those of your Tailscale network with a
   common name (`ubuntu`, `raspberrypi`, `proxmox`…). Otherwise, type its name or IP address. `user@address` and
   `address:port` are understood.
2. **Sign in** with the server's password. Merja does not save it. If the server only accepts keys, the app creates one and
   gives you the line to paste at your hosting provider or in `~/.ssh/authorized_keys`. With Tailscale SSH, nothing is asked.
3. **Read what Merja found**, then install. If Tailscale is missing on the server, the app opens a terminal with the command
   already written: you are the one who runs it and types your password.
4. **The iPhone links by itself**, without a QR code. What remains is installing Claude Code or Codex, in *Settings → AI tools*.

A server that already has Merja is neither reinstalled nor updated: the iPhone links to it.

**Seeing all your Tailscale machines.** iOS does not give this list to an app. To get it, create in the Tailscale console an
OAuth client limited to reading devices (*Trust credentials*, *Devices: Core, Read* scope), then paste its key in the app. It
is used once, at that moment, and not saved. You can revoke it afterwards.

**What protects the installation.** The server's fingerprint is shown before the password is sent, and a fingerprint that
changes stops everything. The server downloads the agent published on GitHub; the iPhone checks its signature before it can be
run. If the server cannot reach GitHub, the iPhone downloads the agent and sends it over. The agent is installed in your home
folder, without administrator rights.

**Limits.** The server must present an Ed25519 or ECDSA key and accept AES-GCM, which OpenSSH does by default. A sign-in that
asks for a second code is not supported. `b2sum` is required; Debian, Ubuntu and Fedora have it.

### With the Mac off

The iPhone does not need the Mac. The agent is a service on the server: it runs with the Mac closed, keeps sessions open
and sends notifications by itself. It starts again with the server if the latter keeps your services after you log out
(“linger”), which the installation checks. The iPhone reaches it over Tailscale, connected on both sides. A server linked to the Mac through a plain SSH tunnel has no address for the iPhone:
`merja-agent pair` says so.

The Mac app installs the agent it carries. If it is older than the one on the server, it replaces it and the iPhone loses
live tracking and notifications: keep both apps on the same version.

**Updating the agent without the Mac.** *Settings → Server status* shows the agent's version and the
published one. "Install version …" asks for your consent, then the agent downloads it by itself, checks its
signature and restarts. Sessions keep running. If the new version does not hold, the former one comes back by itself and the
screen gives the reason. "Go back to version …" takes the previous one. The agent must have been published with this
ability (`agent.release`): an older one is updated one last time from the Mac. Not yet proven with a real release.

To do without the Mac from the start, [set the server up from the iPhone](#setting-up-a-server-without-a-computer).

"Try the demo" opens the app on recorded data, without a server.

## Manage your agents

| Where | What you can do |
|---|---|
| **Agents** | see who works and at which step, answer, open, rename, stop, reopen or end a session |
| **Conversation** | read and write, attach images and files, dictate, line up requests, unfold the steps and changed files, `/` commands, follow a subagent, change account |
| **Terminal** | the same session, with Esc, Tab, Ctrl, the useful signs and a joystick for the arrows; pinch changes the size |
| **Projects** | Git state, apps in development, changed files, commits, branches, worktrees, new session in this folder |
| **Reviews** | pull requests: checks, files, discussion, review, merge, review by an AI; GitHub issues |
| **Usage** | what each account has left, recommended account, tokens per day and per project |

### Prepare the server without the Mac

In **Settings**:

- **AI tools**: install Claude Code, Codex or another vendor's assistant, update them, let the server do it, approve
  new folders in advance, lighten screenshots. A failure shows its last lines. If the server lacks a program, the command to run is shown, and a
  terminal opens for you to type your password.
- **Accounts**: add an account, sign in, renew a sign-in about to expire.
- **Skills**: the recommended ones, the banks, a pasted GitHub address; what a skill contains before installing it, then update
  or remove it. [Same rules as on the Mac](app.md#skills).
- **MCP and instructions**: the state of each MCP server and its sign-in, and the content of `CLAUDE.md` and
  `AGENTS.md`.

**Projects**, **Add a project** copies a repository or creates one. **Reviews**
installs GitHub's tool and signs it in. **Usage** points out costly settings and removes them.

Signing in happens in a real terminal on the server. Merja reads the address and the code shown there to turn them into buttons:
open the page in Safari, copy the code, paste the answer. It keeps none of them. The terminal closes with the screen.

Still on the Mac: the first installation over SSH, protecting the server, which is checked by a new SSH connection, and the code
that links a new iPhone (or `merja-agent pair`).

**Conversation or terminal.** The button at the top of the session switches between them, and the choice is kept for each session. It
also appears for an agent started by hand or by another program: [the same rules as on the Mac](app.md#chat-or-terminal).

**Pick an account.** With several accounts, a new session shows what each has left and preselects the recommended one, with the
reason. The same list is used to change account during a conversation: [how Merja recommends](app.md#several-accounts).
*Settings → Accounts* adds an account found on the server, renames it or forgets it.

**Choose the AI's reasoning.** Under the first request, Merja advises how much the AI should think, with the reason. Your setting saved in
the tool stays selected if there is one. The same choice serves scheduled tasks and handed-over issues; in a conversation, it is in the
**More** menu. [What each tool allows](tools.md#the-ais-reasoning).

**See what was checked.** After a code change, a line under the last reply tells which tests, types, lint and build ran. A tap shows
the detail and **Run the checks**. [As on the Mac](app.md#what-was-checked).

**See what a session weighs at the start.** In a project, **At the start of a session** measures instructions,
skills and MCP servers, and turns off what is not used there. [As on the Mac](app.md#at-the-start-of-a-session).

**See what an agent is waiting for.** A pull request's checks, a server, another session: the wait is shown above the field, with its time
limit and a **Stop waiting** button. Merja writes to the agent when it is ready, whether the iPhone is on or off.

**Carry on in a new session.** In the **More** menu of a conversation, the agent writes a recap that you read over, then a new
session carries the work on, with the same AI or another one. If a request has nothing to do with a long conversation, a card offers to
open it apart. [As on the Mac](app.md#carrying-on-in-a-new-session).

**Attach a PDF.** As on the Mac, your server extracts its text, and the field says so once it is sent:
[attached files](app.md#chat-or-terminal).

**Dictate.** Tap the microphone in the field, speak, then tap the check mark. The text joins your draft and is never sent on
its own. By default the iPhone transcribes by itself, sending nothing to Apple. To recognise technical words better, choose
a service in **Settings**, **Dictation**: [the same as on the Mac](app.md#dictate-a-message), with a
shared setting. Before the first recording leaves, the iPhone asks for your consent, once per service. If you refuse, it
transcribes by itself. Change your mind on the same screen. A service installed on your server (`127.0.0.1`) asks nothing.

**Line up.** While the agent works, the button at the end of the field keeps your request for later. Your server will send
it, iPhone on or off. Tap "…" on a request to edit it, send it now or remove it:
[the same rules as on the Mac](app.md#line-up-requests).

**A copy, or a team.** In a new session, "Way of working" gives the agent its own copy of the project, or
lets it lead other agents that each have theirs: [as on the Mac](app.md#work-in-a-copy-or-as-a-team). The project page lists
the team under the one that leads it. To remove a copy, swipe it left.
"Name and note", in the same place or with a long press, gives it a name that replaces its branch or folder, on its
sessions too. The long press offers "Use automatic name":
[the same rules as on the Mac](app.md#work-in-a-copy-or-as-a-team).

**Review and commit.** A session's "…" menu and the project page show what the agent changed, file by file. Ask for a fix,
or choose the files, write a message and commit: [the same rules as on the Mac](app.md#review-and-commit). For a working
copy, swipe its row left.

**See the app being built.** When an agent starts the site or app it is coding, a button opens it from its conversation, and
the project page lists all the ones that are running. You browse it as in Safari, live reload included. A page that calls
its API through `localhost` finds it too, if the API was started from the same folder. **Show the agent**
captures the screen so you can [annotate it](#annotate-a-screenshot). Nothing becomes public: the page goes through the agent's
encrypted connection, and the iPhone opens a port for itself only, for the length of the visit. Each project keeps its own
sign-ins and preferences; they are erased when you remove the server. The server needs an agent as recent as the app.

A terminal has a single size, that of the last screen that opened it. Opening it on the iPhone also shrinks it on
the Mac, and the earlier size comes back when the iPhone leaves. The app says so when the other screen has taken over, and
offers to fit the terminal again.

## Annotate a screenshot

**Show the agent** opens the screenshot under the title *Annotate*. One finger draws in red, two fingers zoom and
move. You can undo the last stroke, erase everything, and type or dictate a note. When several sessions are possible, pick the
one to receive it.

The agent receives the screenshot with the strokes, your note, the path of the page (without the address or its parameters)
and the size of the screen. It is sent right away, without taking your draft along. If a question is waiting for an answer,
the screenshot and its text go into the message field. A failed send leaves the drawing on screen.

## Find, schedule, rewind

These screens need an agent as recent as the app. They follow the Mac's rules.

- **Daily summary.** *Today*, at the top of the Agents page: conversations, commits, scheduled tasks and usage,
  with arrows to change day. Days follow the iPhone's time zone; usage follows the server's. *Settings → Daily reminder*
  sends, at the time you choose (6 pm by default), a local notification that holds nothing about the day.
- **[Scheduled tasks](app.md#scheduled-tasks).** At the top of the Agents page: create them, pause them, run them now, read
  their latest runs. The server starts them, even with the iPhone off.
- **[Saved requests](app.md#reuse-a-request).** In the add button left of the field: picking one adds it to your draft,
  nothing is sent. They are managed in **Settings**, where a swipe schedules one.
- **Search.** The field of the Agents page shows open sessions, then, from three characters on, the server's
  [conversations](app.md#find-a-conversation). Tapping one reopens it.
- **[Rewind](app.md#rewind).** The "…" menu of a Claude Code or Codex session, or a long press on one of your requests. You
  see what will change before you confirm, and the rewind can be undone.
- **[Issues](app.md#issues).** In Reviews, *Issues* tab, those assigned to you first. *Assign to an agent*
  opens a session in a copy of the project. GitHub is signed in from this tab.

## Hands-free and Siri

**Hands-free**, in a session's menu or in the message field's menu, opens a spoken conversation with Claude
Code or Codex. Merja listens, sends after a pause, waits for the agent, reads a summary of the reply, then listens again. It
needs dictation: the chosen service, or the iPhone's own recognition.

- The voice and the command words follow the app's language. In English, say "stop", "stop it", "stop merja" or
  "merja stop" to quit, and "more", "read more", "read the rest", "continue", "go on" or "keep going" to hear the rest
  of a long reply. In French: "stop", "arrête", "arrête-toi", "stop merja" or "arrête merja", and "suite", "la suite",
  "lis la suite", "continue" or "continuer". In Arabic: "توقف", "قف", "كفى" or "اسكت", and "المزيد", "اقرأ الباقي", "أكمل",
  "تابع" or "واصل". The command must be the whole sentence. The iPhone's own recognition uses
  the language iOS gives it by default; that it matches a language chosen for Merja alone is not yet tried.
- Questions are answered by voice, with a number, a choice or a few words. After three failed tries, or for a secret answer,
  they wait on screen.
- **Voice approves nothing**: a permission request or a plan is read aloud, then waits for your finger.
- Touching the drop ends your sentence, interrupts the reading or resumes after a pause. Three silences in a row, or
  removed earphones, pause it.
- Keep Merja open: locked or in the background, the app no longer reads. The loop resumes when you come back.

**Siri**, without opening the app. The phrases exist in English, French and Arabic:

- "Ask an agent with Merja" sends a request;
- "Last reply from Merja" says the last reply, or that the agent is waiting for you. Nothing gets approved
  from there.

With no session named, Siri takes the last one that moved; for the last reply, a waiting session comes first. With Merja's
Face ID lock on, Siri refuses these two commands. Otherwise they are meant to work with the iPhone locked, once it has been
unlocked since startup.

Tried in a simulator, on the demo. On a real iPhone, all of this is still to be proven.

## Answer with one gesture

A permission request slides: right to allow, left to refuse. You feel a notch when the gesture becomes decided;
going back cancels it. The buttons do the same.

- A request too long to be read in full where it is shown cannot be allowed there. The island and the widget then
  only offer "Deny" and "Read and reply".
- "Always allow" only exists behind a button, with what it allows written out.
- *Settings → Protection* adds Face ID before allowing. Approval then happens in the app only: the island and
  the widget keep nothing but the refusal, and notifications open the session.

## Being notified

On first launch, iOS asks to allow notifications. If refused, a line at the top of the Agents screen says so, with a button
to the iOS settings; it can be closed. *Settings → Get notified* also reports urgent (time-sensitive) notifications and
Live Activities turned off in iOS.

The mode comes first:

| Mode | What you get |
|---|---|
| **Always** | notifications and Live Activity, even with the app closed |
| **App open** | while the app is on screen or in the background; the server wakes it and it writes the notification. iOS may delay that wake, and does not wake a closed app. Agent with `push.when`; an older agent only tells you while the app is on screen |
| **Never** | no notification and no activity, on any server; the filters are hidden |

It can also be changed by long-pressing the app icon, or with a Control Center button that moves to the next mode. If a
server is unreachable, the choice is kept and passed on at the next connection.

## Sounds

Four moments can be heard: your message has left, an agent is waiting for your answer, an agent has finished, an error or a
limit. *Settings → Get notified → Sounds* mutes everything, sets the volume and picks one of five styles, the same as
on the [Mac](app.md#sounds). Each moment can take the sound of another style, or none. A choice is heard right away, and each
moment can be listened to on its own, even with sounds muted.

- **App on screen.** Sounds follow the silent switch and mix with music. One only when several sessions change together, the
  question first. Nothing when opening or coming back to the app, for a new session, for a sub-agent, or during dictation or
  hands-free. A notification from the server on screen adds no second sound.
- **App in the background or closed.** The notification carries the chosen sound, at the iPhone's ringer volume; silent mode
  mutes everything. Merja's volume does not count, except at zero, which makes notifications silent. A session still working
  never rings. Agent with `push.sounds`; an older agent keeps the iOS sound.

## Dynamic Island, Lock Screen and widgets

A single Live Activity sums up the whole server: the most important session, its step, its time and the waiting
request. It offers the short answers. With the phone locked, iOS asks for Face ID before sending.

- App open: it keeps the activity up to date itself.
- App closed: [your server](#pushes-from-the-server) writes it.
- An activity lives eight hours at most; Merja starts another one before that if an agent is still working.
- One activity per server: duplicates, and those of a removed server, end when the app opens. Once swiped away, it does not
  come back before you next return to the app.
- If the island cannot open its content, it says why and what to do. For that case the app keeps, next to the Keychain, a
  copy of the sealing key only (never the access token) in the folder shared with its extensions, excluded from backups.
  *Settings → Server pushes* shows which way the last read went.

There are also two widgets (agents, account limits), a "New session" button for Control Center, and Siri
shortcuts: "What are my agents doing in Merja". To send a request by voice, see
[Hands-free and Siri](#hands-free-and-siri).

**Continue.** The notification of an agent that has finished has a *Continue* button: type or dictate what comes next, iOS
asks you to unlock, and the message is sent without opening the app. If it does not leave, a notification says so and the text
is kept in the conversation's field. After an uncertain send nothing can be resent with one gesture: check the conversation.
The button is absent when Merja is not sure which session is concerned.

## Apple Watch

The watch app needs watchOS 26. It goes through the iPhone: it never reaches the server and receives neither a token nor an
address.

- It shows up to six running conversations, those waiting first, and the last reply.
- Tap *Talk* and dictate. The message leaves after three seconds, time enough to cancel. With VoiceOver, nothing is
  sent without a gesture.
- It answers questions, and allows or refuses when the rules of the request permit. Otherwise it sends you to the iPhone.
  With *Face ID before allowing*, approval happens on the iPhone.
- iPhone out of reach: the message waits and leaves later. You can cancel it as long as it has not left.
- A message is sent only once. If the server never answers, it shows *Delivery uncertain* and does not resend
  it by itself.

Tried through screenshots in a simulator, with made-up data. On a real watch, all of it is still to be proven.

## CarPlay

Prepared but **inactive**: Apple must grant the entitlement first. The car would list the running conversations; tapping one
opens a [hands-free](#hands-free-and-siri) conversation. Nothing can be approved in the car, and with Merja's Face ID lock on
nothing is available. Switching to another CarPlay app suspends the conversation; microphone permission is granted on the
iPhone. None of these screens has ever run: not yet proven.

Once the entitlement is granted:

1. On the developer portal, turn on the CarPlay capability for voice-based conversational apps on the app's identifier, then
   regenerate the profiles.
2. Set `MERJA_CARPLAY = 1` in `apps/ios/Config/Merja.xcconfig`. If `Local.xcconfig` forces `MERJA_APP_ENTITLEMENTS`, remove
   that line.
3. Build with Xcode 26.4 or later.

## Pushes from the server

Notifying an iPhone whose app is closed goes through Apple, which only accepts a message signed by the app's publisher. There is
nothing to set up: allow notifications, and your server goes through the **Merja relay**, which signs for it. Agent with
`push.relay`; update an older one. *Settings → Server pushes* sends a test notification.

- **What your server encrypts** (AES-256-GCM), with a key only this iPhone and your server know: the server's name, the sessions'
  names, the command to allow. Neither the relay nor Apple can read it.
- **What the relay and Apple see**: a generic text, "An agent needs an answer", the kind of event, the
  sound, technical identifiers, the time and the size of the message. The relay also sees your server's IP address.
- **What the relay keeps**: nothing. It has no database and no log, and refuses any message that would carry readable text.
- **Who can use it**: the Merja app on a real iPhone. It proves this once with Apple (App Attest), receives a permit and hands it to
  your servers.
- Through the relay, the progress of a task reaches the island at most once a minute. A question, an end or a limit leaves at once.

### With your own key

The relay does not recognise an app you signed yourself: empty `MERJA_RELAY` in `Config/Local.xcconfig`, and your server will write to
Apple itself.

1. On developer.apple.com, *Certificates, Identifiers & Profiles → Keys*, create a key with *Apple Push
   Notifications service (APNs)*. The `AuthKey_….p8` file can only be downloaded once.
2. Put it in Files on the iPhone, then *Settings → Server pushes*: choose it, fill in *Key ID* and *Team ID*.
3. Send a test notification.

The `.p8` key stays on the server, in a file only your user can read, and never comes back out. It allows sending notifications to
**all** the apps of your developer account: keep it on a server you trust, and revoke it at Apple if in doubt. A server that has a key
never uses the relay.

A request settled in under three seconds notifies no one. A task under twenty seconds starts no activity.

## Build

You need a Mac with Xcode 26.4 or later, even with CarPlay inactive (check the version set in Xcode Cloud), and Xcode 27 for an iPhone running iOS 27. The app was compiled with
Xcode 26.6, and archived with Xcode 27.3. `apps/ios/Merja.xcodeproj` opens as is.

For a real iPhone, create `apps/ios/Config/Local.xcconfig`, ignored by Git:

```
DEVELOPMENT_TEAM = your Team ID
MERJA_BUNDLE_ID = your.identifier
```

The identifier and the app group `group.<identifier>` must exist in your account. Xcode creates them on the first
run with automatic signing. On the first build, Xcode asks you to trust the `SwiftTermBuildInfoPlugin` plugin: accept, it
writes the version of the terminal. Publishing: [publishing.md](publishing.md#iphone-app).

### With Xcode Cloud

Apple's developer membership includes 25 compute hours per month. The app arrives through TestFlight, without a cable. You
need an active membership and admin rights on the GitHub repository.

1. In Xcode, clone the repository and pick your branch: a ZIP folder will not do, Xcode Cloud reads the address of the
   repository from Git. Run the app once on the iPhone first, which creates the identifiers and the app group.
2. In *Signing & Capabilities*, target *Merja*, write the identifier in full: Xcode does not always read it from an
   `.xcconfig` file.
3. *Report navigator → Cloud → Get Started*: choose *Merja*, then *Edit Workflow*. In *Branch Changes*, replace the default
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

`ci_scripts/ci_post_clone.sh` gives the project your team and the identifier of your app record, and trusts SwiftTerm's plugin. Package versions are pinned in
`Package.resolved`: keep this file in Git, Xcode Cloud stops without it.

### With a free Apple account, or one not approved yet

Apple does not open its pushes to free accounts: Xcode would refuse to sign the app as is. Write this in
`Local.xcconfig` instead:

```
MERJA_BUNDLE_ID = your.identifier.trial
MERJA_APP_ENTITLEMENTS = Config/Extension.entitlements
```

1. In Xcode, *Settings → Accounts*: add your Apple account.
2. *Merja* project, *Signing & Capabilities* tab: choose your team for *Merja*, *MerjaIsland*,
   *MerjaNotice* and *MerjaWatch*.
3. Plug in the iPhone, turn on *Settings → Privacy & Security → Developer Mode*, then run the app.
4. On the first launch, trust your account in *Settings → General → VPN & Device Management*.

The app expires after seven days: run it again from Xcode. The island and notifications only live while the app is open.
The trial identifier keeps the real one free for the paid account. Once that account is approved, remove both lines,
choose the new team and link the server again.

```bash
apps/ios/scripts/test-kit.sh              # Swift core, on Linux (Docker)
apps/ios/scripts/test-ssh.sh              # server setup: real sshd, published agent (Docker, network)
node apps/ios/scripts/types.mjs           # models, after an API change; --check verifies
apps/ios/scripts/record.py                # demo answers, against the real agent
bash apps/ios/scripts/build.sh simulateur # on a Mac
bash apps/ios/scripts/try.sh light        # tests and screenshots in a simulator
bash apps/ios/scripts/build.sh montre     # watch app; try.sh montre takes the screenshots
```

Without a Mac, push a `ci/ios…` branch: `ios.yml` builds, tries in light and dark, and keeps the screenshots for
five days. On a private repository, one Mac minute at GitHub counts ten times as much as one Linux minute: a line
`Essais : test4Ile` in the commit message only runs that test.

The app is built once, then eight groups of tests share it. These Macs only have three cores and a simulator keeps them all
busy: `try.sh` multiplies the waits by four there and reports every step slower than expected (`LENT`). A tap the simulator lost (`APPUI PERDU`) and a test stopped by a simulator
breakdown (`REJOUÉ`) run once more; a test that fails on what the app shows never does. Before running a
failed test again, read its logs: `blocages-*.log` gives the app's stack each time its screen froze for more than a second
and a half, `charge-*.log` what kept the Mac busy.

## Troubleshoot

| What the app says | What to do |
|---|---|
| The server isn’t responding | open Tailscale on the iPhone and check that it is connected |
| Just after installing, tapping *Allow* in the island does nothing | wait a few seconds and tap again: iOS has not registered the app's buttons yet (seen in a simulator). Nothing gets approved by mistake |
| The server’s identity has changed | expected after reinstalling the agent: remove the server and connect it again. Otherwise, do not go on |
| This iPhone is no longer authorized | access was revoked: connect again |
| Pushes stay "Pending" | allow notifications; an app installed by Xcode and a TestFlight app do not use the same Apple service, Merja detects it when registering |

## Not proven yet

- Setting up a server without a computer: tried on a real iPhone and a real VPS, with the search on Wi-Fi and on Tailscale.
  Still to prove: the full list by key, Tailscale SSH, an ARM server and a server that cannot reach GitHub.
- Finding the server on a real iPhone: the agent was tried with a fake phone at a real Tailscale address, the app in a
  simulator.
- Announcing a new version, which opens TestFlight: the window was tried in a simulator, without TestFlight.
- Resuming when moving from Wi-Fi to mobile data.
- Real pushes through Apple: island with the app closed, notifications, restart before eight hours.
- Haptics, gestures and smoothness under a real finger.
- Keychain shared between the app and its extensions, which requires a signed app, and the fallback copy of the key.
- Notification modes: background wake, notification written by the app, icon shortcuts, Control Center button, permission
  request on first launch.
- Sounds: playback, volume, the silent switch, mixing with music, silence during dictation or hands-free, and the sound of a
  notification sent by Apple or written by the app.
- Duplicate or swiped-away activities, on a real iPhone.
- An app in development opened on a real iPhone, on mobile data, with a heavy project. In the simulator, the page goes
  through a fake agent.
- Dictation: the microphone, the iPhone's own recognition and a real service. The simulator plays a sample dictation.
- Installing with a free Apple account.
- Hands-free: in a car, with Bluetooth, an incoming call, the proximity sensor and coming back after locking.
- Siri commands, with the iPhone locked.
- Daily summary, daily reminder, scheduled tasks, saved requests, search, rewind and issues on a real iPhone, with real
  agents.
- Annotation: drawing with a finger then zooming with no stray stroke, sending after a zoom, real dictation, VoiceOver.
- "Continue" from a real notification, on the iPhone and on the watch.
- CarPlay: everything, for lack of Apple's entitlement and of a car.
- Picking an account, managing accounts, attached files and the conversation of an agent started by hand, on a real iPhone.
