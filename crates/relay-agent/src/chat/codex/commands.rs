//! Commandes « / » : ce qui part par le protocole, ce qui doit être tapé dans le terminal.

use relay_protocol::chat::ChatCommand;
use serde_json::{Value, json};

use super::items::str_of;

/// Où va un message.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Outgoing {
    /// Parti par le protocole : il n'y a plus rien à faire.
    Turn,
    /// Commande propre au terminal de Codex : à saisir dans le terminal.
    Terminal,
}

/// Menu « / » de Codex 0.180.0 : nom, description, ouvre un menu (ou ne se règle qu'au terminal).
const BUILTINS: &[(&str, &str, bool)] = &[
    ("model", "choose model and reasoning effort", true),
    ("fast", "1.5x speed, increased usage", false),
    ("presets", "run or save reusable prompts and slash commands", true),
    ("ide", "include current selection, open files, and other context from your IDE", false),
    ("permissions", "choose what Codex is allowed to do", true),
    ("keymap", "remap TUI shortcuts", true),
    ("vim", "toggle Vim mode for the composer", false),
    ("experimental", "toggle experimental features", true),
    ("approve", "approve one retry of a recent auto-review denial", false),
    ("memories", "configure memory use and generation", true),
    ("skills", "use skills to improve how Codex performs specific tasks", true),
    ("import", "import setup, this project, and recent chats from Claude Code", true),
    ("hooks", "view and manage lifecycle hooks", true),
    ("review", "review my current changes and find issues", true),
    ("rename", "rename the current thread", true),
    // Changent de conversation : le chat ne suivrait pas sans le terminal.
    ("new", "start a new chat during a conversation", true),
    ("resume", "resume a saved chat", true),
    ("fork", "fork the current chat", true),
    ("clear", "clear the terminal and start a new chat", true),
    ("worktree", "start or continue a conversation in a new worktree", true),
    ("init", "create an AGENTS.md file with instructions for Codex", false),
    ("compact", "summarize conversation to prevent hitting the context limit", false),
    ("config", "configure Codex preferences", true),
    ("recap", "summarize the current conversation now", false),
    ("plan", "switch to Plan mode", false),
    ("voice", "start or stop voice", true),
    ("goal", "use persistent mode for long-running tasks", true),
    ("persistent", "enable persistent mode", true),
    ("agents", "open the agent command center", true),
    ("side", "start a side conversation", true),
    ("copy", "copy the last response or part of it", false),
    ("export", "export the conversation as markdown", true),
    ("raw", "toggle raw scrollback mode", false),
    ("tui", "choose the TUI mode for the next launch", true),
    ("diff", "show git diff (including untracked files)", true),
    ("mention", "mention a file", true),
    ("status", "show current session configuration and token usage", true),
    ("warnings", "view retained warnings and diagnostic details", true),
    ("cd", "change the current working directory", false),
    ("pwd", "show the current working directory", false),
    ("title", "configure which items appear in the terminal title", true),
    ("statusline", "configure which items appear in the status line", true),
    ("theme", "choose a syntax highlighting theme", true),
    ("pets", "choose or hide the terminal pet", true),
    ("mcp", "list MCP tools", false),
    ("plugins", "browse plugins", true),
    ("feedback", "send logs to maintainers", true),
    ("ps", "list background terminals", false),
    ("stop", "stop all background terminals", false),
    ("subagents", "switch between this session's subagents", true),
];

/// Reconnues à la saisie mais pas proposées : elles ferment ou détruisent.
const UNLISTED: &[&str] = &["exit", "quit", "logout", "delete", "archive", "daemon", "rc"];

/// `("nom", "arguments")` d'un message qui commence par une commande.
pub(super) fn split(text: &str) -> Option<(&str, &str)> {
    let rest = text.strip_prefix('/')?;
    let (name, arguments) = rest.split_once(char::is_whitespace).unwrap_or((rest, ""));
    Some((name, arguments.trim()))
}

/// `/compact` a son équivalent dans le protocole ; les autres commandes intégrées n'en ont pas.
pub fn route(text: &str) -> Outgoing {
    let terminal = split(text).is_some_and(|(name, _)| {
        name != "compact"
            && (UNLISTED.contains(&name) || BUILTINS.iter().any(|(known, ..)| *known == name))
    });
    if terminal { Outgoing::Terminal } else { Outgoing::Turn }
}

/// Les compétences activées, telles que `skills/list` les donne : (nom, description, chemin).
pub(super) fn skills(result: &Value) -> Vec<(String, Option<String>, String)> {
    let entries = result.get("data").and_then(Value::as_array).map(Vec::as_slice);
    entries
        .unwrap_or_default()
        .iter()
        .filter_map(|entry| entry.get("skills")?.as_array())
        .flatten()
        .filter(|skill| skill.get("enabled").and_then(Value::as_bool) != Some(false))
        .filter_map(|skill| {
            let description = str_of(skill, "shortDescription")
                .or_else(|| str_of(skill, "description"))
                .map(str::to_owned);
            Some((
                str_of(skill, "name")?.to_owned(),
                description,
                str_of(skill, "path")?.to_owned(),
            ))
        })
        .collect()
}

pub(super) fn list(skills: Vec<(String, Option<String>, String)>) -> Vec<ChatCommand> {
    let builtin = BUILTINS.iter().map(|(name, description, terminal)| ChatCommand {
        name: (*name).to_owned(),
        description: Some((*description).to_owned()),
        argument_hint: None,
        terminal: *terminal,
    });
    let skills = skills
        .into_iter()
        // Une commande intégrée de même nom l'emporte.
        .filter(|(name, ..)| !BUILTINS.iter().any(|(known, ..)| known == name))
        .map(|(name, description, _)| ChatCommand {
            name,
            description,
            argument_hint: None,
            terminal: false,
        });
    builtin.chain(skills).collect()
}

/// L'entrée d'un tour : `/compétence` devient `$compétence`, comme dans le terminal, et chaque
/// compétence citée est jointe.
pub(super) fn input(
    text: &str,
    skills: &[(String, Option<String>, String)],
    images: &[String],
) -> Value {
    let known = |name: &str| skills.iter().find(|(skill, ..)| skill == name);
    let text = match split(text) {
        Some((name, arguments)) if known(name).is_some() => {
            format!("${name} {arguments}").trim_end().to_owned()
        }
        _ => text.to_owned(),
    };
    let mut input: Vec<_> =
        images.iter().map(|path| json!({"type": "localImage", "path": path})).collect();
    if !text.is_empty() {
        input.push(json!({"type": "text", "text": text}));
    }
    for word in text.split_whitespace() {
        if let Some((name, _, path)) = word.strip_prefix('$').and_then(known) {
            input.push(json!({"type": "skill", "name": name, "path": path}));
        }
    }
    Value::Array(input)
}
