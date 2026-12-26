//! Conversations passées de Claude Code et de Codex, tous comptes confondus : la recherche dans
//! toutes, la réouverture de l'une d'elles et le résumé d'une journée. Les journaux sont lus en flux ;
//! un message est ce que le fil montre comme tel, rien d'autre.

mod digest;
mod fold;
mod open;
mod search;
#[cfg(test)]
mod tests;

use std::collections::HashMap;
use std::fs::File;
use std::io::{self, BufReader};
use std::ops::ControlFlow;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, PoisonError};

use relay_protocol::history::Speaker;
use relay_protocol::sessions::SessionKind;
use relay_protocol::tools::ToolId;
use serde_json::Value;

pub use digest::digest;
pub use open::open;
pub use search::search;

use crate::accounts::AccountRef;
use crate::chat::{claude, codex};
use crate::usage::{journals, next_line};
use crate::util;

/// Début de la première demande, quand rien d'autre ne nomme la conversation.
const NAME_LENGTH: usize = 80;

#[derive(Debug, Default)]
pub struct State {
    /// Une réouverture à la fois : deux demandes rapprochées ouvriraient deux sessions.
    opening: tokio::sync::Mutex<()>,
    /// Recherche en cours par appareil, qu'une nouvelle remplace.
    searching: Mutex<HashMap<Option<String>, Arc<AtomicBool>>>,
}

impl State {
    /// Signale à la recherche précédente de cet appareil de s'arrêter, et rend le signal de celle-ci.
    fn replace_search(&self, device: Option<String>) -> Arc<AtomicBool> {
        let stop = Arc::new(AtomicBool::new(false));
        let mut searching = self.searching.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(previous) = searching.insert(device, Arc::clone(&stop)) {
            previous.store(true, Ordering::Relaxed);
        }
        stop
    }
}

/// Une conversation trouvée sur le disque.
#[derive(Debug, Clone)]
struct Conversation {
    tool: ToolId,
    id: String,
    account: AccountRef,
    journal: PathBuf,
    modified_ms: i64,
    size: u64,
    /// Connu dès l'énumération pour Codex ; pour Claude Code, lu avec les messages.
    folder: Option<String>,
}

fn kind(tool: ToolId) -> SessionKind {
    match tool {
        ToolId::Claude => SessionKind::Claude,
        ToolId::Codex => SessionKind::Codex,
    }
}

/// Un identifiant finit dans les arguments de l'outil : ni chemin, ni option.
fn valid_id(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= 128
        && !id.starts_with('-')
        && id.bytes().all(|byte| byte.is_ascii_alphanumeric() || byte == b'-' || byte == b'_')
}

/// Les conversations de ces comptes, la plus récemment écrite d'abord. Recopiée d'un compte à
/// l'autre, une conversation ne compte qu'une fois : sa copie la plus récente.
fn list(accounts: &[AccountRef]) -> Vec<Conversation> {
    let mut found: HashMap<(ToolId, String), Conversation> = HashMap::new();
    for account in accounts {
        let projects = account.config_dir.join("projects");
        for journal in journals(account) {
            // Les sous-agents de Claude Code sont rangés plus bas que les conversations.
            if account.tool == ToolId::Claude
                && journal.parent().and_then(Path::parent) != Some(&*projects)
            {
                continue;
            }
            let Ok(meta) = std::fs::metadata(&journal) else { continue };
            let Ok(modified_ms) = meta.modified().map(util::to_ms) else { continue };
            let (id, folder) = match account.tool {
                ToolId::Claude => {
                    let stem = journal.file_stem().and_then(|stem| stem.to_str());
                    (stem.map(str::to_owned), None)
                }
                ToolId::Codex => match codex_head(&journal) {
                    Some(head) => head,
                    None => continue,
                },
            };
            let Some(id) = id.filter(|id| valid_id(id)) else { continue };
            let conversation = Conversation {
                tool: account.tool,
                id: id.clone(),
                account: account.clone(),
                journal,
                modified_ms,
                size: meta.len(),
                folder,
            };
            let age = |one: &Conversation| (one.modified_ms, one.size);
            let slot = found.entry((account.tool, id)).or_insert_with(|| conversation.clone());
            if age(&conversation) > age(slot) {
                *slot = conversation;
            }
        }
    }
    let mut found: Vec<Conversation> = found.into_values().collect();
    found.sort_by(|a, b| b.modified_ms.cmp(&a.modified_ms).then_with(|| a.id.cmp(&b.id)));
    found
}

/// Identifiant et dossier d'un journal de Codex, d'après sa première ligne. `None` pour un sous-agent.
fn codex_head(journal: &Path) -> Option<(Option<String>, Option<String>)> {
    let mut head = None;
    each_line(journal, |line| {
        head = serde_json::from_str::<Value>(line).ok();
        ControlFlow::Break(())
    })
    .ok()?;
    let meta = head.as_ref().filter(|line| line["type"] == "session_meta");
    let Some(meta) = meta.map(|line| &line["payload"]) else {
        // Première ligne abîmée : le nom du fichier finit par l'identifiant.
        let name = journal.file_stem()?.to_str()?;
        let id = name.get(name.len().checked_sub(36)?..)?;
        return Some((Some(id.to_owned()), None));
    };
    if meta["thread_source"] == "subagent" || meta["source"].get("subagent").is_some() {
        return None;
    }
    let text = |key: &str| meta[key].as_str().map(str::to_owned);
    Some((text("id").or_else(|| text("session_id")), text("cwd")))
}

/// Dossier de départ d'une conversation Claude Code.
fn claude_folder(line: &str) -> Option<String> {
    if !line.contains("\"cwd\"") {
        return None;
    }
    let value: Value = serde_json::from_str(line).ok()?;
    value["cwd"].as_str().map(str::to_owned)
}

/// Les lignes complètes d'un journal, une à la fois. Les lignes illisibles sont sautées.
fn each_line(path: &Path, mut visit: impl FnMut(&str) -> ControlFlow<()>) -> io::Result<()> {
    let mut reader = BufReader::with_capacity(256 * 1024, File::open(path)?);
    let mut line = Vec::new();
    while let Some((_, complete)) = next_line(&mut reader, &mut line)? {
        if !complete {
            break;
        }
        if let Ok(text) = std::str::from_utf8(&line)
            && visit(text).is_break()
        {
            break;
        }
    }
    Ok(())
}

/// Tri avant l'analyse JSON : faux seulement si la ligne ne peut porter aucun message.
fn may_speak(tool: ToolId, line: &str) -> bool {
    match tool {
        ToolId::Claude => {
            line.contains("\"assistant\"")
                || line.contains("\"queued_command\"")
                || (line.contains("\"user\"") && !line.contains("\"tool_result\""))
        }
        ToolId::Codex => {
            ["\"user_message\"", "\"agent_message\"", "\"UserMessage\"", "\"AgentMessage\""]
                .iter()
                .any(|kind| line.contains(kind))
        }
    }
}

struct Message {
    speaker: Speaker,
    text: String,
    at_ms: Option<i64>,
}

fn message(tool: ToolId, line: &str) -> Option<Message> {
    let value: Value = serde_json::from_str(line).ok()?;
    let (speaker, text) = match tool {
        ToolId::Claude => claude::said(&value),
        ToolId::Codex => codex::said(&value),
    }?;
    let at = value["timestamp"].as_str().and_then(|at| at.parse::<jiff::Timestamp>().ok());
    Some(Message { speaker, text, at_ms: at.map(jiff::Timestamp::as_millisecond) })
}

/// Titre que Claude Code écrit dans le journal. Celui de l'utilisateur passe devant le sien.
#[derive(Default)]
struct Title(Option<(u8, String)>);

impl Title {
    fn read(&mut self, line: &str) {
        if !(line.contains("-title\"") || line.contains("\"summary\"")) {
            return;
        }
        let Ok(value) = serde_json::from_str::<Value>(line) else { return };
        let (rank, key) = match value["type"].as_str() {
            Some("custom-title") => (3, "customTitle"),
            Some("ai-title") => (2, "aiTitle"),
            Some("summary") => (1, "summary"),
            _ => return,
        };
        let Some(title) = value[key].as_str().map(str::trim).filter(|title| !title.is_empty())
        else {
            return;
        };
        if self.0.as_ref().is_none_or(|(known, _)| *known <= rank) {
            self.0 = Some((rank, excerpt(title, NAME_LENGTH).unwrap_or_default()));
        }
    }

    fn take(self) -> Option<String> {
        self.0.map(|(_, title)| title).filter(|title| !title.is_empty())
    }
}

/// Titres que Codex range à part de ses journaux, par identifiant. Le dernier écrit l'emporte.
fn codex_titles(accounts: &[AccountRef]) -> HashMap<String, String> {
    let mut titles = HashMap::new();
    for account in accounts.iter().filter(|account| account.tool == ToolId::Codex) {
        let index = account.config_dir.join("session_index.jsonl");
        let _ = each_line(&index, |line| {
            if let Ok(value) = serde_json::from_str::<Value>(line)
                && let Some(id) = value["id"].as_str()
                && let Some(name) =
                    value["thread_name"].as_str().and_then(|name| excerpt(name, NAME_LENGTH))
            {
                titles.insert(id.to_owned(), name);
            }
            ControlFlow::Continue(())
        });
    }
    titles
}

/// Début d'un texte sur une ligne, sans blocs de code, `limit` caractères au plus, coupé sur un mot.
fn excerpt(text: &str, limit: usize) -> Option<String> {
    let mut fenced = false;
    let mut out = String::new();
    let mut length = 0;
    let words = text
        .lines()
        .filter(|line| {
            let fence = line.trim_start().starts_with("```");
            fenced ^= fence;
            !(fenced || fence)
        })
        .flat_map(str::split_whitespace);
    for word in words {
        let more = word.chars().count() + usize::from(!out.is_empty());
        // Un caractère reste pour les points de suspension.
        if length + more >= limit {
            if out.is_empty() {
                out.extend(word.chars().take(limit.saturating_sub(1)));
            }
            out.push('…');
            break;
        }
        if !out.is_empty() {
            out.push(' ');
        }
        out.push_str(word);
        length += more;
    }
    (!out.is_empty()).then_some(out)
}
