# The Mac app

[Français](../fr/app.md) · [Index](README.md) · [The agent](agent.md) · [Architecture (French)](../../ARCHITECTURE.md)

**Good to know:** the app is written and tested on Linux, with the real agent and the interface in
Chromium. It was built and launched on a MacBook Air M1 on 2026-12-23, through the whole setup of a new
Debian 13 server. The rest has not been tried on a Mac yet. Its interface is in French only.

The interface is made of glass: the system's own on macOS 26 and later (Liquid Glass), a translucent
window before that. It turns opaque when "Reduce transparency" or "Increase contrast" is on.

## Build on a Mac

macOS 13 or later. The script checks everything else and prints the install command for what is missing:
Apple tools (`xcode-select --install`), Rust, Node.js 22.

```bash
./scripts/build-mac.sh --check   # check only
./scripts/build-mac.sh           # build, then show Relay.app in Finder
```

Both Linux agents must be in `dist/agent/`. They are built on Linux with `scripts/build-agent.sh` and are
not in Git: copy the project folder with them.

Without an Apple certificate, the app opens on the Mac that built it. After a new build, macOS may ask
for Keychain access again.

## Set up a server

The first question is "Où vivront vos projets ?" (where will your projects live).

- **Sur un VPS** (on a VPS): you already have one, the app asks for its address.
- **Sur une machine à moi** (on a machine of mine): the app asks where it is and whether Tailscale is
  installed, then gives the commands to paste there. It must run Linux. A Mac cannot be a server yet.
- **Je ne sais pas** (I don't know): see [Choose a VPS](#choose-a-vps).

Then:

1. **Connection**: address and user. Pasting the provider's `ssh` command works too. The password is used once,
   to add an SSH key that belongs to Relay.
2. **Network**: Tailscale when both sides have it, otherwise an SSH tunnel.
3. **Agent**: every command is shown before you agree. If a setting or a program is missing from the
   server, the app shows the `sudo` command to run and opens a terminal for it.
4. **Security**: the app shows what already protects the server and offers to set up the rest. See
   [Protect the server](#protect-the-server). Optional.
5. **AI tools**: Claude Code and Codex, installed and signed in from a real terminal. Optional.
6. **Check**: a session is created, cut, then resumed.

Closing the app midway loses nothing, it resumes at the right step.

### Add more servers

The server's name, at the top of the sidebar, opens the list of your servers. "Ajouter un serveur" (add a server) starts
the same setup; "Revenir à…" (back to…) leaves it, and the list keeps the setup you started. ⌘K can also switch servers.

- The app stays connected to all your servers. A number next to the name counts the sessions waiting for you elsewhere.
- Notifications and the [menu bar](#in-the-menu-bar) cover every server. A click on a notification opens the session, on
  the right one.
- Each server keeps its own tabs, settings, accounts and skills.

### Choose a VPS

A few words about your projects, how many there are and what they need give a memory size. The description
is read on the Mac, by looking for words: it is not sent anywhere. The size is an estimate by Relay, based
on two official figures: at least 4 GB for Claude Code, 8 GB recommended for Codex.

The app then shows real offers.

- **Stock**: read live from OVHcloud and Scaleway, the only compared providers that publish it without an
  account. For the others, the app says "Stock à vérifier sur le site" (check stock on the site).
- **Price**: VAT included, read live from OVHcloud. Elsewhere it is a dated reading; after 90 days, the
  app no longer shows it.
- **Order**: cheapest first, without promotions, sold-out offers last. A paid link would be marked and
  would not change the order. There is none today.

## Protect the server

During the setup, then at any time in **Réglages** (settings), **Protection du serveur**. Four settings, each with its
own checkbox:

| Setting | What changes |
|---|---|
| Connexion par clé seulement (keys only) | SSH refuses passwords, including for the other accounts of the server |
| Pare-feu (firewall) | `ufw` closes every port, except SSH and the ones you tick |
| Bannissement automatique (automatic bans) | `fail2ban` blocks an address that tries 5 wrong names or passwords in 10 minutes: for one hour, then longer and longer |
| Mises à jour de sécurité (security updates) | `unattended-upgrades` installs them every day, without restarting the server |

**Protéger le serveur** opens a terminal. You type your server password there, and Relay does not save it. The script
can be read beforehand, under **Lire le script avant de le lancer**.

**These settings cannot lock you out.** Once they are in place, Relay opens a new SSH connection. If it does not
succeed within three minutes, if you close the terminal or if the server restarts meanwhile, it goes back to its
previous settings by itself.

Good to know:

- **Keep a second way in.** Without a password, the key of this Mac becomes the only entrance. If the Mac is lost,
  what remains is another key you have added, or your provider's console.
- **Docker bypasses the firewall.** A port published by a container stays visible to everyone. Publish it on
  `127.0.0.1` to keep it private: `127.0.0.1:5432:5432`.
- **What exists is respected.** A firewall or a ban tool that is already set up is left as it is.
- **With Tailscale SSH**, the app does not offer keys only: it could not check that the key still works without
  Tailscale.
- **Your apps in development still open from Relay**, even when the firewall closes their port: they go through the
  SSH connection.
- **Your provider's firewall** is set on their side. Relay does not see it.
- These settings apply to Debian and Ubuntu, with an administrator account. Elsewhere, the app only shows the state
  of the server.

To open a port later, or to go back, on the server:

```bash
sudo ufw allow 8080/tcp                      # open a port
sudo fail2ban-client unban 203.0.113.7       # lift a ban
sudo ufw disable                             # stop the firewall
sudo rm /etc/fail2ban/jail.d/relay.local && sudo systemctl restart fail2ban
sudo rm /etc/ssh/sshd_config.d/00-relay.conf && sudo systemctl reload ssh
sudo rm /etc/apt/apt.conf.d/60relay-upgrades
```

## Chat or terminal

A Claude Code or Codex session has two views, picked at launch and switched at any time with ⌘J. It is the
same session: what is sent from one side shows on the other.

- **Terminal**: the tool as is.
- **Chat**: messages, steps, changed files and subagents, all expandable. Multiple-choice questions,
  approvals and plans are answered below the conversation, with the mouse or keys 1 to 9. "/" lists the
  tool's commands, ↑ brings back messages already sent.
- **Images**: the paperclip, ⌘V or a file dropped on the conversation, ten per message at most. Relay scales them
  down to 2,000 pixels and removes their hidden details, including the location. In the terminal, ⌘V is enough. They
  are erased from the server when you end the session, after seven days at the latest.

### Dictate a message

The microphone, in the chat field or with ⌘D, writes what you say. Enter finishes, Esc gives up. The text lands in the
field, at the cursor: read it again, it is never sent on its own. Five minutes at most each time.

The first time, choose who transcribes. The setting is also in **Réglages** (settings), **Dictée** (dictation), and
applies to the iPhone too.

| Service | What it takes |
|---|---|
| OpenAI | an API key, usage is billed by OpenAI |
| Groq | an API key, usage is billed by Groq |
| Wispr Flow | an API key, granted on request; a subscription to its app does not include one |
| Mon serveur (my server) | the address of a compatible service: whisper.cpp, faster-whisper, LocalAI… |

- **The address is seen from your server.** If it transcribes itself: `http://127.0.0.1:8080`. If your Mac does, its
  Tailscale address. Without https, only your server, its local network and Tailscale are accepted.
- Relay tries the service before saving it, and sends a few words of the trade (commit, worktree, Claude Code…) so that
  they are spelled correctly. No project name is sent.
- The key stays on your server and cannot be read back. Neither the app nor the agent keeps the recording.
- If the transcription fails, "Réessayer" (retry) sends the same recording again.

macOS asks for the microphone the first time. With an app that Apple has not signed, it may ask again after an update.

Tried with a simulated microphone and fake services; real accounts and a real Mac are still to be proven.

### Line up requests

While the agent works, ⌘Enter or the button next to "Envoyer" (send) lines your message up. Each request leaves once the
previous one is done, subagents included. Your server sends them: close the Mac, the line goes on.

The list sits above the field. For each request: edit (it comes back to the field), send now, remove. The line stops by
itself, and says why, when:

- a question or a permission is waiting for your answer;
- you stop the agent, here or in the terminal;
- the tool is closed or the session interrupted: it goes on once reopened;
- the outcome of a send is unknown: Relay never sends a request again on its own.

**When the account hits its limit**, the line waits for it to come back, then Relay sends "Continue" to resume the stopped
work, and the rest after it. Without a line, the "Reprendre à …" (resume at) button schedules it. If the time is unknown,
Relay tries again every 30 minutes. Changing account restarts the line right away.

Fifty requests at most per session. A subagent still marked as running 30 minutes after the agent's answer no longer holds
the line. Tried with a simulated tool; resuming after a real limit is still to be proven.

### Reuse a request

The bookmark next to the field opens **Demandes enregistrées** (saved requests). Type to filter, then Enter: the request is
added to your draft, nothing is sent. "Enregistrer cette demande" (save this request) keeps what you have just written.

They are stored on the server, the same on every connected Mac and iPhone. Each one applies everywhere or to one project. You edit them
in **Réglages** (Settings), where a button also turns one into a [scheduled task](#scheduled-tasks). Two hundred at most. The
[iPhone app](iphone.md#find-schedule-rewind) offers them too.

### Work in a copy, or as a team

Two agents in the same folder write to the same files. The "+" menu of a project offers "Dans une copie ou en équipe…" (in a
copy or as a team) to avoid that. It takes a Git project with at least one commit.

- **In a copy** ("Dans une copie"). The agent gets its own folder (`git worktree`) and its own branch, from the last commit.
  Give it a name, "Page de réservation" for example, and the branch is called `page-de-reservation`. The name of an existing
  branch picks it up again. Without a name, Relay chooses one.
- **As a team** ("En équipe"). The agent in charge starts others, up to six, each in its own copy. It is told when one of
  them is done, reviews its branch, asks for corrections, then brings the work together. Describe the result you want, it
  shares out the work. Its agents show under it in the sidebar: open their conversation and write to them at any time. A
  member waiting for a permission asks you. With Claude Code and Codex.

Copies live in `~/worktrees`, named after the project and the branch. Good to know:

- your changes that are not committed yet are not in there, nor are the files Git ignores: `.env`, `node_modules`. The agent
  installs the dependencies again if it needs them;
- each agent of a team uses your account, like a session you would have opened yourself.

**Remove a copy**: when ending its session, or from the project page. Relay refuses if it holds work that is not committed or
if a session is open in it. Its branch goes with it only if Relay created it and it has already been merged.

Tried with simulated tools; a team of real agents is still to be proven.

### Approve a folder

Claude Code and Codex ask once per folder whether they may work in it. The question shows in the chat, with
three answers: "Approuver ce dossier" (approve this folder), "Approuver tous les dossiers" (approve every folder) and "Ne
pas ouvrir" (do not open), which closes the tool. "Approuver tous les dossiers" applies to the next folders opened from
Relay, with both tools. You can undo it in the settings, under "Outils IA".

Files in an approved folder can run code without asking. Only turn this on if you know the projects you open.

### Follow subagents

Claude Code and Codex subagents show under their session, in the sidebar: those at work, with their duration,
and those that finished less than ten minutes ago. A click opens their conversation. Beyond six, one line
gives the number of the others.

### Questions and waiting sessions

A session waiting for an answer shows "à répondre" (to answer) in the sidebar. Some commands open a menu
of the tool's own, `/model` for example: the app then offers to switch to the terminal. A Claude Code
session opened with an earlier version of Relay can be read in the chat, but its approvals are answered in
the terminal until it is reopened.

Once Claude Code or Codex has been quit, the terminal is back to a shell and the chat can only be read: no
message is sent to it. "Rouvrir" (reopen) starts the tool again on the same conversation. If a program is
still running in that terminal, quit it first.

## See the branches

To the right of a session, and on the project page, a drawing shows the Git branches: where each one leaves,
where it joins its own again, and where the folder stands. It refreshes every five seconds.

- The large open dot is the folder's commit. Above it, dashed, the work not committed yet.
- The folder's branch and the main branch are always there, with the six most recent others. The number of
  remaining ones is given below.
- A small folder marks a branch open in another folder (`git worktree`), for example by
  a subagent.

This drawing changes nothing in the repository. Merges and branch switches are done in the terminal or by asking the
agent. Commits can also be made from Relay:

## Review and commit

Before you commit an agent's work, review it. **Relire et enregistrer** (review and commit) sits below the changes, to the
right of a session and on the project page; for a working copy, on its row.

1. Each file shows what was added and removed. Beyond 3,000 lines, read it on the server.
2. **Demander une correction** (ask for a fix) opens the conversation with the file name. Finish the sentence, then send.
3. Untick what should wait, write the message, then commit (⌘Enter).

- Only what you have read is committed. If an agent changed a file in the meantime, Relay has you read it again.
- The project's own checks (Git hooks) apply. If they refuse, their answer is shown and you can hand it to the agent.
  Nothing is half committed.
- The commit carries the name set in Git on the server. It stays there: nothing is sent to GitHub.
- This screen undoes no change: see [Rewind](#rewind). A merge in progress is finished in the terminal.

## Rewind

Before each request to Claude Code or Codex, Relay saves the state of the project files in Git. **Revenir avant cette
demande** (go back to before this request), on a chat message, or **Retour en arrière** (rewind), in the session menu, first
shows the files that will change. **Revenir à cet état** (restore this state) restores them.

- **The conversation does not rewind.** The agent remembers what it did. A message to warn it waits in the message field and
  only leaves if you send it.
- **A rewind can be undone**: "Annuler ce retour" (undo this rewind) brings the previous state back.
- The branch, the commits and the index do not change.
- Rewinding is refused while a session in the same folder is working or waiting for an answer. A command run in a plain
  terminal is not detected.
- If other sessions share the folder, the app names them: what they changed since will be undone too.

What is saved, and its limits:

- you need a Git repository with at least one commit;
- files ignored by Git, submodules and nested repositories are never touched;
- an untracked file over 20 MB is not saved. Beyond 500 MB or 20,000 untracked files, no state is saved;
- 40 states per session, for 14 days. They go away when you end the session;
- a request never waits more than 3 seconds, 1.5 seconds when typed in Claude Code. Past that, it leaves without a saved
  state;
- for a request typed in the Codex terminal, the state is taken when the turn starts, without the text;
- of a file's permissions, only the executable bit is restored;
- states are `refs/relay/points` references in the repository: an ordinary `git push` leaves them, `git push --mirror` sends
  them and `git log --all` shows them. Uninstalling the agent does not remove them.

The [iPhone app](iphone.md#find-schedule-rewind) has this screen too. Tried with simulated tools and real Git repositories; a real Mac and real agents
are not yet proven.

## Scheduled tasks

**Tâches programmées** (scheduled tasks), at the bottom of the sidebar. A task sends a request to Claude Code or Codex at a
set time: **Une fois** (once), **Certains jours** (chosen days) or **Chaque mois** (every month). The server starts it, even
with the Mac closed.

- It opens an ordinary session: **permission requests wait for your answer**.
- It works **Dans le dossier** (in the folder), or **Dans une copie** (in a copy), always the same one, with its branch.
- A shorter month runs on its last day. The time is in the time zone of the device that saved the task.
- A server that was off: more than one hour late, the run is recorded as missed. It is also missed if the previous one is
  still going.
- The last 20 runs are kept, with their state and the start of the reply.
- At the next run, the previous run's session is closed if nobody is watching it and nothing in it is working or waiting.
- **Lancer maintenant** (run now) does not change the next run. Deleting a task keeps its sessions and its copy.

Fifty tasks at most. Tried with a fake Claude Code; a real agent over several days is not yet proven.

## Find a conversation

The ⌘K palette, or ⌘⇧F, searches the server's Claude Code and Codex conversations, all accounts together, from three
characters. Case and accents are ignored. A conversation found contains all the words. Picking it shows its session, or
reopens it in its folder and with its account. The folder must still exist.

The server reads the tools' logs, and sends nothing to an AI. Only messages and replies are searched. The list stops at 30
conversations, or after 3 seconds of reading. The app then says "Les plus anciennes n'ont pas été lues" (the oldest ones
were not read).

## Daily summary

**Résumé du jour** (daily summary), at the bottom of the sidebar, shows one day in your Mac's time zone. The arrows move from
one day to another. Per project: the conversations, with the last request and the start of the reply, then the commits, 50
at most. Then come the day's scheduled tasks and the usage per account, counted in the server's time zone. These are facts
read in the logs, with no summary written by an AI. Clicking a conversation shows or reopens its session.


## Open an app in development

When an app runs on the server (`npm run dev`, for example), its line appears under its project, with its
branch and port number. One click opens it in the Mac's default browser. Each working copy (`git worktree`)
has its own. The button is also on the project page, next to a session and in the search.

- Relay links a port of this Mac to the server's, through SSH. Nothing is opened to the Internet, and no
  other device can reach it.
- The number is the same on the Mac. If it is already taken there, Relay picks another one.
- The Mac's port is released when the app stops, after an hour without a visit, or when Relay quits.
- The `{ }` icon marks an app without a home page, most often an API.

Only apps started by your user, from a project folder, are recognised. A port published by Docker belongs to
root: it does not appear. Neither does an app served over HTTPS.

## In the menu bar

Relay's icon tells what the agents are doing, even with the window closed.

| Icon | Meaning |
|---|---|
| logo | no agent at work |
| bubble with three moving dots | an agent is working |
| filled bubble with "?" | a question or an approval is waiting for your answer |
| bubble with a check mark | an agent finished since your last visit |

Closing the window does not quit Relay: ⌘Q or "Quitter Relay" (quit Relay) do. The animation stops when "Reduce motion"
is on for the Mac. The icon only follows Claude Code and Codex.

### The panel

Clicking the icon opens a panel without leaving the app you are in, full screen included. It gathers the sessions of all
servers: "À répondre" (to answer), "Au travail" (at work), "Terminé" (finished) and "Conversations récentes" (recent
conversations).

- Questions and permission requests are answered right in the list.
- A conversation opens in the panel: read, write, attach an image, dictate.
- "Nouvelle demande" (new request): a project or the home folder, Claude Code or Codex, the text, then "Envoyer" (send).
- A terminal session opens in Relay. "Ouvrir dans Relay" (open in Relay) takes the conversation and its draft there.
  Otherwise, each window keeps its own drafts.
- Keyboard: arrows between rows, ⌘N new request, ⌘D dictation, ⌘[ back, ⌘W close. Escape goes back, then closes. It does
  not stop the agent.
- A click elsewhere closes the panel. So does a second click on the icon.

Right-click or Ctrl+click on the icon: "Ouvrir Relay" (open Relay) or "Quitter Relay".

Observed on a GitHub Mac (macOS 15): the panel opens without bringing Relay to the front, including over a full screen app,
it receives Escape and closes when another app takes over. Not yet proven by hand on a Mac: clicks on the icon, typing with
accents, pasting and sending, two screens or another desktop, attaching an image, the first dictation, VoiceOver and "Ouvrir
dans Relay" with a draft.

## Other AI tools

In Settings, "Outils IA" (AI tools) also offers tools from other vendors.

- With their vendor's account: Antigravity, Gemini CLI, Mistral Vibe, Kimi Code, MiniMax Code, Qwen Code, Grok Build, GitHub Copilot, Kiro, Junie, Devin, Amp, Droid and Auggie
- With the model of your choice: OpenCode, Goose, Cline, Kilo Code, Crush and Pi

Each one is installed with its vendor's official method and opens in a terminal, where it guides you to sign in. Chat and usage are only for Claude Code and Codex. Relay reads neither their conversations nor their accounts.

Tools distributed through npm get their own Node.js, in `~/.local/share/relay-tools`. Your own Node.js does not change. This folder stays on the server if you remove Relay.

Only the installation and first screen of these tools have been tried. Signing in to a real account has not been checked yet.

## Update the tools

By hand, with "Mettre à jour" (update). If Relay sessions are using the tool, the app names them and asks first. It closes them, updates, then reopens them: Claude Code and Codex on the same conversation, other tools with a fresh launch. A reply in progress would be interrupted. No session opens on that tool while it is being updated.

Automatically, by ticking "Mettre à jour mes outils automatiquement" (update my tools automatically) in the settings. The box is unticked by default. The agent checks every 30 minutes, even when the Mac is closed. It only updates a tool when no session is using it, in Relay or elsewhere under your user. After an attempt, it waits 24 hours before trying the same one again.

Relay does not update some copies, for example an npm tool you installed yourself. Another tool with neither an update command nor an npm package is only updated by hand.

## Several accounts

If you have several Claude Code or Codex accounts, add them in Settings, "Outils IA" (AI tools), "Ajouter un compte" (add an account). Each one keeps its own sign-in, settings, skills and MCP servers. The original account is called "Principal" (main).

**Under each session**, a line shows the account in use and its limits: one bar for the 5 hours, one for the 7 days. The percentage is written from 80% up. An empty dashed bar means the tool has not given the figure yet. With a single account, only the bars are shown.

**When opening a session**, Relay preselects an account and says why:

1. the one whose limit renews soon, if at least 30% is left: that remainder would be lost. "Soon" means within the hour for the 5 hours, within about a day and a half for the 7 days;
2. otherwise the one with the most room;
3. if all are at their limit, the one that comes back first.

You can always pick another one.

**When an account reaches its limit**, a banner offers to continue with another one. The tool closes, then reopens the same conversation under the other account. The message "Continue" is ready, you send it when you want. The same switch is available at any time from the session's menu, if it is not working. Nothing switches on its own.

Before switching accounts:

- the conversation is copied into the other account's folder; the original stays in place;
- a subagent still at work is stopped, the app says so first;
- the first message may cost more, since the new account reads the whole conversation again without a cache;
- if the conversation has already gone on separately under the other account, Relay refuses rather than overwriting;
- [OpenAI's terms](https://openai.com/policies/row-terms-of-use/) forbid circumventing usage limits. [Anthropic's](https://www.anthropic.com/legal/consumer-terms) do not mention moving from one subscription to another. Check that your use is allowed.

The switch was tried with the real Claude Code and Codex against a simulated model, not yet between two real subscriptions nor on a real limit.

## Account sign-in

During the last 3 days before the expiry announced by Claude Code, a banner offers "Se reconnecter" (sign in again). You sign in from a terminal. The banner also shows when an account that sessions are using is signed out.

Codex announces no date: there is no advance warning for it.

## MCP servers

The "MCP et consignes" (MCP and instructions) screen shows the state of each server, as reported by `claude mcp list` and `codex mcp list`. A result is reused for 10 minutes. "Vérifier maintenant" (check now) runs the check again, which starts local servers.

When a server is "À reconnecter" (needs sign-in), the button opens the sign-in in a terminal. You allow access, then paste the address of the resulting page into the terminal. A full sign-in against a real service has not been checked yet.

For Codex, "Compte relié" (account linked) means an account is recorded, without trying the connection. Server addresses and arguments do not leave the agent during this check.

## Pull requests

A pull request proposes changes to a project: someone reviews them, then merges them. The "Pull requests" screen gathers those of all your projects hosted on github.com. It appears in the sidebar as soon as a project has its remote there.

Relay goes through [`gh`](https://cli.github.com), GitHub's official tool, on your server:

1. if it is missing, "Installer gh" (install gh) puts it in your home folder, without administrator rights;
2. "Se connecter à GitHub" (sign in to GitHub) opens a terminal: confirm the suggested choice with Enter, then copy the code to github.com/login/device.

`gh` keeps the access to the account. Relay reads neither that file nor the token.

For each pull request, you see what blocks it, the description, the changed files and the discussion. Then:

- **"Donner votre avis"** (give your opinion): approve, ask for a fix or comment. The review is published in your name, on the version you read. GitHub does not allow approving your own pull request.
- **"Fusionner"** (merge): offered only when GitHub accepts it and your account may do it. Relay never bypasses a rule of the repository, and GitHub refuses the merge if new commits arrived in the meantime. The proposed branch is not deleted.
- **"Faire relire par une IA"** (have an AI review it), or **"Faire corriger"** (have it fixed) when yours is blocked: a Claude Code or Codex session opens with a request already written. Nothing goes out until you send it.

Good to know:

- GitLab, Bitbucket and GitHub Enterprise repositories are not supported;
- Relay shows the 30 most recently updated pull requests per repository and the first 100 files of each, and says so when some are missing;
- commenting on a given line or opening a pull request is still done on GitHub, or by asking the agent;
- Relay does not update `gh`.

Reading was tried on public repositories. A review and a merge were only tried against a fake `gh`, not yet on a team's real repository.

### Issues

The same screen has a **Tickets** (issues) tab: the open issues of your projects, the ones assigned to you first. It needs
`gh` installed and signed in, as for pull requests.

**Confier à un agent** (hand to an agent) opens a Claude Code or Codex session in a copy of the project, on its own branch,
with the issue and your instructions. The request tells it to fix, check, then open a pull request and never merge it. This
is an instruction: Relay does not block the command. Its permission requests are still yours to answer.

- Anyone can write an issue. Relay presents it to the agent as data: the risk of hidden instructions is reduced, not removed.
  Read the issue before handing it over.
- Relay shows the 30 most recently updated issues per repository and the last 50 comments. A very long text is cut before
  being handed over.
- While its session exists, an issue cannot be handed over a second time.

Tried against a fake `gh`; a real repository is not yet proven.

## Status of the services

When a tool stops answering, the outage sometimes comes from its vendor. The "État des services" screen reads the official status pages of the tools installed on your server, and GitHub's.

- An incident at a vendor shows at the top, with its original message.
- The session on screen gets a banner if its tool is affected. "Plus tard" dismisses it until the next incident.
- "No outage announced" does not prove that all is well: a vendor sometimes takes time to publish.

| Read by Relay | Link only | No page published |
|---|---|---|
| Claude Code, Codex, Kimi Code, Mistral Vibe, Grok Build, GitHub Copilot, Devin, Amp, Droid, Kilo Code, GitHub | Gemini CLI, Antigravity, MiniMax Code, OpenCode, Cline, Kiro, Junie | Qwen Code, Auggie, Goose, Crush, Pi |

Your Mac reads these pages directly, every five minutes while Relay is on screen, every minute during an incident. Nothing about you or your projects is sent.

## Usage per project

The Usage screen splits tokens by project, from the folder each conversation ran in. Anything that ran
elsewhere is counted under "Hors projet" (outside projects). A project's page shows its own share, and
the panel to the right of a session recalls that of the last 7 days. These are tokens, not a percentage
of your limits: the tools do not give that figure per project.

## Use less

For every reply, an agent reads the whole conversation again. The cache makes that cheaper, not free. The
Usage screen shows the share read from the cache and what costs the most:

- **Settings**: cache turned off or shortened, MCP tools described in every message, automatic summary
  turned off. "Rétablir" (restore) removes that single setting from the file shown. A setting found in a
  shell file is reported, never changed.
- **Measured habits**: long conversations, resuming after a long break, model changes.
- **Instructions over 200 lines**: the app prepares a request to Claude, which you read before sending.

In a long Claude Code conversation, a pill above the message offers to start fresh or to summarise. The
thresholds (100,000 tokens per reply on average, 150,000 in one conversation) are Relay's own.

## Skills

A skill teaches an agent how to do something. The Skills screen suggests a few, opens seven banks and
accepts the address of any public GitHub repository.

Before installing, the app shows the author, the licence, the files and warnings: bundled programs,
commands run on their own, permissions granted in advance. They do not replace reading it: the agent will
follow what the skill says. A plugin disguised as a skill is refused.

The skill is copied for all your Claude Code accounts, for Codex, or both. It is updated and removed from
"Installées" (installed). Relay never touches a skill it did not install.

## Shortcuts

| Action | Mac |
|---|---|
| Go to a session, project or action | ⌘K |
| New session, new terminal | ⌘N, ⌘T |
| Close the tab (the session keeps running) | ⌘W |
| Next, previous tab | Ctrl+Tab, Ctrl+Shift+Tab |
| Tab 1 to 9 | ⌘1 to ⌘9 |
| Find in the session | ⌘F |
| Search the conversations | ⌘⇧F |
| Sidebar, project changes | ⌘B, ⌘I |
| Switch between chat and terminal | ⌘J |
| Dictate a message, finish dictating | ⌘D |
| Line the message up, commit what you have reviewed | ⌘Enter |
| Settings | ⌘, |
| New line without sending, with Claude Code or Codex | Shift+Enter |

## Appearance

Settings, "Apparence": same as the Mac ("Comme le Mac"), light ("Clair") or dark ("Sombre"). The choice
applies to the whole app, terminals and menus included, and is kept at the next launch.

## What the app keeps on the Mac

| Data | Location |
|---|---|
| Dedicated SSH key, agent token, expected server identities | macOS Keychain |
| Address, user, fingerprints | `~/Library/Application Support/fr.hugoinformatique.relay/servers.json` |
| Chosen appearance | `appearance.json`, in the same folder |
| Automatic updates | `auto-update.json`, in the same folder |
| Last new features shown | `seen-version.json`, in the same folder |
| Server password | nowhere |

"Retirer ce serveur" (remove this server), in the settings, closes open sessions, uninstalls the agent,
removes the SSH key from the server and erases this data. Your projects stay on the server.

## App and agent updates

The published app looks for a new version in the GitHub Releases, at startup and then every half hour. A small
window then offers "Mettre à jour" (update): the app installs it and restarts. "Vérifier maintenant" (check
now), in the settings, looks without waiting.

With "Installer les mises à jour automatiquement" (install updates automatically), unticked by default, the
installation happens in the background. Nothing closes: the new version opens at the next launch, or with
"Relancer maintenant" (restart now).

An app built without an update key contacts nobody and says so in its settings.

To sign and publish an update, see [publish a version](publishing.md#app-updates).

The server's agent is updated from the app and rolls back by itself on failure. Sessions stay open.

Scheduled tasks, rewind, search, the daily summary, saved requests and issues need an up-to-date agent.

### What's new

After an update, a window shows the new features, once. A first installation shows none. "Voir ce qui change" (see what
changes), on the small update window, shows them before installing. They stay in **Réglages** (Settings), **Nouveautés**
button. "Essayer" (try) leads to the matching screen, when there is one.

## Develop

The interface opens in a browser against a simulated VPS: real agent, real tmux, disposable home.

```bash
. scripts/env.sh
cargo build -p relay-agent -p relay-client --bins --example bridge
cd apps/desktop && npm ci
../../target/debug/examples/bridge --demo   # first terminal
npm run dev:bridge                          # second terminal, http://127.0.0.1:1420
npm test && npm run test:app                # unit tests, then scenarios in Chromium
```

This bridge is not part of the shipped app.

## Troubleshoot

| Symptom | What to do |
|---|---|
| "L'identité du serveur a changé" (server identity changed) | expected after reinstalling the server: remove it, then add it again. Otherwise, do not go on |
| "Hors ligne" (offline) while the server responds | [troubleshoot the agent](agent.md#troubleshooting) |
| The server stops answering after several login attempts | the address may be banned: wait one hour, use another Internet connection, or lift the ban from the provider's console |
| A site or a service stops answering after the protection | [open its port](#protect-the-server) in the firewall |
| Tunnel refused | the server forbids `AllowTcpForwarding`: use Tailscale. Opening an app in development needs this tunnel, even with Tailscale |
| An app in development does not appear | start it from the project folder, not through Docker, and check that it answers over HTTP on the server |
| App log | run `Relay.app/Contents/MacOS/relay-desktop` in a terminal, with `RELAY_LOG=debug` |
