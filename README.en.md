# Relay

Relay is a Mac app that runs Claude Code, Codex and other AI tools on your own server: close the Mac and the work goes on

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/images/chat-dark.webp">
  <img src="docs/images/chat-light.webp" alt="A conversation in Relay, showing the agent's steps and changed files">
</picture>

[Français](README.md)

"Relay" is a working name. The app's interface is in French only.

## What it changes

Your sessions run on the server. A dropped network or a sleeping Mac does not stop them, and you find the screen where it now is. Restarting the server stops the programs: Relay can then reopen a Claude Code or Codex conversation.

### Chat or terminal, on the same session

With Claude Code and Codex, you switch between the two at any time. The chat unfolds steps and changed files, and there you answer questions, approvals and the check on a new folder.

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/images/terminal-dark.webp">
  <img src="docs/images/terminal-light.webp" alt="The same session shown in a terminal">
</picture>

### Follow the agents at a glance

Subagents show under their session, and a drawing shows the Git branches moving forward and joining. In the Mac's menu bar, Relay's icon tells whether an agent is working, waiting for your answer or done, even with the window closed. A click opens [a panel](docs/en/app.md#the-panel) to answer, write or start a request without leaving the app you are in.

When an app runs in development, a button with its port opens it in your browser, for each project and each working copy. It goes through SSH, exposing nothing to the Internet.

### Put several agents to work

Each agent can have its own copy of the project, on its own branch. An agent can also lead others: it shares out the work, reviews it and brings the branches together. A request can wait its turn, be dictated or carry images. Before anything is committed, you review each changed file, ask for a fix or make the commit yourself. [How it works](docs/en/app.md#work-in-a-copy-or-as-a-team).

### Hand over work and take it back

On the Mac and the iPhone, a [scheduled task](docs/en/app.md#scheduled-tasks) leaves at its set time and a GitHub issue [can be handed to an agent](docs/en/app.md#issues). Search [finds a conversation](docs/en/app.md#find-a-conversation), the [daily summary](docs/en/app.md#daily-summary) says what was done and the sentences you keep typing [can be saved](docs/en/app.md#reuse-a-request). A change you do not want [can be undone in the files](docs/en/app.md#rewind). These features were tried with simulated tools, not yet with real agents.

### Answer from the iPhone

The iPhone app shows who is working and what is waiting. A permission is given with a slide, or from the Dynamic Island without opening the app. A [hands-free conversation and two Siri commands](docs/en/iphone.md#hands-free-and-siri) were tried in a simulator only. An [Apple Watch app](docs/en/iphone.md#apple-watch) lets you talk to an agent from your wrist, and a screenshot of the site can be [annotated with a finger](docs/en/iphone.md#annotate-a-screenshot) before it is sent; both remain to be proven on real devices. You also find the conversation, the terminal, projects, pull requests and usage. It is in internal testing through TestFlight, not open to the public yet: you can build it yourself with Xcode, or ask to join the beta in an [issue](../../issues), without writing your email address there. [What it does and what remains to be proven](docs/en/iphone.md).

### Know where an outage comes from

When Claude Code or Codex stops answering, Relay tells you whether the vendor has announced an incident. It reads the official status pages of the tools you installed and warns you in the session concerned. [Vendors followed](docs/en/app.md#status-of-the-services).

### Review and merge as a team

The GitHub pull requests of all your projects are on one screen, those waiting for your review first. Relay shows the checks, the reviews and the changed files. You give your opinion, you merge, or you first ask Claude Code or Codex for a review. [How it works](docs/en/app.md#pull-requests).

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/images/pulls-dark.webp">
  <img src="docs/images/pulls-light.webp" alt="A pull request in Relay: checks, expected review and changed files">
</picture>

### Protect the server

Right after the installation, Relay shows what already protects your server and offers the rest: keys only, firewall, bans for addresses that insist, security updates. It then checks that it can still connect. If not, the server goes back to its previous settings by itself. On Debian and Ubuntu, [with an administrator account](docs/en/app.md#protect-the-server).

### See what you use

Usage is broken down by account, session and project. Relay also points out costly settings and habits.

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/images/consommation-dark.webp">
  <img src="docs/images/consommation-light.webp" alt="Usage screen with the token breakdown">
</picture>

### Move from one account to another

With several Claude Code or Codex accounts, each session shows its own and what is left on it. When you open a session, Relay recommends the account to use, for example the one whose limit renews soon. When one reaches its limit, you continue the same conversation with another. [What to know first](docs/en/app.md#several-accounts).

### Skills, MCP servers and accounts

You install skills after reviewing them. You see whether your MCP servers respond, and Relay warns you when the Claude Code sign-in is about to end.

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/images/skills-dark.webp">
  <img src="docs/images/skills-light.webp" alt="Skills screen with suggested skills and GitHub banks">
</picture>

### Other AI tools

Tools from other vendors are installed from the settings and open in a terminal. Chat and usage are only for Claude Code and Codex.

- With their vendor's account: Antigravity, Gemini CLI, Mistral Vibe, Kimi Code, MiniMax Code, Qwen Code, Grok Build, GitHub Copilot, Kiro, Junie, Devin, Amp, Droid and Auggie
- With the model of your choice: OpenCode, Goose, Cline, Kilo Code, Crush and Pi

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/images/outils-dark.webp">
  <img src="docs/images/outils-light.webp" alt="AI tool settings, with installed tools and those you can add">
</picture>

## Download and install

You need:

- a Mac running macOS 13 or later, Apple Silicon or Intel
- a Linux x86_64 or ARM64 server reachable over SSH

The ARM64 agents are built but have never been run.

Get the `.dmg` file from the repository's [Releases](../../releases) tab. You can also [build the app](#build-it-yourself).

### First launch

The app has no Apple certificate, so macOS blocks its first launch.

1. Open the `.dmg` and drag Relay into Applications
2. Open Relay once, then close the blocking message
3. In System Settings, open "Privacy & Security"
4. At the bottom of the page, click "Open Anyway" and confirm

These are the standard macOS steps. We have not checked them with a Relay `.dmg` yet. macOS may also ask for Keychain access again after an update.

At first launch the app guides you: [set up a server](docs/en/app.md#set-up-a-server).

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/images/accueil-dark.webp">
  <img src="docs/images/accueil-light.webp" alt="Relay setup screen asking where your projects will live">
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
  Mac["Relay app on the Mac"] -- "Tailscale or SSH tunnel" --> Agent["Relay agent on the server"]
  Agent --> Tmux["tmux"]
  Tmux --> Tools["Claude Code, Codex, other tools"]
```

The SSH key and the agent token are stored in the Mac's Keychain. The server password is only used to add the key and is never saved. The agent runs without root and only listens locally and on Tailscale. The app requires the agent's certificate, whose fingerprint it received over SSH at install time. A valid token gives a terminal on the server, with your permissions.

Details: [architecture (French)](ARCHITECTURE.md) and [limits without root](ROOT-LIMITS.md#limits-without-root).

## Where the project stands

Ready to try.

Our checks run on Linux: the agent with real tmux and Git, the interface in Chromium, the layout in WebKit. On a Mac, the app was built and launched on a MacBook Air M1, through the whole setup of a new Debian 13 server.

Not checked yet:

- the rest of the app on a Mac, including the other AI tools, account alerts and MCP server status
- signing in to a real account with the other AI tools, and a full MCP server sign-in
- the app's chat against a real Claude Code or Codex, end to end
- opening a downloaded `.dmg`
- the menu bar icon on a real Mac, and its panel used by hand (its opening was observed on a GitHub Mac)
- scheduled tasks, rewind and issues with real agents and a real GitHub repository
- the hands-free conversation and the Siri commands on a real iPhone
- the watch, annotation and the new iPhone screens on real devices; CarPlay, prepared but inactive
- the outage notice during a real incident: it is tested with a past incident, replayed
- the agent on an ARM64 machine

## Develop

```bash
. scripts/env.sh
cargo fmt --check && cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
cargo build -p relay-agent -p relay-client --bins --example bridge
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

Relay is free software, under the [Apache License 2.0](LICENSE). The components it includes keep their own: [list and texts](THIRD-PARTY-LICENSES.txt).

Tool logos belong to their vendors. Their origin is noted [next to the files](apps/desktop/src/features/tools/logos/LISEZMOI.md).
