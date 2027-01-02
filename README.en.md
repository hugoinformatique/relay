<img src="docs/images/logo.svg" width="96" height="96" alt="">

# Merja

Merja is a Mac and Windows app that runs Claude Code, Codex and other AI tools on your own server: close the computer and the work goes on

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/images/en/chat-dark.webp">
  <img src="docs/images/en/chat-light.webp" alt="A conversation in Merja, showing the agent's steps and changed files">
</picture>

[Français](README.md)

The app speaks English, French and Arabic and opens in the system's language. Change it in Settings, Language (Mac and Windows), or in the iOS settings for Merja (iPhone). English and Arabic are recent: tried in an iPhone simulator and on Linux, not on a real device yet. [Languages](docs/en/languages.md).

## What it changes

Your sessions run on the server. A dropped network or a sleeping Mac does not stop them, and you find the screen where it now is. Restarting the server stops the programs: Merja can then reopen a Claude Code or Codex conversation.

### Chat or terminal, on the same session

With Claude Code, Codex, Mistral Vibe and Gemini CLI, you switch between the two at any time, even for an agent started by hand in a terminal. The chat unfolds steps and changed files, and there you answer questions, approvals and the check on a new folder.

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/images/en/terminal-dark.webp">
  <img src="docs/images/en/terminal-light.webp" alt="The same session shown in a terminal">
</picture>

### Follow the agents at a glance

Subagents show under their session, and a drawing shows the Git branches moving forward and joining. In the Mac's menu bar, Merja's icon tells whether an agent is working, waiting for your answer or done, even with the window closed. A click opens [a panel](docs/en/app.md#the-panel) to answer, write or start a request without leaving the app you are in.

When an app runs in development, a button with its port opens it in your browser, for each project and each working copy. It goes through SSH, exposing nothing to the Internet.

### Put several agents to work

Each agent can have its own copy of the project, on its own branch. An agent can also lead others: it shares out the work, reviews it and brings the branches together. A request can wait its turn, be dictated or carry images. Before anything is committed, you review each changed file, ask for a fix or make the commit yourself. [How it works](docs/en/app.md#work-in-a-copy-or-as-a-team).

### Hand over work and take it back

On the Mac and the iPhone, a [scheduled task](docs/en/app.md#scheduled-tasks) leaves at its set time and a GitHub issue [can be handed to an agent](docs/en/app.md#issues). Search [finds a conversation](docs/en/app.md#find-a-conversation), the [daily summary](docs/en/app.md#daily-summary) says what was done and the sentences you keep typing [can be saved](docs/en/app.md#reuse-a-request). A change you do not want [can be undone in the files](docs/en/app.md#rewind). These features were tried with simulated tools, not yet with real agents.

### Answer from the iPhone

The iPhone app shows who is working and what is waiting. A permission is given with a slide, or from the Dynamic Island without opening the app. A [hands-free conversation and two Siri commands](docs/en/iphone.md#hands-free-and-siri) were tried in a simulator only. An [Apple Watch app](docs/en/iphone.md#apple-watch) lets you talk to an agent from your wrist, and a screenshot of the site can be [annotated with a finger](docs/en/iphone.md#annotate-a-screenshot) before it is sent; both remain to be proven on real devices. You also find the conversation, the terminal, projects, pull requests and usage. It is in internal testing through TestFlight, not open to the public yet: you can build it yourself with Xcode, or ask to join the beta in an [issue](../../issues), without writing your email address there. [What it does and what remains to be proven](docs/en/iphone.md).

### Know where an outage comes from

When Claude Code or Codex stops answering, Merja tells you whether the vendor has announced an incident. It reads the official status pages of the tools you installed and warns you in the session concerned. [Vendors followed](docs/en/app.md#status-of-the-services).

### Review and merge as a team

The GitHub pull requests of all your projects are on one screen, those waiting for your review first. Merja shows the checks, the reviews and the changed files. You give your opinion, you merge, or you first ask Claude Code or Codex for a review. [How it works](docs/en/app.md#pull-requests).

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/images/en/pulls-dark.webp">
  <img src="docs/images/en/pulls-light.webp" alt="A pull request in Merja: checks, expected review and changed files">
</picture>

### Protect the server

Right after the installation, Merja shows what already protects your server and offers the rest: keys only, firewall, bans for addresses that insist, security updates. It then checks that it can still connect. If not, the server goes back to its previous settings by itself. On Debian and Ubuntu, [with an administrator account](docs/en/app.md#protect-the-server).

### See what you use

Usage is broken down by account, session and project. Merja also points out costly settings and habits.

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/images/en/consommation-dark.webp">
  <img src="docs/images/en/consommation-light.webp" alt="Usage screen with the token breakdown">
</picture>

### Move from one account to another

With several Claude Code or Codex accounts, each session shows its own and what is left on it. When you open a session, Merja recommends the account to use, for example the one whose limit renews soon. When one reaches its limit, you continue the same conversation with another. [What to know first](docs/en/app.md#several-accounts).

### Skills, MCP servers and accounts

You install skills after reviewing them. You see whether your MCP servers respond, and Merja warns you when the Claude Code sign-in is about to end.

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/images/en/skills-dark.webp">
  <img src="docs/images/en/skills-light.webp" alt="Skills screen with suggested skills and GitHub banks">
</picture>

### Other AI tools

Tools from other vendors are installed from the settings and open in a terminal. Mistral Vibe and Gemini CLI also have the chat. Usage is only for Claude Code and Codex.

- With their vendor's account: Antigravity, Gemini CLI, Mistral Vibe, Kimi Code, MiniMax Code, Qwen Code, Grok Build, GitHub Copilot, Kiro, Junie, Devin, Amp, Droid and Auggie
- With the model of your choice: OpenCode, Goose, Cline, Kilo Code, Crush and Pi

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/images/en/outils-dark.webp">
  <img src="docs/images/en/outils-light.webp" alt="AI tool settings, with installed tools and those you can add">
</picture>

## Download and install

You need:

- a Mac running macOS 13 or later, Apple Silicon or Intel, or a PC running 64-bit Windows 10 or 11
- a Linux x86_64 or ARM64 server reachable over SSH

Without a computer, the iPhone app [sets up the server by itself](docs/en/iphone.md#setting-up-a-server-without-a-computer), with Tailscale. It is still in internal testing.

The ARM64 agents are built but have never been run.

Get the app from the repository's [Releases](../../releases) tab: the `.dmg` file for a Mac, the `-setup.exe` file for Windows. You can also [build the app](#build-it-yourself).

### First launch on a Mac

The app has no Apple certificate, so macOS blocks its first launch.

1. Open the `.dmg` and drag Merja into Applications
2. Open Merja once, then close the blocking message
3. In System Settings, open "Privacy & Security"
4. At the bottom of the page, click "Open Anyway" and confirm

These are the standard macOS steps. We have not checked them with a Merja `.dmg` yet. macOS may also ask for Keychain access again after an update.

### First launch on Windows

The app has no Microsoft certificate either. If Windows shows "Windows protected your PC", click "More info", then "Run anyway". The installer does not ask for administrator rights. [What changes on Windows](docs/en/windows.md).

### Then

At first launch the app guides you: [set up a server](docs/en/app.md#set-up-a-server).

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/images/en/accueil-dark.webp">
  <img src="docs/images/en/accueil-light.webp" alt="Merja setup screen asking where your projects will live">
</picture>

### Build it yourself

Both agents are built on Linux x86_64, the app on a Mac with Node.js 22 and Rust.

```bash
scripts/toolchain.sh        # on Linux
scripts/build-agent.sh      # on Linux, produces dist/agent/
./scripts/build-mac.sh      # on the Mac, with dist/agent/ copied over
```

Details: [build the app](docs/en/app.md#build-on-a-mac) and [the agent](docs/en/agent.md#build).

## How it works

```mermaid
flowchart LR
  Mac["Merja app on the Mac"] -- "Tailscale or SSH tunnel" --> Agent["Merja agent on the server"]
  Agent --> Tmux["tmux"]
  Tmux --> Tools["Claude Code, Codex, other tools"]
```

The SSH key and the agent token are stored in the Mac's Keychain. The server password is only used to add the key and is never saved. The agent runs without root and only listens locally and on Tailscale. The app requires the agent's certificate, whose fingerprint it received over SSH at install time. A valid token gives a terminal on the server, with your permissions.

Details: [architecture (French)](ARCHITECTURE.md) and [limits without root](ROOT-LIMITS.md#limits-without-root).

## Where the project stands

Ready to try.

Our checks run on Linux: the agent with real tmux and Git, the interface in Chromium, the layout in WebKit. On a Mac, the app was built and launched on a MacBook Air M1, through the whole setup of a new Debian 13 server. On Windows, a script installs the app on GitHub machines and uses it against a real Ubuntu: setup, chat, terminal, lost connection, dictation and update.

Not checked yet:

- the rest of the app on a Mac, including the other AI tools, account alerts and MCP server status
- signing in to a real account with the other AI tools, and a full MCP server sign-in
- the app's chat against a real Claude Code or Codex, end to end
- the app used by hand on a Windows PC ([details](docs/en/windows.md#not-verified-yet))
- opening a downloaded `.dmg`
- the menu bar icon on a real Mac, and its panel used by hand (its opening was observed on a GitHub Mac)
- scheduled tasks, rewind and issues with real agents and a real GitHub repository
- the hands-free conversation in a car, and Siri with the iPhone locked
- annotation and the new iPhone screens on real devices; CarPlay, prepared but inactive
- the outage notice during a real incident: it is tested with a past incident, replayed
- the agent on an ARM64 machine

## Develop

```bash
. scripts/env.sh
cargo fmt --check && cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
cargo build -p merja-agent -p merja-client --bins --example bridge
cd apps/desktop && npm ci
npm run typecheck && npm run lint && npm test
npm run test:app
```

To open the interface against a simulated server, see [develop](docs/en/app.md#develop).

## Documentation

- [Index](docs/en/README.md)
- [The app](docs/en/app.md)
- [The iPhone app](docs/en/iphone.md)
- [The agent](docs/en/agent.md)
- [Publish a version](docs/en/publishing.md)
- [Architecture (French)](ARCHITECTURE.md)
- [Plan (French)](PLAN.md)
- [Limits without root](ROOT-LIMITS.md#limits-without-root)
- [Changelog](CHANGELOG.md)
- [Contributing](CONTRIBUTING.md#contributing)
- [Report a vulnerability](SECURITY.md#security)

## Licence

Merja is free software, under the [Apache License 2.0](LICENSE). The components it includes keep their own: [list and texts](THIRD-PARTY-LICENSES.txt).

Tool logos belong to their vendors. Their origin is noted [next to the files](apps/desktop/src/features/tools/logos/LISEZMOI.md).
