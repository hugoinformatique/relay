import { on } from "../platform";
import { away, Here, here, vault } from "./computer";

import { assistants } from "./assistants";
import { chat } from "./chat";
import { config } from "./config";
import { effort, effortFailures } from "./effort";
import { format } from "./format";
import { library } from "./library";
import { news } from "./news";
import { panel } from "./panel";
import { plural } from "./plural";
import { prompts } from "./prompts";
import { routines } from "./routines";
import { today } from "./today";
import { review } from "./review";
import { security } from "./security";
import { pulls } from "./pulls";
import { services } from "./services";
import { shell } from "./shell";
import { usage } from "./usage";
import { voice } from "./voice";
import { weight, weightFailures } from "./weight";
import { issueFailures, issues } from "./issues";
import { pointFailures, points } from "./points";
import { search, searchFailures } from "./search";

const failures: Record<string, { what: string; fix: string }> = {
  unreachable: {
    what: "The server isn’t responding",
    fix: "Check the address, the port and your internet connection, then try again.",
  },
  connection_refused: {
    what: "The server is refusing the connection",
    fix: "No SSH service is listening on this port. Check the port, and that SSH is turned on for this machine.",
  },
  unknown_host: {
    what: "This address can’t be found",
    fix: "Check the address, or use the machine’s IP address.",
  },
  ssh_failed: {
    what: "The SSH connection failed",
    fix: "Check that the address and port belong to an SSH server.",
  },
  ssh_interrupted: {
    what: "The SSH connection dropped",
    fix: "Check your internet connection, then try again.",
  },
  host_key_changed: {
    what: "The server’s identity has changed",
    fix: "If it has just been reinstalled, remove it from Merja, then add it again. If not, don’t continue: someone could be impersonating it.",
  },
  password_refused: {
    what: "Username or password refused",
    fix: "Check the user and password, then try again.",
  },
  password_disabled: {
    what: "This server doesn’t accept passwords",
    fix: "Connect with an SSH key.",
  },
  second_factor: {
    what: "This server asks for a second code",
    fix: "Merja can’t handle that yet. Connect with an SSH key.",
  },
  key_refused: {
    what: "The server is refusing this SSH key",
    fix: "Choose another key, or connect with a password if the server accepts it.",
  },
  key_unreadable: {
    what: "This file isn’t a readable SSH private key",
    fix: "Choose the file without the “.pub” extension, for example “id_ed25519”.",
  },
  key_passphrase_needed: { what: "This key is protected", fix: "Enter its passphrase." },
  key_passphrase_wrong: {
    what: "Passphrase refused",
    fix: "Check the key’s passphrase, then try again.",
  },
  dedicated_key_refused: {
    what: "The server doesn’t accept key sign-in",
    fix: "Merja needs it to avoid keeping your password. Turn on “PubkeyAuthentication” on the server, then try again.",
  },
  auth_timeout: {
    what: "The server is waiting for an approval",
    fix: "With Tailscale SSH, open the link shown in the technical details, then try again.",
  },
  no_shell: {
    what: "This account can’t run commands",
    fix: "Use an account with a terminal, the one you manage your projects with.",
  },
  unsupported_system: {
    what: "This server isn’t compatible",
    fix: "Merja runs on Linux, with an x86-64 or 64-bit ARM processor.",
  },
  agent_not_bundled: {
    what: "The agent is missing from this version of Merja",
    fix: "Reinstall the app, then resume the setup.",
  },
  send_failed: {
    what: "Sending the agent failed",
    fix: "Check the server’s disk space and your connection, then try again.",
  },
  send_damaged: {
    what: "The file the server received is incomplete",
    fix: "Run the installation again. Nothing was started.",
  },
  install_failed: {
    what: "The agent couldn’t start",
    fix: "Check the technical details, fix the cause, then run the installation again.",
  },
  tunnel_forbidden: {
    what: "The server forbids SSH tunnels",
    fix: "Allow “AllowTcpForwarding” in its SSH configuration, or use Tailscale.",
  },
  agent_unreachable: {
    what: "The agent isn’t responding",
    fix: "Merja is retrying. If this lasts, check that the server is on.",
  },
  app_unreachable: {
    what: "This app has stopped responding",
    fix: "Restart it on the server, then try again.",
  },
  local_port_unavailable: {
    what: `No free port on ${here}`,
    fix: `Close a development app open on ${here}, then try again.`,
  },
  agent_missing: {
    what: "The agent isn’t installed on this server",
    fix: "Set up the server again.",
  },
  known_host_changed: {
    what: `${Here} knows a different server at this address`,
    fix: "Its identity differs from the one saved in ~/.ssh/known_hosts. If it has just been reinstalled, remove this address from the file with “ssh-keygen -R”, then try again. If not, don’t continue.",
  },
  response_too_large: {
    what: "The server sent back an abnormally long response",
    fix: "Merja refused it. If this keeps happening, check this server.",
  },
  certificate_changed: {
    what: "The agent’s identity has changed",
    fix: "If it has just been reinstalled, remove the server in Settings, then add it again. If not, don’t continue.",
  },
  unauthorized: {
    what: "This device is no longer authorized",
    fix: "Set up the server again to authorize it.",
  },
  token_missing: {
    what: `Access to the server is missing from ${vault}`,
    fix: "Set up the server again.",
  },
  phone_needs_tailscale: {
    what: "The iPhone can’t reach this server",
    fix: "Install and connect Tailscale on the server and on the iPhone, with the same account, then try again.",
  },
  secrets_failed: {
    what: on(
      "Your Mac’s Keychain is denying access",
      "Windows Credential Manager is denying access",
    ),
    fix: on(
      "Unlock it, allow Merja, then try again.",
      "Sign out of Windows, sign back in, then try again.",
    ),
  },
  secrets_damaged: {
    what: `The access saved in ${vault} can’t be read`,
    fix: "Remove this server from Merja, then add it again.",
  },
  offline: {
    what: "The server is offline",
    fix: "You can do this as soon as the connection is back.",
  },
  command_timeout: {
    what: "The server is taking too long to respond",
    fix: "Try again in a moment.",
  },
  verify_timeout: {
    what: "The test terminal didn’t respond in time",
    fix: "The server may be very busy. Run the check again.",
  },
  verify_not_resumed: {
    what: "The test terminal didn’t resume at the right place",
    fix: "Run the check again. If it keeps failing, reinstall the agent.",
  },
  verify_mismatch: {
    what: "Lines are missing after reconnecting",
    fix: "Run the check again. If it keeps failing, reinstall the agent.",
  },
  verify_cut: { what: "The test terminal closed too early", fix: "Run the check again." },
  uninstall_failed: {
    what: "The agent couldn’t be removed",
    fix: "Check the technical details, then try again.",
  },
  tmux_missing: {
    what: "The terminal engine can’t be found",
    fix: "Reinstall the agent from Settings.",
  },
  curl_missing: {
    what: "curl isn’t installed on the server",
    fix: "It’s used to download your AI tools. Ask the server’s administrator to install it.",
  },
  tool_not_installed: {
    what: "This tool isn’t installed on the server",
    fix: "Install it from AI tools.",
  },
  tool_updating: { what: "This tool is being updated", fix: "Try again in a moment." },
  account_not_found: {
    what: "This account was removed from Merja",
    fix: "Add it again, or close the session that uses it.",
  },
  update_elsewhere: {
    what: "Merja didn’t install this copy",
    fix: "Update it with the command used to install it.",
  },
  unknown_assistant: {
    what: "Merja no longer offers this tool",
    fix: "You can still use it in a terminal on the server.",
  },
  mcp_not_found: {
    what: "This MCP server is no longer in your settings",
    fix: "Check the connections again to reload the list.",
  },
  security_unavailable: {
    what: "Merja can’t apply these settings here",
    fix: "They require Debian or Ubuntu, and an administrator account.",
  },
  session_not_found: {
    what: "This session no longer exists",
    fix: "It was ended, perhaps from another device.",
  },
  recap_unavailable: {
    what: "This session can’t prepare a recap",
    fix: "Open a conversation with an AI tool.",
  },
  recap_empty: {
    what: "There’s nothing to recap yet",
    fix: "Write a first request, then try again.",
  },
  topic_not_found: {
    what: "This suggestion is gone",
    fix: "It has already been handled, here or on another device.",
  },
  session_starting: {
    what: "The session isn’t ready yet",
    fix: "Wait a moment, or look at the terminal: the tool may be asking a question there.",
  },
  request_closed: {
    what: "This request has already been answered",
    fix: "It was handled in the terminal or from another device.",
  },
  request_pending: {
    what: "A question needs your answer",
    fix: "Answer it before sending a new message.",
  },
  terminal_only: {
    what: "This request is handled in the terminal",
    fix: "Open the session’s terminal.",
  },
  conversation_ambiguous: {
    what: "Several conversations could be this terminal’s",
    fix: "Merja doesn’t guess. Continue in the terminal.",
  },
  message_left: {
    what: "A request appeared while your message was being typed",
    fix: "Your message stayed in the terminal, unsent. Open the terminal to send or delete it.",
  },
  route_not_found: {
    what: "The agent on this server can’t do this yet",
    fix: "Update it in Settings, then try again.",
  },
  invalid_image: {
    what: "This image can’t be attached",
    fix: "Merja accepts PNG, JPEG, GIF and WebP images.",
  },
  too_many_images: {
    what: "Ten images per message at most",
    fix: "Send the others in another message.",
  },
  not_a_git_repository: {
    what: "This project isn’t tracked by Git",
    fix: "A working copy needs a Git repository with at least one commit.",
  },
  no_commit: {
    what: "This project has no commits yet",
    fix: "Make a first commit, or work in place.",
  },
  invalid_copy_name: {
    what: "This name doesn’t work for a copy",
    fix: "It needs at least one letter or digit.",
  },
  branch_in_use: {
    what: "This branch is already open in another folder",
    fix: "Choose another name for the copy.",
  },
  copy_failed: { what: "Git refused the operation", fix: "The details below come from Git." },
  copy_not_found: { what: "This copy no longer exists", fix: "The list will update in a moment." },
  copy_in_use: { what: "A session is open in this copy", fix: "End it, then try again." },
  copy_has_changes: {
    what: "This copy contains uncommitted work",
    fix: "Commit it or discard it, then try again.",
  },
  copy_has_commits: {
    what: "This copy contains commits that aren’t on any branch",
    fix: "Create a branch there, then try again.",
  },
  copy_has_processes: {
    what: "Programs are still running in this copy",
    fix: "Stop them, then try again.",
  },
  branch_exists: {
    what: "A branch already has this name",
    fix: "Choose another name for the copy.",
  },
  folder_exists: {
    what: "A folder already has this name",
    fix: "Choose another name for the copy.",
  },
  base_not_found: {
    what: "The starting branch can’t be found",
    fix: "Check its name or choose another one.",
  },
  invalid_base: {
    what: "This starting branch name doesn’t work",
    fix: "Enter a branch, for example main or origin/main.",
  },
  fetch_failed: {
    what: "The remote repository couldn’t be read",
    fix: "Nothing was created. Check the connection and your Git credentials on the server.",
  },
  invalid_color: { what: "This color doesn’t work", fix: "Write it as #rrggbb." },
  invalid_label: {
    what: "This name or note is too long",
    fix: "80 characters at most for the name, 2,000 for the note.",
  },
  labels_unreadable: {
    what: "Names and colors can’t be saved",
    fix: "The server’s projects.json file can’t be read. Repair it, then try again.",
  },
  changes_moved: {
    what: "The files have changed since you read them",
    fix: "Nothing was committed. Review them again, then try again.",
  },
  commit_refused: {
    what: "The commit was refused",
    fix: "Nothing was committed. Here is Git’s answer:",
  },
  commit_too_slow: {
    what: "The commit is taking too long",
    fix: "The project’s checks didn’t finish within five minutes. Nothing was committed.",
  },
  git_identity_missing: {
    what: "Git doesn’t know what name to commit under",
    fix: "In a terminal on the server, run “git config --global user.name” followed by your name, then “git config --global user.email” followed by your address.",
  },
  invalid_message: {
    what: "This commit message doesn’t work",
    fix: "Write a sentence about what these changes do.",
  },
  merge_in_progress: {
    what: "A merge needs to be finished",
    fix: "Finish it in the terminal, or ask the agent to.",
  },
  no_files: { what: "No file selected", fix: "Check at least one file to commit." },
  team_unavailable: { what: "This tool can’t lead a team", fix: "Choose Claude Code or Codex." },
  queue_full: {
    what: "Too many requests up next",
    fix: "Remove some, or wait until the first ones have been sent.",
  },
  queue_sending: {
    what: "This request is being sent",
    fix: "It will appear in the conversation in a moment.",
  },
  queued_message_not_found: {
    what: "This request has already been sent",
    fix: "Look at the conversation: it appears there.",
  },
  image_not_found: {
    what: "An attached image is no longer on the server",
    fix: "Remove it, then attach it again.",
  },
  mic_denied: {
    what: "Merja doesn’t have access to the microphone",
    fix: on(
      "Allow it in System Settings, Privacy & Security, Microphone, then try again.",
      "Allow it in Settings, Privacy & security, Microphone, then try again.",
    ),
  },
  mic_missing: {
    what: `No microphone on ${here}`,
    fix: "Plug in a microphone or a headset, then try again.",
  },
  mic_failed: {
    what: "The microphone won’t open",
    fix: "Close the other apps using it, then try again.",
  },
  nothing_heard: {
    what: "Nothing was heard",
    fix: on(
      "Check the microphone selected in System Settings, Sound, then speak closer to it.",
      "Check the microphone selected in Settings, System, Sound, then speak closer to it.",
    ),
  },
  voice_not_set: {
    what: "No dictation service is selected",
    fix: "Choose one in Settings, under Dictation.",
  },
  voice_bad_url: {
    what: "This address can’t be used",
    fix: "Enter a full address, for example http://127.0.0.1:8080.",
  },
  voice_not_encrypted: {
    what: "This address isn’t encrypted",
    fix: "Without https, Merja only accepts your server, its local network and Tailscale.",
  },
  voice_key_missing: {
    what: "This service requires a key",
    fix: "Create it on the service’s website, then paste it here.",
  },
  voice_key_refused: {
    what: "The service is refusing this key",
    fix: "Check that it’s complete, active and created for the API.",
  },
  voice_not_found: {
    what: "No transcription at this address",
    fix: "Check the port, and the model name if one is filled in.",
  },
  voice_too_long: {
    what: "This recording is too long",
    fix: "Dictate in several parts, five minutes at most.",
  },
  voice_limited: {
    what: "The service won’t do any more for now",
    fix: "Check the credit on your account with the service, or wait a little.",
  },
  voice_failed: {
    what: "The dictation service failed",
    fix: "Try again. If it continues, check the service’s status page.",
  },
  voice_unreachable: {
    what: "The dictation service isn’t responding",
    fix: "Merja calls it from your server: check that the service is running and that the server can reach it.",
  },
  voice_too_slow: {
    what: "The transcription is taking too long",
    fix: "Dictate for a shorter time, or choose a lighter model on your transcription server.",
  },
  voice_unreadable: {
    what: "The service returned something other than text",
    fix: "Check that the address leads to a transcription service.",
  },
  invalid_audio: { what: "This recording can’t be read", fix: "Dictate again." },
  chat_unavailable: {
    what: "Chat isn’t available for this session",
    fix: "Continue in the terminal: the session is intact there.",
  },
  tool_closed: {
    what: "The tool is closed in this session",
    fix: "Reopen it to continue the conversation.",
  },
  session_running: {
    what: "A program is still running in this terminal",
    fix: "Quit it, then reopen the session.",
  },
  session_busy: {
    what: "The session is still working",
    fix: "Wait until it’s done, or answer its question, then try again.",
  },
  same_account: { what: "The session already uses this account", fix: "Choose another account." },
  account_logged_out: {
    what: "This account is signed out",
    fix: "Sign in to it again from Settings, under AI tools, then try again.",
  },
  conversation_diverged: {
    what: "The conversation continued separately under the other account",
    fix: "Merja won’t overwrite it. The session keeps its current account.",
  },
  wrong_account: {
    what: "This account doesn’t work for this session",
    fix: "Choose an account for the same tool.",
  },
  session_interrupted: { what: "This session is interrupted", fix: "Reopen it to continue." },
  invalid_source: {
    what: "This address doesn’t point to a GitHub repository",
    fix: "Paste the address of its page, for example https://github.com/anthropics/skills.",
  },
  bank_not_found: {
    what: "This repository can’t be found",
    fix: "Check the address. A private repository can’t be read.",
  },
  bank_unreachable: {
    what: "GitHub isn’t responding",
    fix: "Your server couldn’t reach it. Try again in a while.",
  },
  bank_slow: {
    what: "The download is taking longer than expected",
    fix: "It’s continuing on your server. Try again in a while.",
  },
  bank_empty: {
    what: "This repository contains no skills",
    fix: "A skill is a folder with a SKILL.md file. Try another repository.",
  },
  bank_too_big: {
    what: "This repository is too large",
    fix: "Merja stops at 300 MB, so it doesn’t fill up your server.",
  },
  git_missing: {
    what: "Git is missing on your server",
    fix: "Merja uses it to read skill collections. Install it from Settings, under AI tools.",
  },
  preview_expired: {
    what: "This skill has just changed",
    fix: "Close this window and open it again to see the current version.",
  },
  invalid_skill: {
    what: "This skill is malformed",
    fix: "Its author needs to fix it. Nothing was installed.",
  },
  unsafe_skill: {
    what: "Merja refuses this skill",
    fix: "It contains links or files that could act outside its folder. Nothing was installed.",
  },
  skill_too_big: {
    what: "This skill is too large",
    fix: "Merja stops at 500 files and 25 MB. Nothing was installed.",
  },
  skill_exists: {
    what: "Another skill already has this name",
    fix: "Merja didn’t touch it. Rename or remove yours on the server, then try again.",
  },
  skill_modified: {
    what: "This skill was modified on the server",
    fix: "Merja didn’t touch it. Close this window and reopen it to decide.",
  },
  no_tool: { what: "No tool selected", fix: "Choose Claude Code or Codex, then try again." },
  outside_home: {
    what: "The skills folder leads outside your home folder",
    fix: "Merja only writes inside your home folder. Check this link on the server.",
  },
  finding_not_found: {
    what: "This setting changed in the meantime",
    fix: "The list has just been reloaded. Nothing was changed.",
  },
  finding_not_fixable: {
    what: "This setting has to be removed by hand",
    fix: "Open a terminal and edit the file shown.",
  },
  folder_not_found: {
    what: "This folder doesn’t exist on the server",
    fix: "Check the path, then try again.",
  },
  invalid_root: {
    what: "This folder can’t hold your projects",
    fix: "Choose a folder inside your home folder, for example ~/projects.",
  },
  invalid_clone_url: {
    what: "This repository address isn’t recognized",
    fix: "Use an address like https://github.com/name/project or git@github.com:name/project.git.",
  },
  invalid_project_name: {
    what: "This folder name isn’t possible",
    fix: "Use letters, digits, periods and hyphens.",
  },
  project_exists: { what: "A folder already has this name", fix: "Choose another name." },
  account_exists: {
    what: "This account has already been added",
    fix: "Choose another configuration folder.",
  },
  github_tool_missing: {
    what: "GitHub’s tool isn’t installed",
    fix: "Install gh from the pull requests screen, then try again.",
  },
  github_signed_out: {
    what: "GitHub asks you to sign in again",
    fix: "Sign in again from the pull requests screen.",
  },
  github_unreachable: {
    what: "GitHub isn’t responding",
    fix: "Look at Service status, then try again in a moment.",
  },
  github_rate_limited: {
    what: "GitHub asks you to wait",
    fix: "Too many requests were made with this account. Try again in a few minutes.",
  },
  github_refused: {
    what: "GitHub refused",
    fix: "Its reason is in the technical details. Nothing was changed.",
  },
  pull_changed: {
    what: "The pull request changed in the meantime",
    fix: "New commits have arrived. Review it again before continuing.",
  },
  pull_not_found: {
    what: "This pull request can’t be found",
    fix: "It was removed, or your GitHub account doesn’t have access to it.",
  },
  not_on_github: {
    what: "This project isn’t linked to GitHub",
    fix: "Its remote repository must be on github.com.",
  },
  review_empty: {
    what: "Your review is empty",
    fix: "Write a few words to explain what you expect.",
  },
  review_too_long: {
    what: "This message is too long for GitHub",
    fix: "Shorten it, then try again.",
  },
  update_running: { what: "An update is already in progress", fix: "Wait for it to finish." },
  update_timeout: {
    what: "The agent didn’t confirm its update",
    fix: "Your sessions keep running. Check the server’s status in a moment.",
  },
  update_check_failed: {
    what: "Merja couldn’t check for updates",
    fix: "GitHub isn’t responding, or isn’t offering any version right now. Yours keeps working. Try again later.",
  },
  update_failed: {
    what: "The update couldn’t be installed",
    fix: "Your current version stays in place. Try again later.",
  },
  agent_version_differs: {
    what: "Another version of the agent is installed on this server",
    fix: "It hasn’t been touched. Confirm the replacement to change it.",
  },
  agent_newer: {
    what: "The agent on this server is newer than this app",
    fix: `Update Merja on ${here}.`,
  },
  no_previous_version: {
    what: "There’s no previous version to go back to",
    fix: "The running version stays in place.",
  },
  file_too_large: { what: "This file is over 100 MB", fix: "Attach a smaller file." },
  session_files_full: {
    what: "This session has reached the limit for attached files",
    fix: "Open a new session to send more.",
  },
  too_many_files: { what: "Too many files for one message", fix: "Attach ten at most." },
  file_not_found: { what: "This file is no longer on the server", fix: "Attach it again." },
  upload_interrupted: {
    what: "The file didn’t arrive in full",
    fix: "Check the connection, then send it again.",
  },
  ...routines.failures,
  ...prompts.failures,
  ...effortFailures,
  ...today.failures,
  ...pointFailures,
  ...searchFailures,
  ...issueFailures,
  ...weightFailures,
};

export const en = {
  format,
  routines,
  prompts,
  today,

  /** Explication d’un échec, d’après son code. */
  failure: (code: string) =>
    failures[code] ?? {
      what: "The operation failed",
      fix: `Try again. If this keeps happening, note the code “${code}”.`,
    },

  common: {
    app: "Merja",
    cancel: "Cancel",
    close: "Close",
    retry: "Try again",
    copy: "Copy",
    copied: "Copied",
    copyCommand: "Copy command",
    technicalDetail: "Technical details",
    continue: "Continue",
    back: "Back",
    later: "Later",
    loading: "Loading",
    unavailable: "unavailable",
    /** Touches nommées sur un clavier de PC. Le Mac montre ses symboles. */
    keys: { shift: "Shift", enter: "Enter", esc: "Esc" },
    megabytes: (bytes: number) => `${Math.round(bytes / 1_048_576)} MB`,
  },

  setup: {
    title: "Setup",
    thisMac: Here,
    yourServer: "Your server",
    backTo: (server: string) => `Back to ${server}`,
    steps: {
      place: "Machine",
      server: "Connection",
      network: "Network",
      agent: "Agent",
      secure: "Security",
      tools: "AI tools",
      verify: "Check",
    },
    stepOf: (step: number, total: number) => `Step ${step} of ${total}`,

    place: {
      title: "Where will your projects live?",
      intro: `Your agents will keep working there, even when ${here} is ${away}.`,
      vps: { title: "On a VPS", body: "You already rent a server from a hosting provider" },
      own: { title: "On my own machine", body: "A computer at home or at the office" },
      unsure: { title: "I don’t know", body: "Merja helps you choose a suitable server" },
    },

    machine: {
      title: "Get your machine ready",
      system: "Which system does it run?",
      linux: "Linux",
      mac: "macOS",
      where: "Where is it?",
      here: `On the same network as ${here}`,
      away: "Somewhere else",
      tailscale: "Is Tailscale installed?",
      tailscaleHint: "It connects your devices over a private network, wherever you are.",
      notYet: "Not yet",
      onBoth: "On both machines",
      macLater: "A Mac can’t host your agents yet",
      macLaterBody:
        "Merja can work on a Linux machine. A Mac mini needs a version of the agent that isn’t ready yet. In the meantime, a VPS or a PC running Linux will do.",
      onThisMac: `On ${here}, install Tailscale and sign in.`,
      download: "Download Tailscale",
      onMachine: "On the machine, open a terminal. For Ubuntu or Debian, paste:",
      installs: (tailscale: boolean) =>
        `${tailscale ? "These commands install remote access and Tailscale" : "This command installs remote access"}. You’ll be asked for the machine’s password, which doesn’t show while you type.`,
      readLocal: "Note its address. Take the first one shown.",
      readTailscale: "Note its Tailscale address.",
      localOnly:
        "Without Tailscale, Merja will only reach it from this network. You can add it later.",
      next: "I have its address",
    },

    choose: {
      title: "What do you want to do with it?",
      describe: "Describe your projects in a few words",
      example: "Two websites for my workshop, with a database and bookings",
      projects: "How many projects are in progress at once?",
      count: { one: "Just one", few: "Two or three", many: "Four or more" },
      needs: "What will they need?",
      need: {
        database: "A database or Docker",
        browser: "Tests in a real browser",
      },
      gpu: "A standard VPS has no graphics card",
      gpuBody:
        "Running an AI model on the machine itself takes specialized hardware, which costs far more. Claude Code and Codex don’t need it.",
      advise: "See the advice",

      size: (size: number) => `Get ${size} GB of memory`,
      because: (
        cores: number,
        plan: { projects: "one" | "few" | "many"; database: boolean; browser: boolean },
      ) => {
        const count = {
          one: "one project",
          few: "two or three projects",
          many: "four or more projects",
        };
        const extras = [plan.database && "a database", plan.browser && "a browser"];
        const list = extras.filter(Boolean).join(" and ");
        return `Enough to run ${count[plan.projects]}${list ? ` with ${list}` : ""}. Aim for ${cores} cores.`;
      },
      memory: "Server memory",
      gigabytes: (size: number) => `${size} GB`,
      how: "How this advice is worked out",
      howBody:
        "Claude Code requires at least 4 GB and Codex recommends 8. Beyond that, it’s Merja’s estimate: about 2 GB per open project, plus the database and the browser, with some headroom.",
      reading: "Reading prices and stock",
      offers: "Suitable plans",
      ranking: (count: number) =>
        `Merja compares ${count} hosting providers, not all of them. Prices include tax, ranked from cheapest to most expensive without promotions. Sold-out plans come last.`,
      unpaid: "Merja isn’t paid for any of these links.",
      paid: "Merja is paid for some of these links. They’re marked and don’t change the order.",
      paidLink: "Paid link",
      specs: (
        offer: { vcpus: number; ram_gb: number; disk_gb: number; arm: boolean },
        advised: number,
      ) => [
        `${plural(offer.vcpus, offer.arm ? "ARM core" : "core", offer.arm ? "ARM cores" : "cores")}${offer.vcpus < advised ? ` (${advised} recommended)` : ""}`,
        `${offer.ram_gb} GB of memory`,
        `${offer.disk_gb} GB of disk`,
      ],
      stock: {
        available: "In stock",
        sold_out: "Sold out in Europe",
        unknown: "Check stock on the website",
      },
      at: (regions: string[]) => `: ${regions.join(", ")}`,
      /** Villes que le cœur nomme en français et qui s’écrivent autrement ailleurs. */
      cities: { Varsovie: "Warsaw", Limbourg: "Limburg" } as Record<string, string>,
      monthly: (price: string) => `${price} per month`,
      noPrice: "Price on the website",
      promotion: (price: string, then: string) => `${price}, then ${then} per month`,
      commitment: (months: number) => `${months}-month commitment`,
      free: "no commitment",
      setup: (price: string) => `${price} setup fee`,
      setupUnknown: "check for a setup fee",
      readAt: (date: string) => `price read on ${date}`,
      more: (count: number) => `Show ${plural(count, "more plan", "more plans")}`,
      fewer: "Show fewer plans",
      order: "When you order",
      orderBody:
        "Choose Ubuntu 24.04 or Debian 13, with no paid extras. Keep the IP address and password the provider sends you: those are the two things Merja will ask for.",
      bought: "I have my server",
      change: "Change my answers",
    },

    server: {
      title: "Connect your server",
      intro: on(
        "Your projects and agents will live there. You can close this Mac without stopping anything.",
        "Your projects and agents will live there. You can shut down this PC without stopping anything.",
      ),
      host: "Server address",
      hints: {
        vps: "The IP address or name given by your hosting provider",
        local: "The address shown by the command, for example 192.168.1.20",
        tailscale: "The address shown by Tailscale. It starts with 100",
      },
      hostMissing: "Enter the address, for example 203.0.113.10",
      user: "User",
      userMissing: "Enter the user, for example root or ubuntu",
      port: "SSH port",
      portInvalid: "Between 1 and 65535",
      connect: "Continue",
      change: "Change address",
    },

    login: {
      title: (host: string) => `Sign in to ${host}`,
      fingerprint: "Server fingerprint",
      knownHost: `${Here} already knows this server.`,
      newHost:
        "First connection to this server. If your hosting provider shows a fingerprint, compare it before continuing.",
      method: "Sign-in method",
      password: "Password",
      passwordMissing: "Enter the password",
      passwordHint: `It’s used only once and never saved. Merja then creates its own SSH key, kept in ${vault}.`,
      key: "SSH key",
      keyAutomatic: `Merja tries the keys on ${here}, those from the SSH agent, then from the ${on("~/.ssh", ".ssh")} folder.`,
      keyFile: "Choose a key file",
      keyFileTitle: "Choose an SSH private key",
      keyAutomaticAgain: `Use the keys on ${here}`,
      passphrase: "Key passphrase",
      open: "Tailscale has already identified you. No password is needed.",
      whatChanges: "What Merja adds to the server",
      keyLine: "One line at the end of ~/.ssh/authorized_keys, removed if you uninstall Merja:",
      submit: "Connect",
    },

    network: {
      checking: "Checking the network",
      direct: "Direct, private connection",
      directBody: `Tailscale connects ${here} and your server. No port is open to the internet, and the connection resumes instantly when you switch networks.`,
      tunnel: "Merja will go through your SSH connection",
      tunnelBody:
        "Everything works this way. With Tailscale, a private network that’s free for personal use, reconnecting is faster and you can do without the public SSH port.",
      thisMac: Here,
      server: "Your server",
      connected: "connected to Tailscale",
      stopped: "Tailscale installed, but disconnected",
      missing: "without Tailscale",
      apart:
        "Both are connected, but can’t reach each other. Check that they use the same Tailscale account.",
      installMac: "Download Tailscale",
      openMac: `Open Tailscale on ${here} and sign in.`,
      serverCommands: "Run on the server, with an administrator account",
      checkAgain: "Check again",
      continueTunnel: "Continue with SSH",
    },

    agent: {
      title: "Install the Merja agent",
      intro:
        "This program keeps your sessions open on the server. It installs in your home folder, without administrator rights.",
      steps: {
        send: "Send the agent",
        install: "Install and start it",
        clean: "Delete the uploaded file",
        check: "Open the encrypted connection",
      },
      size: (size: string) => `${size}, verified on arrival`,
      show: "Show the exact commands",
      typed: "Commands run by Merja",
      then: "What the installer does",
      submit: "Install the agent",
      replaceTitle: "Another version of the agent is already installed",
      replaceBody: (installed: string | null, proposed: string) =>
        `${installed ? `Installed: version ${installed}.` : "Installed version unknown."} Offered by ${here}: version ${proposed}. Nothing is replaced without your approval, and your sessions are kept.`,
      replace: (version: string) => `Replace with version ${version}`,
      again: "Run the installation again",
      undone: "The server has been put back the way it was.",
      done: "The agent is installed",
      notes: {
        is_root: {
          title: "You’re using the root account",
          body: "AI agents will have full rights on this server, and some refuse to work this way. An ordinary account is better.",
        },
        no_systemd: {
          title: "The agent won’t restart by itself after a crash",
          body: "This server lacks systemd, the program that usually takes care of that.",
        },
        git_missing: {
          title: "Git isn’t installed",
          body: "Your projects’ branches and changes won’t be shown.",
        },
        low_memory: {
          title: "Less than 4 GB of memory",
          body: "Claude Code may run short of it on large projects.",
        },
        low_disk: {
          title: "Less than 200 MB free on the disk",
          body: "Free up space before installing the agent.",
        },
        already_installed: {
          title: "An agent is already there",
          body: "It will be updated and your sessions will be kept.",
        },
        no_restart_after_reboot: {
          title: "The agent won’t start again by itself after a reboot",
          body: "Merja will let you know if the server reboots.",
        },
        tmux_missing: {
          title: "The terminal engine is missing",
          body: "Sessions won’t be able to open.",
        },
      } as Record<string, { title: string; body: string }>,
    },

    secure: {
      title: "Protect your server",
      intro: "Four settings against the bots that visit every server.",
      later: "Later",
    },

    tools: {
      title: "Set up your AI tools",
      intro: "They run on the server, with your own subscriptions.",
      skip: "Skip this step",
    },

    verify: {
      title: "Check that nothing gets lost",
      intro:
        "Merja opens a real terminal, cuts it off while it’s working, then compares every line after reconnecting.",
      steps: {
        open: "Open a terminal on the server",
        write: "Start a program that writes continuously",
        cut: "Cut the connection while it’s working",
        resume: "Resume with no missing lines",
      },
      submit: "Run the check",
      done: "Your server is ready",
      doneBody: `The session kept going without ${here} and resumed at the exact line.`,
      phone:
        "Do you have the Merja iPhone app? Open it with Tailscale connected to the same account: it will offer this server on its own.",
      finish: "Open Merja",
    },
  },

  forget: {
    abandon: "Abandon setup",
    abandonTitle: "Abandon setup?",
    remove: "Remove this server",
    removeTitle: (name: string) => `Remove ${name}?`,
    body: "Merja stops its agent and the open sessions, then deletes the agent and its SSH key from the server. Your projects, Claude Code and Codex stay in place.",
    confirm: "Remove everything from the server",
    onlyHere: `Forget on ${here} only`,
    onlyHereBody: `Server not responding? You can forget it on ${here}. The agent and the key will stay on it.`,
  },

  needs: {
    title: "One command still needs to be run on the server",
    titleByHand: "A program is missing on the server",
    why: {
      linger: "Without it, the server stops your sessions when you sign out.",
      git: "Git, needed to track your projects, is missing.",
      curl: "curl, needed to install Claude Code and Codex, is missing.",
    },
    ask: "It requires administrator rights, which your account doesn’t seem to have.",
    run: "Open a terminal",
    terminal: "Preparing the server",
    help: "Type your server password, then press Enter. Nothing shows while you type, and Merja doesn’t save it.",
    done: "The server has everything it needs",
  },

  tools: {
    missing: "Not installed",
    version: (version: string) => `Version ${version}`,
    versionUnknown: "Installed, version unknown",
    newer: (current: string, latest: string) => `${current}, ${latest} available`,
    install: (name: string) => `Install ${name}`,
    update: "Update",
    updateTitle: (name: string) => `Update ${name}`,
    inUse: (names: string[]) =>
      names.length === 1
        ? `The session “${names[0]}” is using it.`
        : `${names.length} sessions are using it: ${names.map((name) => `“${name}”`).join(", ")}.`,
    reopens: (count: number) =>
      count > 1
        ? "Merja then reopens them at the same point in the conversation. A reply in progress would be interrupted."
        : "Merja then reopens it at the same point in the conversation. A reply in progress would be interrupted.",
    reopensTool: "Merja then restarts the tool. A reply in progress would be interrupted.",
    closeAndUpdate: (count: number) =>
      count > 1 ? "Close sessions and update" : "Close session and update",
    auto: "Update my tools automatically",
    autoBody: `The server takes care of it, even when ${here} is ${away}. It always waits until no session is using the tool.`,
    expires: (days: number) =>
      days === 0 ? "expires today" : `expires in ${days === 1 ? "one day" : `${days} days`}`,
    running: "Running command:",
    jobFailed: (name: string) => `The operation on ${name} failed`,
    jobFix: "Read the last lines below, fix the cause, then try again.",
    connected: "signed in",
    login: { logged_in: "signed in", logged_out: "not signed in", unknown: "status unknown" },
    signIn: "Sign in",
    signInAgain: "Sign in again",
    addAccount: "Add an account",
    addTitle: (name: string) => `Add a ${name} account`,
    accountName: "Account name",
    accountExample: "Work",
    accountHint: "To recognize it in Merja. Each account keeps its own settings.",
    accountMissing: "Enter a name, for example Work",
    accountActions: (label: string) => `Actions for account ${label}`,
    removeAccount: "Remove account from Merja",
    rename: "Rename",
    renameTitle: "Rename account",
    found: (folder: string) => `found in ${folder}`,
    addFound: "Add",
    adopt: (label: string) => `Add account ${label}`,
    loginTitle: (label: string) => `Signing in to account ${label}`,
    loginHelp: `Follow the instructions in the terminal. Links open on ${here}.`,
    loginDone: "Account signed in",
  },

  terminal: {
    reconnecting: "Reconnecting. Your session keeps running.",
    interrupted: "Session interrupted by a server reboot",
    ended: "Session ended",
    reopen: "Reopen session",
    find: "Search in session",
    findPrevious: "Previous result",
    findNext: "Next result",
  },

  shell,
  chat,
  usage,
  config,
  effort,
  assistants,
  library,
  news,
  security,
  pulls,
  review,
  services,
  voice,
  weight,
  panel,
  points,
  search,
  issues,
};
