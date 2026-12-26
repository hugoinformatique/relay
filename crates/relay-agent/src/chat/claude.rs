//! Journal d'une conversation Claude Code, traduit en fil.
//!
//! Une ligne par bloc, écrite au fil de l'eau. Tout ce qui n'est pas reconnu est ignoré.

pub mod agents;
pub mod commands;
pub mod requests;
pub mod tail;
pub mod tools;

use std::collections::{BTreeMap, HashMap, VecDeque};
use std::path::{Path, PathBuf};

use relay_protocol::chat::{
    ChatContent, ChatTask, ChatTool, NoticeKind, TaskState, ToolAction, ToolState,
};
use relay_protocol::history::Speaker;
use relay_protocol::usage::TokenUsage;
use serde_json::Value;

use self::tail::Tail;
use self::tools::{plain, without_block};
use super::thread::Thread;
use crate::util::cut;

const TEXT_LIMIT: usize = 100_000;
/// Réponses gardées pour reconnaître un texte en cours arrivé après sa ligne du journal.
const RECENT: usize = 8;

/// Réponse en train de s'écrire, telle que le hook `MessageDisplay` la donne.
#[derive(Debug, Default)]
pub struct Live {
    pub message: String,
    pub parts: BTreeMap<u64, String>,
    pub done: bool,
}

impl Live {
    pub fn id(&self) -> String {
        format!("live:{}", self.message)
    }

    /// Lignes reçues dans l'ordre : un appel plus lent ne doit pas laisser de trou.
    pub fn text(&self) -> String {
        let ordered = self.parts.iter().zip(0..).take_while(|((index, _), next)| **index == *next);
        ordered.map(|((_, part), _)| part.as_str()).collect()
    }
}

/// Appel d'outil vu dans le journal.
#[derive(Debug)]
pub struct Call {
    pub id: String,
    pub name: String,
    pub input: Value,
    pub tool: ChatTool,
    pub done: bool,
    at_ms: Option<i64>,
}

#[derive(Debug)]
pub struct Parser {
    cwd: PathBuf,
    calls: Vec<Call>,
    index: HashMap<String, usize>,
    tasks: Vec<(String, ChatTask)>,
    queued: VecDeque<(String, String)>,
    queue_count: u64,
    recent: VecDeque<String>,
    /// Jetons par message du modèle : une ligne par bloc répète le même compte.
    usage: HashMap<String, TokenUsage>,
    /// Fins annoncées des sous-agents lancés en tâche de fond.
    pub endings: HashMap<String, ToolState>,
    /// Ce que les dernières lignes disent de l'activité ; repris par l'appelant.
    pub busy: Option<bool>,
    pub model: Option<String>,
    pub first_at_ms: Option<i64>,
    pub last_at_ms: Option<i64>,
    pub activity: Option<String>,
}

/// Un journal suivi et le fil qu'il remplit.
#[derive(Debug)]
pub struct Journal {
    pub tail: Tail,
    pub parser: Parser,
    pub thread: Thread,
}

impl Journal {
    pub fn new(path: PathBuf, cwd: &Path) -> Self {
        Self { tail: Tail::new(path), parser: Parser::new(cwd), thread: Thread::default() }
    }

    pub fn read(&mut self, live: &mut Vec<Live>) {
        for line in self.tail.read() {
            self.parser.line(&line, &mut self.thread, live);
        }
    }
}

fn time(record: &Value) -> Option<i64> {
    let text = record["timestamp"].as_str()?;
    Some(text.parse::<jiff::Timestamp>().ok()?.as_millisecond())
}

/// Contenu d'une balise `<tag>…</tag>`.
fn tagged<'a>(text: &'a str, tag: &str) -> Option<&'a str> {
    let start = text.find(&format!("<{tag}>"))? + tag.len() + 2;
    let end = text[start..].find(&format!("</{tag}>"))?;
    Some(&text[start..start + end])
}

/// Ce que l'utilisateur a écrit, sans ce que l'outil ajoute autour d'un collage.
fn written(text: &str) -> String {
    let text = without_block(text, "system-reminder");
    let mut out = String::with_capacity(text.len());
    let mut rest = text.as_str();
    while let Some(start) = rest.find('<') {
        out.push_str(&rest[..start]);
        rest = &rest[start..];
        let tag = rest.starts_with("<pasted_content") || rest.starts_with("</pasted_content");
        match rest.find('>').filter(|_| tag) {
            Some(end) => rest = &rest[end + 1..],
            None => {
                out.push('<');
                rest = &rest[1..];
            }
        }
    }
    out.push_str(rest);
    cut(out.trim(), TEXT_LIMIT).0
}

/// Texte d'un message, qu'il soit écrit d'un bloc ou de plusieurs.
fn content_text(content: &Value) -> String {
    content.as_str().map_or_else(
        || {
            let blocks = content.as_array().into_iter().flatten();
            blocks.filter_map(|block| block["text"].as_str()).collect::<Vec<_>>().join("\n")
        },
        str::to_owned,
    )
}

/// Ce que l'utilisateur a écrit ou ce que l'outil a répondu sur cette ligne, et rien d'autre : ni
/// sorties d'outils, ni raisonnement, ni sous-agents, ni ce que l'outil ajoute de lui-même. Sert à
/// relire les conversations passées.
pub fn said(record: &Value) -> Option<(Speaker, String)> {
    let skipped = ["isSidechain", "isMeta", "isCompactSummary", "isApiErrorMessage"];
    if skipped.iter().any(|flag| record[*flag] == true) {
        return None;
    }
    let message = &record["message"];
    let (speaker, text) = match record["type"].as_str()? {
        "user" => {
            let content = &message["content"];
            let blocks = content.as_array().map(Vec::as_slice).unwrap_or_default();
            // Une notification de tâche ou un message d'un autre agent n'est pas de l'utilisateur.
            let foreign = record["origin"]["kind"].as_str().is_some_and(|kind| kind != "human");
            if foreign || blocks.iter().any(|block| block["type"] == "tool_result") {
                return None;
            }
            let text = content_text(content);
            let added = [
                "<task-notification>",
                "[Request interrupted by user",
                "<command-",
                "<bash-",
                "<local-command-",
            ];
            if added.iter().any(|start| text.starts_with(start)) {
                return None;
            }
            let images = blocks.iter().any(|block| block["type"] == "image");
            let text = written(&text);
            (Speaker::User, if images { without_marks(&text).0 } else { text })
        }
        "attachment" => {
            let attachment = &record["attachment"];
            if attachment["type"] != "queued_command" || attachment["origin"]["kind"] != "human" {
                return None;
            }
            let text = written(&tools::result_text(&attachment["prompt"]));
            (Speaker::User, without_marks(&text).0)
        }
        "assistant" => {
            // `<synthetic>` : réponse fabriquée par la CLI.
            if message["model"].as_str().is_some_and(|model| model.starts_with('<')) {
                return None;
            }
            (Speaker::Assistant, content_text(&message["content"]).trim().to_owned())
        }
        _ => return None,
    };
    (!text.is_empty()).then_some((speaker, text))
}

/// Texte sans les repères `[Image #1]` que l'outil y laisse, et leur nombre : le fil compte les
/// images à part.
fn without_marks(text: &str) -> (String, u32) {
    let (mut out, mut rest, mut count) = (String::with_capacity(text.len()), text, 0);
    while let Some(start) = rest.find("[Image #") {
        let after = &rest[start + "[Image #".len()..];
        let digits = after.bytes().take_while(u8::is_ascii_digit).count();
        out.push_str(&rest[..start]);
        if digits > 0 && after[digits..].starts_with(']') {
            count += 1;
            rest = after[digits + 1..].strip_prefix(' ').unwrap_or(&after[digits + 1..]);
        } else {
            out.push_str("[Image #");
            rest = after;
        }
    }
    out.push_str(rest);
    (out.trim().to_owned(), count)
}

impl Parser {
    pub fn new(cwd: &Path) -> Self {
        Self {
            cwd: cwd.to_path_buf(),
            calls: Vec::new(),
            index: HashMap::new(),
            tasks: Vec::new(),
            queued: VecDeque::new(),
            queue_count: 0,
            recent: VecDeque::new(),
            usage: HashMap::new(),
            endings: HashMap::new(),
            busy: None,
            model: None,
            first_at_ms: None,
            last_at_ms: None,
            activity: None,
        }
    }

    pub fn calls(&self) -> &[Call] {
        &self.calls
    }

    pub fn tokens(&self) -> Option<TokenUsage> {
        let sum = |mut total: TokenUsage, one: &TokenUsage| {
            total.input += one.input;
            total.cache_read += one.cache_read;
            total.cache_write += one.cache_write;
            total.output += one.output;
            total
        };
        (!self.usage.is_empty()).then(|| self.usage.values().fold(TokenUsage::default(), sum))
    }

    /// Vrai si ce texte est déjà dans le fil : le hook est arrivé après le journal.
    pub fn knows(&self, text: &str) -> bool {
        let text = text.trim();
        !text.is_empty() && self.recent.iter().any(|known| known.starts_with(text))
    }

    pub fn line(&mut self, record: &Value, thread: &mut Thread, live: &mut Vec<Live>) {
        let at = time(record);
        if let Some(at) = at {
            self.first_at_ms.get_or_insert(at);
            self.last_at_ms = Some(at);
        }
        match record["type"].as_str() {
            Some("user") => self.user(record, at, thread),
            Some("assistant") => self.assistant(record, at, thread, live),
            Some("system") => self.system(record, at, thread),
            Some("attachment") => self.attachment(record, at, thread),
            Some("queue-operation") => self.queue(record, at, thread),
            _ => {}
        }
    }

    fn notice(record: &Value, at: Option<i64>, thread: &mut Thread, kind: NoticeKind, text: &str) {
        let Some(id) = record["uuid"].as_str() else { return };
        let text = cut(plain(text).trim(), TEXT_LIMIT).0;
        let content = ChatContent::Notice { kind, text: (!text.is_empty()).then_some(text) };
        thread.put(id, at, content);
    }

    /// Commande « / » ou « ! » et sa réponse. `false` si ce texte n'en est pas une.
    fn command(record: &Value, at: Option<i64>, thread: &mut Thread, text: &str) -> bool {
        if let Some(name) = tagged(text, "command-name") {
            let arguments = tagged(text, "command-args").unwrap_or_default();
            let command = format!("{name} {arguments}");
            Self::notice(record, at, thread, NoticeKind::Command, &command);
        } else if let Some(command) = tagged(text, "bash-input") {
            Self::notice(record, at, thread, NoticeKind::Command, &format!("!{command}"));
        } else if let Some(output) = tagged(text, "local-command-stdout") {
            let output = plain(output);
            // Le compactage a déjà son avis, et un résultat vide n'apprend rien.
            if !output.trim().is_empty() && !output.trim().starts_with("Compacted") {
                Self::notice(record, at, thread, NoticeKind::Output, &output);
            }
        } else if text.starts_with("<bash-stdout>") {
            let parts = [tagged(text, "bash-stdout"), tagged(text, "bash-stderr")];
            let output: String = parts.into_iter().flatten().collect();
            Self::notice(record, at, thread, NoticeKind::Output, &output);
        } else {
            return false;
        }
        true
    }

    fn user(&mut self, record: &Value, at: Option<i64>, thread: &mut Thread) {
        if record["isMeta"] == true || record["isCompactSummary"] == true {
            return;
        }
        let content = &record["message"]["content"];
        let blocks = content.as_array().map(Vec::as_slice).unwrap_or_default();
        let mut results = blocks.iter().filter(|block| block["type"] == "tool_result").peekable();
        if results.peek().is_some() {
            for block in results {
                self.result(record, block, at, thread);
            }
            return;
        }
        let text = content_text(content);
        if record["origin"]["kind"] == "task-notification"
            || text.starts_with("<task-notification>")
        {
            self.ending(&text);
            self.busy = Some(true);
            return;
        }
        if text.starts_with("[Request interrupted by user") {
            self.stop_calls(at, thread);
            self.busy = Some(false);
            Self::notice(record, at, thread, NoticeKind::Interrupted, "");
            return;
        }
        if Self::command(record, at, thread, &text) {
            return;
        }
        let images = blocks.iter().filter(|block| block["type"] == "image").count();
        let mut text = written(&text);
        if images > 0 {
            text = without_marks(&text).0;
        }
        let Some(id) = record["uuid"].as_str() else { return };
        if text.is_empty() && images == 0 {
            return;
        }
        self.busy = Some(true);
        let images = u32::try_from(images).unwrap_or(u32::MAX);
        thread.put(id, at, ChatContent::User { text, images });
    }

    fn assistant(
        &mut self,
        record: &Value,
        at: Option<i64>,
        thread: &mut Thread,
        live: &mut Vec<Live>,
    ) {
        let message = &record["message"];
        let blocks = message["content"].as_array().map(Vec::as_slice).unwrap_or_default();
        if record["isApiErrorMessage"] == true {
            let text = blocks.iter().find_map(|block| block["text"].as_str()).unwrap_or_default();
            self.busy = Some(false);
            Self::notice(record, at, thread, NoticeKind::Error, text);
            return;
        }
        if let Some(model) = message["model"].as_str().filter(|model| !model.starts_with('<')) {
            self.model = Some(model.to_owned());
        }
        if let Some(id) = message["id"].as_str()
            && message["usage"].is_object()
        {
            let count = |key: &str| message["usage"][key].as_u64().unwrap_or(0);
            let usage = TokenUsage {
                input: count("input_tokens"),
                cache_read: count("cache_read_input_tokens"),
                cache_write: count("cache_creation_input_tokens"),
                output: count("output_tokens"),
            };
            self.usage.insert(id.to_owned(), usage);
        }
        let Some(uuid) = record["uuid"].as_str() else { return };
        for (position, block) in blocks.iter().enumerate() {
            let id = format!("{uuid}:{position}");
            match block["type"].as_str() {
                Some("text") => {
                    let text = block["text"].as_str().unwrap_or_default().trim();
                    if text.is_empty() {
                        continue;
                    }
                    // Le texte définitif prend la place du provisoire.
                    let shown = live.iter().position(|one| {
                        let so_far = one.text();
                        !so_far.trim().is_empty() && text.starts_with(so_far.trim())
                    });
                    let id = shown.map_or(id, |index| live.remove(index).id());
                    self.recent.push_back(text.to_owned());
                    if self.recent.len() > RECENT {
                        self.recent.pop_front();
                    }
                    let text = cut(text, TEXT_LIMIT).0;
                    thread.put(&id, at, ChatContent::Assistant { text, streaming: false });
                }
                Some("thinking") => {
                    let text = block["thinking"].as_str().unwrap_or_default().trim();
                    if !text.is_empty() {
                        let text = cut(text, TEXT_LIMIT).0;
                        thread.put(&id, at, ChatContent::Reasoning { text });
                    }
                }
                Some("tool_use") => self.tool_use(block, at, thread),
                _ => {}
            }
        }
    }

    fn tool_use(&mut self, block: &Value, at: Option<i64>, thread: &mut Thread) {
        let (Some(id), Some(name)) = (block["id"].as_str(), block["name"].as_str()) else { return };
        let input = block["input"].clone();
        let mut tool = tools::call(name, &input, &self.cwd);
        if name == "TodoWrite" {
            self.tasks = todos(&input);
        }
        if tool.action == ToolAction::Tasks {
            tool.tasks = self.task_list();
        }
        let words = tool.title.as_deref().or(tool.subject.as_deref()).unwrap_or(name);
        self.activity = Some(cut(words.lines().next().unwrap_or_default(), 160).0);
        thread.put(id, at, ChatContent::Tool(tool.clone()));
        let call =
            Call { id: id.to_owned(), name: name.to_owned(), input, tool, done: false, at_ms: at };
        self.index.insert(call.id.clone(), self.calls.len());
        self.calls.push(call);
    }

    fn result(&mut self, record: &Value, block: &Value, at: Option<i64>, thread: &mut Thread) {
        let Some(id) = block["tool_use_id"].as_str() else { return };
        let Some(&index) = self.index.get(id) else { return };
        let details = &record["toolUseResult"];
        self.task_result(index, details);
        let tasks = self.task_list();
        let call = &mut self.calls[index];
        call.done = true;
        tools::finish(&mut call.tool, &call.input, block, record, &self.cwd);
        call.tool.duration_ms =
            call.at_ms.zip(at).and_then(|(from, to)| (to - from).try_into().ok());
        if call.tool.action == ToolAction::Tasks {
            call.tool.tasks = tasks;
        }
        if call.tool.action == ToolAction::Agent {
            call.tool.agent_id = details["agentId"].as_str().map(str::to_owned);
            // Lancé en tâche de fond : il travaille encore.
            if details["isAsync"] == true {
                let ending = call.tool.agent_id.as_ref().and_then(|agent| self.endings.get(agent));
                call.tool.state = ending.copied().unwrap_or(ToolState::Running);
                call.tool.output = None;
                call.tool.duration_ms = None;
            }
        }
        thread.put(&call.id, call.at_ms, ChatContent::Tool(call.tool.clone()));
    }

    /// Fin d'un sous-agent : l'avis destiné au modèle ne s'affiche pas, son état oui.
    fn ending(&mut self, text: &str) {
        let Some(agent) = tagged(text, "task-id") else { return };
        let state = match tagged(text, "status") {
            Some("completed") => ToolState::Done,
            Some("failed") => ToolState::Failed,
            _ => ToolState::Stopped,
        };
        self.endings.insert(agent.to_owned(), state);
    }

    /// Recopie l'état des sous-agents dans les appels qui les ont lancés.
    pub fn settle_agent(&mut self, agent: &str, state: ToolState, thread: &mut Thread) {
        let call = self.calls.iter_mut().find(|call| call.tool.agent_id.as_deref() == Some(agent));
        if let Some(call) = call
            && call.tool.state != state
        {
            call.tool.state = state;
            thread.put(&call.id, call.at_ms, ChatContent::Tool(call.tool.clone()));
        }
    }

    /// Le tour est fini ou interrompu : ce qui n'a pas de résultat n'en aura pas.
    pub fn stop_calls(&mut self, at: Option<i64>, thread: &mut Thread) {
        for call in &mut self.calls {
            if !call.done && call.tool.state == ToolState::Running {
                call.tool.state = ToolState::Stopped;
                call.done = true;
                thread.put(&call.id, at, ChatContent::Tool(call.tool.clone()));
            }
        }
    }

    fn system(&mut self, record: &Value, at: Option<i64>, thread: &mut Thread) {
        let content = record["content"].as_str().unwrap_or_default();
        match record["subtype"].as_str() {
            Some("turn_duration") => self.busy = Some(false),
            Some("compact_boundary") => {
                Self::notice(record, at, thread, NoticeKind::Compacted, "");
            }
            Some("local_command") => {
                Self::command(record, at, thread, content);
            }
            Some("informational") if content.starts_with("Unknown ") => {
                Self::notice(record, at, thread, NoticeKind::Output, content);
            }
            _ => {}
        }
    }

    /// Message écrit pendant le travail, remis au modèle en cours de tour.
    fn attachment(&mut self, record: &Value, at: Option<i64>, thread: &mut Thread) {
        let attachment = &record["attachment"];
        if attachment["type"] != "queued_command" || attachment["origin"]["kind"] != "human" {
            return;
        }
        let text = written(&tools::result_text(&attachment["prompt"]));
        let (text, images) = without_marks(&text);
        if let Some(id) = record["uuid"].as_str().filter(|_| !text.is_empty() || images > 0) {
            thread.put(id, at, ChatContent::User { text, images });
        }
    }

    /// File d'attente : un message envoyé pendant le travail se voit dès maintenant.
    fn queue(&mut self, record: &Value, at: Option<i64>, thread: &mut Thread) {
        let content = record["content"].as_str();
        match record["operation"].as_str() {
            Some("enqueue") => {
                let Some(content) = content.filter(|text| !text.starts_with('<')) else { return };
                self.queue_count += 1;
                let id = format!("queued:{}", self.queue_count);
                let (text, images) = without_marks(&written(content));
                thread.put(&id, at, ChatContent::User { text, images });
                self.queued.push_back((id, content.to_owned()));
            }
            Some("remove" | "dequeue" | "popAll") => {
                let found = self
                    .queued
                    .iter()
                    .position(|(_, queued)| content.is_none_or(|content| content == queued));
                if let Some((id, _)) = found.and_then(|index| self.queued.remove(index)) {
                    thread.remove(&id);
                }
            }
            _ => {}
        }
    }

    fn task_list(&self) -> Vec<ChatTask> {
        self.tasks.iter().map(|(_, task)| task.clone()).collect()
    }

    /// `TaskCreate` donne l'identifiant dans son résultat, `TaskUpdate` s'en sert.
    fn task_result(&mut self, index: usize, details: &Value) {
        let call = &self.calls[index];
        let text = |value: &Value| {
            value.as_str().map(str::to_owned).or_else(|| value.as_u64().map(|id| id.to_string()))
        };
        match call.name.as_str() {
            "TaskCreate" => {
                let id = text(&details["task"]["id"]);
                if let (Some(id), Some(label)) = (id, call.input["subject"].as_str()) {
                    let task = ChatTask { label: label.to_owned(), state: TaskState::Pending };
                    self.tasks.retain(|(known, _)| *known != id);
                    self.tasks.push((id, task));
                }
            }
            "TaskUpdate" => {
                let Some(id) = text(&call.input["taskId"]) else { return };
                if call.input["status"] == "deleted" {
                    self.tasks.retain(|(known, _)| *known != id);
                } else if let Some((_, task)) =
                    self.tasks.iter_mut().find(|(known, _)| *known == id)
                {
                    if let Some(label) = call.input["subject"].as_str() {
                        task.label = label.to_owned();
                    }
                    if let Some(state) = task_state(&call.input["status"]) {
                        task.state = state;
                    }
                }
            }
            _ => {}
        }
    }
}

fn task_state(status: &Value) -> Option<TaskState> {
    match status.as_str()? {
        "pending" => Some(TaskState::Pending),
        "in_progress" => Some(TaskState::Active),
        "completed" => Some(TaskState::Done),
        _ => None,
    }
}

fn todos(input: &Value) -> Vec<(String, ChatTask)> {
    let todos = input["todos"].as_array().into_iter().flatten();
    let task = |(index, todo): (usize, &Value)| {
        let label = todo["content"].as_str()?.to_owned();
        let state = task_state(&todo["status"]).unwrap_or(TaskState::Pending);
        Some((index.to_string(), ChatTask { label, state }))
    };
    todos.enumerate().filter_map(task).collect()
}

/// Journal d'une conversation, quel que soit le nom que l'outil a donné au dossier du projet.
pub fn transcript(config_dir: &Path, conversation: &str) -> Option<PathBuf> {
    let name = format!("{conversation}.jsonl");
    let projects = std::fs::read_dir(config_dir.join("projects")).ok()?.flatten();
    projects.map(|project| project.path().join(&name)).find(|path| path.is_file())
}

#[cfg(test)]
mod tests;
