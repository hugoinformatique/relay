//! Un `item` du protocole de Codex, traduit en élément du fil.

use std::path::Path;

use relay_protocol::chat::{ChatContent, ChatTool, FileChange, NoticeKind, ToolAction, ToolState};
use relay_protocol::history::Speaker;
use serde_json::Value;

const MAX_OUTPUT: usize = 16 * 1024;
const MAX_PATCH: usize = 64 * 1024;
const MAX_FILES: usize = 50;
const MAX_SUBJECT: usize = 2048;

pub(super) fn str_of<'a>(value: &'a Value, key: &str) -> Option<&'a str> {
    value.get(key).and_then(Value::as_str)
}

/// Coupe sur une frontière de caractère ; dit si quelque chose manque.
pub(super) fn clip(text: &str, max: usize) -> (String, bool) {
    if text.len() <= max {
        return (text.to_owned(), false);
    }
    let mut end = max;
    while !text.is_char_boundary(end) {
        end -= 1;
    }
    (text[..end].to_owned(), true)
}

pub(super) fn tool(name: &str, action: ToolAction, state: ToolState) -> ChatTool {
    ChatTool {
        name: name.to_owned(),
        action,
        state,
        title: None,
        subject: None,
        output: None,
        output_truncated: false,
        duration_ms: None,
        files: Vec::new(),
        agent_id: None,
        tasks: Vec::new(),
        answers: Vec::new(),
    }
}

pub(super) fn set_output(tool: &mut ChatTool, text: &str) {
    if !text.is_empty() {
        let (output, truncated) = clip(text, MAX_OUTPUT);
        (tool.output, tool.output_truncated) = (Some(output), truncated);
    }
}

pub(super) fn append_output(tool: &mut ChatTool, more: &str) {
    if !tool.output_truncated {
        let mut text = tool.output.take().unwrap_or_default();
        text.push_str(more);
        set_output(tool, &text);
    }
}

/// `inProgress` d'un tour terminé : l'appel n'a jamais abouti.
fn state(item: &Value, live: bool) -> ToolState {
    match str_of(item, "status") {
        Some("inProgress") if live => ToolState::Running,
        Some("inProgress" | "interrupted") => ToolState::Stopped,
        Some("failed") => ToolState::Failed,
        Some("declined") => ToolState::Denied,
        Some(_) => ToolState::Done,
        None if live && item.get("completedAtMs").is_none_or(Value::is_null) => ToolState::Running,
        None => ToolState::Done,
    }
}

pub(super) fn relative(path: &str, cwd: &Path) -> String {
    Path::new(path)
        .strip_prefix(cwd)
        .ok()
        .and_then(Path::to_str)
        .filter(|inside| !inside.is_empty())
        .unwrap_or(path)
        .to_owned()
}

/// La commande sans l'enveloppe `/bin/bash -lc '…'` que Codex ajoute.
pub(super) fn shell_command(command: &str) -> String {
    let inner = [" -lc ", " -c "].iter().find_map(|flag| {
        let (shell, rest) = command.split_once(flag)?;
        let is_shell = !shell.contains(' ') && shell.ends_with("sh");
        is_shell.then_some(rest)
    });
    let text = match inner {
        Some(quoted) if quoted.len() > 1 && quoted.starts_with('\'') && quoted.ends_with('\'') => {
            quoted[1..quoted.len() - 1].replace("'\\''", "'")
        }
        Some(quoted) if quoted.len() > 1 && quoted.starts_with('"') && quoted.ends_with('"') => {
            quoted[1..quoted.len() - 1].replace("\\\"", "\"")
        }
        Some(bare) => bare.to_owned(),
        None => command.to_owned(),
    };
    clip(&text, MAX_SUBJECT).0
}

fn command_action(item: &Value) -> ToolAction {
    let kinds: Vec<&str> = item
        .get("commandActions")
        .and_then(Value::as_array)
        .map(|actions| actions.iter().filter_map(|action| str_of(action, "type")).collect())
        .unwrap_or_default();
    if !kinds.is_empty() && kinds.iter().all(|kind| *kind == "read") {
        ToolAction::Read
    } else if !kinds.is_empty() && kinds.iter().all(|kind| matches!(*kind, "search" | "listFiles"))
    {
        ToolAction::Search
    } else {
        ToolAction::Command
    }
}

/// Un ajout ou une suppression arrivent sans marques : le contenu entier tient lieu de morceau.
fn file_change(change: &Value, cwd: &Path) -> Option<FileChange> {
    let kind = change.get("kind")?;
    let path = str_of(kind, "move_path").or_else(|| str_of(change, "path"))?;
    let diff = str_of(change, "diff").unwrap_or_default();
    let whole = |sign: char, header: fn(usize) -> String| {
        let count = diff.lines().count();
        let mut patch = if count == 0 { String::new() } else { header(count) };
        for line in diff.lines() {
            patch.push(sign);
            patch.push_str(line);
            patch.push('\n');
        }
        patch
    };
    let patch = match str_of(kind, "type") {
        Some("add") => whole('+', |count| format!("@@ -0,0 +1,{count} @@\n")),
        Some("delete") => whole('-', |count| format!("@@ -1,{count} +0,0 @@\n")),
        // Les en-têtes de fichier éventuels précèdent le premier morceau.
        _ => diff.find("@@").map_or_else(String::new, |start| diff[start..].to_owned()),
    };
    let lines = |sign: char| {
        let count = patch.lines().filter(|line| line.starts_with(sign)).count();
        u32::try_from(count).unwrap_or(u32::MAX)
    };
    let (added, removed) = (lines('+'), lines('-'));
    let (patch, truncated) = clip(&patch, MAX_PATCH);
    Some(FileChange { path: relative(path, cwd), added, removed, patch, truncated })
}

pub(super) fn file_changes(changes: &Value, cwd: &Path) -> Vec<FileChange> {
    let changes = changes.as_array().map(Vec::as_slice).unwrap_or_default();
    changes.iter().take(MAX_FILES).filter_map(|change| file_change(change, cwd)).collect()
}

/// Les textes d'une liste de blocs `{type, text}`.
fn texts(blocks: Option<&Value>) -> String {
    let blocks = blocks.and_then(Value::as_array).map(Vec::as_slice).unwrap_or_default();
    blocks.iter().filter_map(|block| str_of(block, "text")).collect::<Vec<_>>().join("\n")
}

fn user(item: &Value) -> ChatContent {
    let blocks = item.get("content").and_then(Value::as_array).map(Vec::as_slice);
    let images = blocks
        .unwrap_or_default()
        .iter()
        .filter(|block| matches!(str_of(block, "type"), Some("image" | "localImage")))
        .count();
    let images = u32::try_from(images).unwrap_or(u32::MAX);
    ChatContent::User { text: texts(item.get("content")), images }
}

/// Message d'une ligne de journal (`rollout`). Seuls les événements sont lus : les `response_item`
/// portent aussi les contextes que Codex injecte au nom de l'utilisateur.
pub fn said(line: &Value) -> Option<(Speaker, String)> {
    let payload = line.get("payload").filter(|_| str_of(line, "type") == Some("event_msg"))?;
    let (speaker, text) = match str_of(payload, "type")? {
        "user_message" => (Speaker::User, str_of(payload, "message")?.to_owned()),
        "agent_message" => (Speaker::Assistant, str_of(payload, "message")?.to_owned()),
        "item_completed" => {
            let item = payload.get("item")?;
            let speaker = match str_of(item, "type")? {
                "UserMessage" => Speaker::User,
                "AgentMessage" => Speaker::Assistant,
                _ => return None,
            };
            (speaker, texts(item.get("content")))
        }
        _ => return None,
    };
    let text = text.trim();
    let injected = speaker == Speaker::User
        && ["<environment_context", "<user_instructions"].iter().any(|tag| text.starts_with(tag));
    (!injected && !text.is_empty()).then(|| (speaker, text.to_owned()))
}

/// `live` : le tour de l'élément est en cours. `None` : rien à montrer.
pub(super) fn content(item: &Value, cwd: &Path, live: bool) -> Option<ChatContent> {
    let text = |key: &str| str_of(item, key).unwrap_or_default().to_owned();
    let streaming = live && item.get("completedAtMs").is_none_or(Value::is_null);
    let mut call = match str_of(item, "type")? {
        "userMessage" => return Some(user(item)),
        "agentMessage" | "plan" => {
            let text = text("text");
            return (!text.is_empty() || streaming)
                .then_some(ChatContent::Assistant { text, streaming });
        }
        "exitedReviewMode" => {
            return Some(ChatContent::Assistant { text: text("review"), streaming: false });
        }
        "enteredReviewMode" => {
            let text = Some("/review".to_owned());
            return Some(ChatContent::Notice { kind: NoticeKind::Command, text });
        }
        "contextCompaction" => {
            return Some(ChatContent::Notice { kind: NoticeKind::Compacted, text: None });
        }
        "reasoning" => {
            let parts = item.get("summary").and_then(Value::as_array)?;
            let text = parts.iter().filter_map(Value::as_str).collect::<Vec<_>>().join("\n\n");
            return (!text.is_empty()).then_some(ChatContent::Reasoning { text });
        }
        "commandExecution" => {
            let mut call = tool("shell", command_action(item), state(item, live));
            call.subject = str_of(item, "command").map(shell_command);
            set_output(&mut call, str_of(item, "aggregatedOutput").unwrap_or_default());
            call
        }
        "fileChange" => {
            let mut call = tool("apply_patch", ToolAction::Edit, state(item, live));
            call.files = file_changes(item.get("changes")?, cwd);
            call.subject = call.files.first().map(|file| file.path.clone());
            call
        }
        "mcpToolCall" => {
            let (server, name) = (text("server"), text("tool"));
            let full = format!("mcp__{server}__{name}");
            let mut call = tool(&full, ToolAction::Mcp, state(item, live));
            call.subject = Some(name);
            let error = item.get("error").and_then(|error| str_of(error, "message"));
            let result = texts(item.get("result").and_then(|result| result.get("content")));
            set_output(&mut call, error.unwrap_or(&result));
            call
        }
        "dynamicToolCall" => {
            let mut call = tool(&text("tool"), ToolAction::Other, state(item, live));
            set_output(&mut call, &texts(item.get("contentItems")));
            call
        }
        // Ancienne forme des sous-agents (`multi_agent`).
        "collabAgentToolCall" => {
            let name = text("tool");
            let mut call = tool(&name, ToolAction::Agent, state(item, live));
            call.subject = str_of(item, "prompt").map(|prompt| clip(prompt, MAX_SUBJECT).0);
            call.agent_id = item
                .get("receiverThreadIds")
                .and_then(|ids| ids.get(0))
                .and_then(Value::as_str)
                .map(str::to_owned);
            call
        }
        "subAgentActivity" => {
            // La fin et les échanges mettent à jour l'appel de départ : voir `state.rs`.
            if str_of(item, "kind") != Some("started") {
                return None;
            }
            let mut call = tool("spawn_agent", ToolAction::Agent, ToolState::Running);
            call.subject = str_of(item, "agentPath").map(str::to_owned);
            call.agent_id = str_of(item, "agentThreadId").map(str::to_owned);
            call
        }
        "webSearch" => {
            let mut call = tool("web_search", ToolAction::Web, state(item, live));
            let action = item.get("action");
            let subject = str_of(item, "query")
                .filter(|query| !query.is_empty())
                .or_else(|| action.and_then(|action| str_of(action, "url")));
            call.subject = subject.map(str::to_owned);
            call
        }
        "imageView" => {
            let mut call = tool("view_image", ToolAction::Read, state(item, live));
            call.subject = str_of(item, "path").map(|path| relative(path, cwd));
            call
        }
        "imageGeneration" => tool("image_generation", ToolAction::Other, state(item, live)),
        // `hookPrompt`, `functionCallOutput`, `sleep` et les types à venir.
        _ => return None,
    };
    call.duration_ms = item.get("durationMs").and_then(Value::as_u64);
    Some(ChatContent::Tool(call))
}
