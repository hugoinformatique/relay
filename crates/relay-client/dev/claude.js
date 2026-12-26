#!/usr/bin/env node
// Faux Claude Code pour la démonstration et les tests : aucun modèle, aucune requête. Il écrit un
// journal au format réel, appelle les hooks reçus par `--settings` et garde un affichage de terminal.
// Selon le message : « question », « autorisation », « plan », « longue » (conversation de
// 212 000 tokens), « limite » (le compte refuse, limite de 5 heures atteinte), « relectures » (les
// sous-agents rendent leur travail), « équipe » (deux agents ouverts par les outils que Relay donne à
// celle qui dirige), sinon une courte réponse diffusée. Avec `~/.demo/ask-folder`, il demande d'abord
// d'approuver chaque dossier.
"use strict";
const fs = require("node:fs");
const path = require("node:path");
const { spawn } = require("node:child_process");
const { randomUUID } = require("node:crypto");

const args = process.argv.slice(2);
const home = process.env.HOME;
const cwd = process.cwd();
const config = process.env.CLAUDE_CONFIG_DIR || path.join(home, ".claude");
const option = (name) => (args.includes(name) ? args[args.indexOf(name) + 1] : undefined);
const sleep = (ms) => new Promise((done) => setTimeout(done, ms));
const PACE = 120;

// Un parcours pilote le faux outil par des fichiers de `~/.demo` ; sans eux, rien ne change.
const demo = (name) => path.join(home, ".demo", name);
const setting = (name) => (fs.existsSync(demo(name)) ? fs.readFileSync(demo(name), "utf8").trim() : "");

if (args[0] === "--version" || args[0] === "-v") {
  console.log(`${setting("version") || "2.1.352"} (Claude Code)`);
  process.exit(0);
}
if (args[0] === "auth" && args[1] === "status") {
  const loginExpiresAt = setting("expires") || undefined;
  console.log(JSON.stringify({ loggedIn: true, authMethod: "claude.ai", email: "camille@example.com", subscriptionType: "max", loginExpiresAt }));
  process.exit(0);
}

if (args[0] === "auth" && args[1] === "login") signIn();
else if (args[0] === "mcp" && args[1] === "list") listServers();
else if (args[0] === "mcp" && args[1] === "login") connectServer(args.at(-1));
else if (args[0] === "install") install();
else if (args.includes("-p")) listCommands();
else if (fs.existsSync(demo("ask-folder")) && !setting("folders").split("\n").includes(cwd)) askFolder();
else converse();

// Même question, mêmes touches que Claude Code au premier lancement dans un dossier.
function askFolder() {
  let chosen = 0;
  const options = ["No, exit", "Yes, I trust this folder"];
  const draw = () => {
    const lines = options.map((option, index) => ` ${index === chosen ? "❯" : " "} ${option}`);
    process.stdout.write(`\x1b[2J\x1b[H Trust this folder?\r\n ${cwd}\r\n Files here can run code without asking.\r\n\r\n${lines.join("\r\n")}\r\n\r\n enter to confirm · esc to cancel`);
  };
  process.stdin.setRawMode?.(true);
  process.stdin.on("data", function read(data) {
    const key = String(data);
    if (key === "\x1b[B" || key === "\x1bOB") chosen = 1;
    if (key === "\x1b[A" || key === "\x1bOA") chosen = 0;
    if (key === "\x1b" || key === "\x03" || (key === "\r" && chosen === 0)) process.exit(0);
    if (key !== "\r") return draw();
    process.stdin.removeListener("data", read);
    fs.appendFileSync(demo("folders"), `${cwd}\n`);
    process.stdout.write("\x1b[2J\x1b[H");
    converse();
  });
  draw();
}

function entered(question, then) {
  process.stdout.write(question);
  process.stdin.once("data", (data) => {
    then(String(data).trim());
    process.exit(0);
  });
}

function signIn() {
  entered("Faux Claude : appuyez sur Entrée pour vous connecter. ", () => {
    fs.mkdirSync(demo(""), { recursive: true });
    fs.writeFileSync(demo("expires"), new Date(Date.now() + 30 * 86_400_000).toISOString());
    console.log("Connexion réussie");
  });
}

function listServers() {
  console.log(`Checking MCP server health…\n\n${setting("mcp") || "No MCP servers configured."}`);
}

function connectServer(name) {
  console.log("Ouvrez ce lien : https://auth.example.com/authorize?client=demo\n");
  entered("Collez l'adresse obtenue : ", (pasted) => {
    if (!pasted) process.exit(1);
    const connected = (line) => (line.startsWith(`${name}: `) ? line.replace(" - ! Needs authentication", " - ✔ Connected") : line);
    fs.writeFileSync(demo("mcp"), setting("mcp").split("\n").map(connected).join("\n"));
    console.log(`${name} est connecté`);
  });
}

// La commande que l'agent lance pour mettre à jour : la version publiée devient la version installée.
function install() {
  const latest = setting("latest");
  if (latest) fs.writeFileSync(demo("version"), latest);
  console.log(`Claude Code ${latest || "2.1.352"} installé`);
}

function listCommands() {
  const command = (name, description, argumentHint = "") => ({ name, description, argumentHint });
  const commands = [
    command("compact", "Résumer la conversation", "[consigne]"),
    command("clear", "Repartir d'une conversation vide"),
    command("context", "Voir ce qui occupe le contexte"),
    command("init", "Écrire un fichier CLAUDE.md"),
    command("model", "Choisir le modèle", "[modèle]"),
    command("deploiement", "Vérifier le site avant de le publier"),
  ];
  process.stdin.on("data", (data) => {
    if (!String(data).includes("initialize")) return;
    console.log(JSON.stringify({ type: "control_response", response: { subtype: "success", request_id: "relay", response: { commands } } }));
  });
  process.stdin.on("end", () => process.exit(0));
}

function converse() {
  const session = option("--session-id") || option("--resume") || randomUUID();
  if (fs.existsSync(demo(""))) fs.appendFileSync(demo("launches"), `${option("--resume") ? "resume" : "new"} ${session}\n`);
  const { hooks = {}, statusLine } = JSON.parse(option("--settings") || "{}");
  const journal = journalPath(session);
  const folder = journal.slice(0, -".jsonl".length);
  const b = "\x1b[1m", d = "\x1b[2m", r = "\x1b[0m", g = "\x1b[32m", c = "\x1b[36m", red = "\x1b[31m";
  const out = (text) => process.stdout.write(text.replace(/\n/g, "\r\n"));
  const prompt = () => out(`\n${c}>${r} `);
  // Tant que le travail dure, le pied de l'écran le dit, comme la vraie interface.
  const spinner = `${d}✻ En cours… (esc to interrupt)${r}`;
  const log = (text) => out(working && !working.stopped ? `\r\x1b[2K${text}\n${spinner}` : `${text}\n`);
  let number = 0;
  let dialog = null;
  let working = null;
  let typed = "";

  const record = (type, fields, at = Date.now()) => {
    const line = { type, uuid: randomUUID(), timestamp: new Date(at).toISOString(), sessionId: session, cwd, ...fields };
    fs.appendFileSync(journal, JSON.stringify(line) + "\n");
  };
  const said = (text, at) => record("user", { message: { role: "user", content: text }, origin: { kind: "human" } }, at);
  const block = (content, at, usage) =>
    record("assistant", { message: { id: `msg_demo_chat_${session}_${++number}`, role: "assistant", model: "claude-sonnet-5-6", content: [content], usage } }, at);
  const text = (value, at) => block({ type: "text", text: value }, at);
  const use = (name, input, at) => {
    const id = `toolu_demo_${randomUUID().slice(0, 12)}`;
    block({ type: "tool_use", id, name, input }, at);
    return id;
  };
  const result = (id, content, details, extra = {}, at) =>
    record("user", { message: { role: "user", content: [{ type: "tool_result", tool_use_id: id, content, is_error: Boolean(extra.toolDenialKind) }] }, toolUseResult: details, ...extra }, at);
  const turnEnd = (at) => record("system", { subtype: "turn_duration", durationMs: 1200 }, at);

  // Les hooks d'un même événement, l'un après l'autre : l'ordre reste celui de la vraie session.
  function hook(event, fields = {}) {
    const commands = (hooks[event] || []).flatMap((group) => group.hooks.map((one) => one.command));
    const input = JSON.stringify({ session_id: session, transcript_path: journal, cwd, hook_event_name: event, ...fields });
    const run = (command) =>
      new Promise((done) => {
        const child = spawn("/bin/sh", ["-c", command], { stdio: ["pipe", "pipe", "ignore"] });
        let answer = "";
        child.stdout.on("data", (data) => (answer += data));
        child.on("close", () => done(answer));
        child.stdin.on("error", () => {});
        child.stdin.end(input);
      });
    return commands.reduce((before, command) => before.then(() => run(command)), Promise.resolve(""));
  }

  async function stream(value) {
    const message = randomUUID();
    const parts = value.match(/[^\n]{1,28}(\s|$)|[^\n]*\n|[^\n]+/g) || [value];
    for (const [index, delta] of parts.entries()) {
      if (working.stopped) return false;
      await hook("MessageDisplay", { message_id: message, index, final: index === parts.length - 1, delta });
      await sleep(PACE);
    }
    log(`\n${g}●${r} ${value}`);
    text(value);
    return true;
  }

  // Le dialogue du terminal et le hook attendent en même temps : le premier qui répond gagne.
  function ask(name, input, lines, suggestions, read) {
    return new Promise((done) => {
      const settle = (answer) => {
        if (!dialog) return;
        const height = dialog.height;
        dialog = null;
        out(`\r\x1b[${height}A\x1b[J${spinner}`);
        done(answer);
      };
      const footer = `${d}Enter to select · Esc to cancel${r}`;
      out(`\r\x1b[2K\n${lines.join("\n")}\n${footer}`);
      dialog = { height: lines.length + 1, key: (key) => (key === "\x1b" ? settle({ behavior: "deny", terminal: true }) : read(key, settle)) };
      hook("PermissionRequest", { tool_name: name, tool_input: input, ...(suggestions && { permission_suggestions: suggestions }) }).then((answer) => {
        if (answer) settle(JSON.parse(answer).hookSpecificOutput.decision);
      });
    });
  }

  function refused(id, decision) {
    const kind = decision.terminal ? "user-rejected" : "permission-rule";
    result(id, decision.message || "User rejected tool use", "User rejected tool use", { toolDenialKind: kind });
  }

  async function question() {
    const input = {
      questions: [
        { question: "Quels créneaux proposer le samedi ?", header: "Créneaux", multiSelect: false, options: [
          { label: "9h à 12h", description: "Les horaires actuels du samedi" },
          { label: "9h à 13h", description: "Une heure de plus" }] },
        { question: "Quelles prestations réserver en ligne ?", header: "Prestations", multiSelect: true, options: [
          { label: "Révision", description: "Une heure à l'atelier" },
          { label: "Crevaison", description: "Sans rendez-vous aujourd'hui" },
          { label: "Freins", description: "Contrôle et réglage" }] },
      ],
    };
    await stream("J'ai besoin de deux précisions avant de continuer.");
    const id = use("AskUserQuestion", input);
    const chosen = input.questions.map(() => []);
    let at = 0;
    const lines = input.questions.flatMap((one, n) => [`${b}${n + 1}/2 ${one.question}${r}`, ...one.options.map((option, i) => `  ${i + 1}. ${option.label}`)]);
    const decision = await ask("AskUserQuestion", input, lines, null, (key, settle) => {
      const options = input.questions[at].options;
      const option = options[Number(key) - 1];
      if (option && !chosen[at].includes(option.label)) chosen[at].push(option.label);
      if (input.questions[at].multiSelect ? key !== "\r" : !option) return;
      if (++at < input.questions.length) return;
      const answers = Object.fromEntries(input.questions.map((one, n) => [one.question, chosen[n].join(", ")]));
      settle({ behavior: "allow", updatedInput: { ...input, answers } });
    });
    if (decision.behavior === "deny") {
      refused(id, decision);
      return finishLines("Questions écartées", "Rien n'a été modifié.");
    }
    const answers = decision.updatedInput?.answers || {};
    const summary = Object.entries(answers).map(([key, value]) => `"${key}"="${value}"`).join(", ");
    result(id, `Your questions have been answered: ${summary}.`, { questions: input.questions, answers });
    const values = input.questions.map((one) => answers[one.question]).filter(Boolean);
    finishLines("Réponses reçues", values.join(" · "));
    await stream(`C'est noté : ${values.join(" ; ")}.`);
  }

  async function approval() {
    const input = {
      file_path: path.join(cwd, "src/components/Reservation.astro"),
      old_string: '<form method="post"></form>',
      new_string: '<form method="post">\n  <label for="creneau">Créneau du samedi</label>\n  <select id="creneau" name="creneau"></select>\n</form>',
    };
    await stream("J'ajoute le choix du créneau au formulaire.");
    const id = use("Edit", input);
    const lines = [`${b}Modifier src/components/Reservation.astro ?${r}`, "  1. Oui", "  2. Oui, et toutes les modifications de la session", "  3. Non"];
    const suggestions = [{ type: "setMode", mode: "acceptEdits", destination: "session" }];
    const decision = await ask("Edit", input, lines, suggestions, (key, settle) => {
      if (key === "1" || key === "2") settle({ behavior: "allow" });
      if (key === "3") settle({ behavior: "deny", terminal: true });
    });
    if (decision.behavior === "deny") {
      refused(id, decision);
      finishLines("Modification refusée", "Le formulaire reste tel quel.");
      return stream("Très bien, je ne modifie pas le formulaire.");
    }
    const patch = [{ oldStart: 1, oldLines: 1, newStart: 1, newLines: 4, lines: [`-${input.old_string}`, ...input.new_string.split("\n").map((line) => `+${line}`)] }];
    result(id, "The file has been updated.", { filePath: input.file_path, structuredPatch: patch });
    finishLines("Modification de src/components/Reservation.astro", "4 lignes ajoutées, 1 retirée");
    await stream("Le formulaire propose maintenant le créneau du samedi.");
  }

  async function plan() {
    const input = { plan: "# Créneaux du samedi\n\n1. Lire `src/creneaux.ts`\n2. Proposer les créneaux dans le formulaire\n3. Vérifier avec les tests\n" };
    await stream("Voici ce que je propose.");
    const id = use("ExitPlanMode", input);
    const lines = [`${b}Plan${r}`, ...input.plan.trim().split("\n"), "  1. Oui, et accepter les modifications", "  2. Oui, en les validant une à une", "  3. Non, continuer à préparer"];
    const decision = await ask("ExitPlanMode", input, lines, null, (key, settle) => {
      if (key === "1" || key === "2") settle({ behavior: "allow" });
      if (key === "3") settle({ behavior: "deny", terminal: true });
    });
    if (decision.behavior === "deny") {
      refused(id, decision);
      finishLines("Plan à revoir", "Rien n'a été modifié.");
      return stream("D'accord, je revois le plan.");
    }
    result(id, "User has approved your plan.", { plan: input.plan });
    finishLines("Plan approuvé", "Je commence.");
    await stream("Le plan est approuvé, je commence par les créneaux.");
  }

  // Le compte refuse la demande : la ligne d'état l'apprend, puis le tour finit en échec.
  async function limit() {
    const at = (seconds) => Math.floor(Date.now() / 1000) + seconds;
    fs.writeFileSync(path.join(config, "demo-limits"), "100 4800 83 172800");
    const rate_limits = { five_hour: { used_percentage: 100, resets_at: at(4800) }, seven_day: { used_percentage: 83, resets_at: at(172_800) } };
    if (statusLine) {
      const child = spawn("/bin/sh", ["-c", statusLine.command], { stdio: ["pipe", "ignore", "ignore"] });
      child.stdin.on("error", () => {});
      child.stdin.end(JSON.stringify({ session_id: session, rate_limits }));
      await new Promise((done) => child.on("close", done));
    }
    const message = "You've hit your session limit";
    record("assistant", { message: { id: randomUUID(), role: "assistant", model: "<synthetic>", content: [{ type: "text", text: message }] }, isApiErrorMessage: true, error: "rate_limit" });
    finishLines("Limite atteinte", message);
    out("\r\x1b[2K");
    await hook("StopFailure", { error: "rate_limit", last_assistant_message: message });
  }

  // Passe par le vrai serveur MCP reçu au lancement, comme Claude Code.
  async function team() {
    const server = JSON.parse(option("--mcp-config") || "{}").mcpServers?.relay;
    if (!server) return stream("Je n'ai pas d'équipe dans cette session.");
    await stream("Je confie chaque page à un agent.");
    const child = spawn(server.command, server.args, { stdio: ["pipe", "pipe", "ignore"] });
    const answers = require("node:readline").createInterface({ input: child.stdout })[Symbol.asyncIterator]();
    const call = async (id, method, params) => {
      child.stdin.write(`${JSON.stringify({ jsonrpc: "2.0", id, method, params })}\n`);
      return JSON.parse((await answers.next()).value).result;
    };
    await call(0, "initialize", { protocolVersion: "2025-06-18" });
    const tasks = { "Page des tarifs": "autorisation", "Page de contact": "Écris la page de contact" };
    for (const [at, [name, task]] of Object.entries(tasks).entries()) {
      const input = { name, task };
      const id = use("mcp__relay__start_agent", input);
      const { content } = await call(at + 1, "tools/call", { name: "start_agent", arguments: input });
      result(id, content, content);
      finishLines(`relay, start_agent (${name})`, content[0].text);
    }
    child.kill();
    await stream("Deux agents travaillent. Je relis leur branche dès qu'ils ont fini.");
  }

  function finishLines(title, detail) {
    log(`\n${g}●${r} ${title}\n  ${d}${detail}${r}`);
  }

  function slash(line) {
    const [name, ...rest] = line.split(" ");
    record("system", { subtype: "local_command", content: `<command-name>${name}</command-name>\n<command-args>${rest.join(" ")}</command-args>` });
    if (name === "/compact") record("system", { subtype: "compact_boundary" });
    const output = name === "/context" ? "Contexte utilisé : 15 100 jetons sur 200 000" : name === "/compact" ? "Compacted" : "Commande exécutée";
    record("system", { subtype: "local_command", content: `<local-command-stdout>${output}</local-command-stdout>` });
    finishLines(name, output);
  }

  async function answer(line, pictures) {
    if (line.startsWith("/")) return slash(line);
    working = { stopped: false };
    said(pictures.length ? [{ type: "text", text: line }, ...pictures] : line);
    await hook("UserPromptSubmit", { prompt: line });
    out(spinner);
    await sleep(PACE * 2);
    // Une consigne d'équipe ajoute son mode d'emploi à la suite.
    const word = line.trim().split("\n")[0].toLowerCase();
    if (working.stopped) return;
    if (word === "limite") return limit();
    if (word === "relectures") {
      const agents = path.join(folder, "subagents");
      for (const name of fs.readdirSync(agents).filter((name) => name.endsWith(".meta.json"))) {
        const meta = JSON.parse(fs.readFileSync(path.join(agents, name), "utf8"));
        fs.writeFileSync(path.join(agents, name), JSON.stringify({ ...meta, finished: true }));
      }
    }
    if (word === "écriture") {
      fs.appendFileSync(path.join(cwd, "src/horaires.ts"), "export const dimanche = [];\n");
      await stream("J'ai ajouté le dimanche aux horaires.");
    } else if (word === "question") await question();
    else if (word === "autorisation") await approval();
    else if (word === "plan") await plan();
    else if (word === "équipe") await team();
    else if (word === "longue") block({ type: "text", text: "Nous en avons déjà beaucoup parlé." }, undefined, { input_tokens: 40, cache_read_input_tokens: 211_800, cache_creation_input_tokens: 160, output_tokens: 90 });
    else if (word === "patience") {
      await sleep(8000);
      await stream("J'ai pris mon temps.");
    } else await stream(`Reçu : ${line.trim()}\n\nJe regarde cela dans le projet, sans rien modifier pour l'instant.`);
    if (working.stopped) return;
    out("\r\x1b[2K");
    await hook("Stop", { stop_hook_active: false });
    turnEnd();
  }

  function interrupt() {
    if (!working || working.stopped) return;
    working.stopped = true;
    out("\r\x1b[2K");
    record("user", { message: { role: "user", content: [{ type: "text", text: "[Request interrupted by user]" }] } });
    finishLines("Interrompu", "Que faut-il faire à la place ?");
  }

  let queue = Promise.resolve();
  function submit() {
    const [line, pictures] = [typed, images];
    typed = "";
    images = [];
    if (!line.trim()) return prompt();
    out("\n");
    queue = queue.then(() => answer(line, pictures)).then(() => {
      working = null;
      prompt();
    });
  }

  // Comme la vraie commande : un collage qui n'est que le chemin d'une image la joint au message.
  let images = [];
  let pasted = 0;
  function attach() {
    const file = typed.slice(pasted);
    const type = { ".png": "image/png", ".jpg": "image/jpeg", ".gif": "image/gif", ".webp": "image/webp" }[path.extname(file)];
    if (!type || !path.isAbsolute(file) || !fs.existsSync(file)) return;
    images.push({ type: "image", source: { type: "base64", media_type: type, data: fs.readFileSync(file, "base64") } });
    typed = `${typed.slice(0, pasted)}[Image #${images.length}]`;
  }

  let pasting = false;
  function read(data) {
    let rest = data;
    while (rest) {
      const marker = /^\x1b\[20([01])~/.exec(rest);
      if (marker) {
        pasting = marker[1] === "0";
        if (pasting) pasted = typed.length;
        else attach();
        rest = rest.slice(marker[0].length);
        continue;
      }
      // Autres séquences du terminal (flèches, couleurs demandées) : ignorées.
      const sequence = /^\x1b(\[[0-9;?]*[ -/]*[@-~]|\][^\x07\x1b]*(\x07|\x1b\\))/.exec(rest);
      if (sequence) {
        rest = rest.slice(sequence[0].length);
        continue;
      }
      const key = String.fromCodePoint(rest.codePointAt(0));
      rest = rest.slice(key.length);
      if (key === "\x03" || key === "\x04") process.exit(0);
      else if (pasting) {
        typed += key === "\r" ? "\n" : key;
        out(key === "\r" ? "\n  " : key);
      } else if (dialog) dialog.key(key);
      else if (key === "\x1b") interrupt();
      else if (working) continue;
      else if (key === "\r" || key === "\n") submit();
      else if (key === "\x7f") {
        if (typed) out("\b \b");
        typed = typed.slice(0, -1);
      } else if (key >= " ") {
        typed += key;
        out(key);
      }
    }
  }

  // Ce que la session de démonstration a déjà fait avant qu'on la regarde.
  function past() {
    const start = Date.now() - 6 * 60_000;
    let tick = 0;
    const at = () => start + ++tick * 4000;
    const file = (name) => path.join(cwd, name);
    said("Ajoute les créneaux du samedi au formulaire de réservation", at());
    text("Je lis les horaires et le formulaire existants.", at());
    for (const [name, content] of [["src/horaires.ts", 'export const heures = ["9h", "18h"];'], ["src/components/Reservation.astro", '<form method="post"></form>']]) {
      result(use("Read", { file_path: file(name) }, at()), content, { type: "text" }, {}, at());
    }
    const edit = { file_path: file("src/horaires.ts"), old_string: 'export const heures = ["9h", "18h"];', new_string: 'export const heures = ["8h30", "18h"];\nexport const samedi = ["9h", "12h"];' };
    const patch = [{ oldStart: 1, oldLines: 1, newStart: 1, newLines: 2, lines: ['-export const heures = ["9h", "18h"];', '+export const heures = ["8h30", "18h"];', '+export const samedi = ["9h", "12h"];'] }];
    result(use("Edit", edit, at()), "The file has been updated.", { filePath: edit.file_path, structuredPatch: patch }, {}, at());
    result(use("Bash", { command: "npm test", description: "Lancer les tests" }, at()), "✓ 12 tests réussis", { stdout: "✓ 12 tests réussis", interrupted: false }, {}, at());
    text("Les créneaux du samedi apparaissent dans le formulaire. Les **12 tests** passent.\n\n- ouverture à 8h30 en semaine\n- samedi de 9h à 12h", at());
    turnEnd(at());
    said("Fais aussi relire les horaires affichés et la grille des tarifs", at());
    text("Je confie les deux relectures à des sous-agents.", at());
    fs.mkdirSync(path.join(folder, "subagents"), { recursive: true });
    for (const [agent, description, target, done] of [["demohoraires", "Relire les horaires", "src/horaires.ts", true], ["demotarifs", "Relire la grille des tarifs", "src/pages/tarifs.astro", false]]) {
      const input = { description, prompt: `${description} dans ${target}.`, subagent_type: "general-purpose" };
      const id = use("Agent", input, at());
      result(id, "Async agent launched successfully.", { isAsync: true, status: "async_launched", agentId: agent, description }, {}, at());
      const lines = [{ type: "user", message: { role: "user", content: input.prompt } }];
      const step = (content) => ({ type: "assistant", message: { id: `msg_${agent}_${lines.length}`, role: "assistant", model: "claude-sonnet-5-6", content: [content], usage: { input_tokens: 900, output_tokens: 150 } } });
      lines.push(step({ type: "tool_use", id: `toolu_${agent}`, name: "Read", input: { file_path: file(target) } }));
      lines.push({ type: "user", message: { role: "user", content: [{ type: "tool_result", tool_use_id: `toolu_${agent}`, content: "lu" }] } });
      if (done) lines.push(step({ type: "text", text: "Les horaires affichés correspondent au fichier." }));
      const written = lines.map((line) => JSON.stringify({ uuid: randomUUID(), timestamp: new Date(at()).toISOString(), isSidechain: true, agentId: agent, ...line }));
      fs.writeFileSync(path.join(folder, "subagents", `agent-${agent}.jsonl`), written.join("\n") + "\n");
      fs.writeFileSync(path.join(folder, "subagents", `agent-${agent}.meta.json`), JSON.stringify({ agentType: "general-purpose", description, toolUseId: id, model: "claude-sonnet-5-6", finished: done }));
    }
    record("user", { message: { role: "user", content: "<task-notification>\n<task-id>demohoraires</task-id>\n<status>completed</status>\n</task-notification>" }, origin: { kind: "task-notification" } }, at());
    text("Les horaires sont vérifiés. La grille des tarifs est encore en cours de relecture.", at());
    turnEnd(at());
  }

  process.stdout.write("\x1b]0;✳ Créneaux du samedi\x07\x1b[?2004h");
  out(`\n  ${b}Démonstration${r} ${d}faux agent, aucune requête envoyée${r}\n\n`);
  const fresh = !fs.existsSync(journal) || !fs.readFileSync(journal, "utf8").includes('"origin"');
  if (fresh && path.basename(cwd) === "atelier-velo") {
    past();
    out(`${c}>${r} Ajoute les créneaux du samedi au formulaire de réservation\n\n`);
    out(`${g}●${r} Je lis les horaires et le formulaire existants.\n  ${d}Lecture de src/horaires.ts, src/components/Reservation.astro${r}\n\n`);
    out(`${g}●${r} Modification de ${b}src/horaires.ts${r}\n  ${red}- export const heures = ["9h", "18h"];${r}\n`);
    out(`  ${g}+ export const heures = ["8h30", "18h"];${r}\n  ${g}+ export const samedi = ["9h", "12h"];${r}\n\n`);
    out(`${g}●${r} Les créneaux du samedi apparaissent. Les tests passent.\n`);
  }
  process.stdin.setRawMode?.(true);
  process.stdin.setEncoding("utf8");
  process.stdin.on("data", read);
  process.stdin.on("end", () => process.exit(0));
  prompt();
  hook("SessionStart", { source: option("--resume") ? "resume" : "startup" });
}

// Le journal existant de la conversation, ou celui que la vraie commande créerait pour ce dossier.
function journalPath(session) {
  const projects = path.join(config, "projects");
  const known = fs.existsSync(projects) ? fs.readdirSync(projects) : [];
  const found = known.map((name) => path.join(projects, name, `${session}.jsonl`)).find((file) => fs.existsSync(file));
  if (found) return found;
  const own = path.join(projects, cwd.replace(/[^a-zA-Z0-9]/g, "-"));
  fs.mkdirSync(own, { recursive: true });
  return path.join(own, `${session}.jsonl`);
}
