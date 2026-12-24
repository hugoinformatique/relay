//! Sous-agents : `<conversation>/subagents/agent-<id>.jsonl` et leur fiche `.meta.json`.

use std::collections::BTreeMap;
use std::path::Path;
use std::time::{Duration, UNIX_EPOCH};

use relay_protocol::chat::{ChatAgent, ToolState};
use serde_json::Value;

use super::Journal;
use crate::util::read_json;

#[derive(Debug)]
pub struct Agent {
    pub journal: Journal,
    meta: Value,
}

#[derive(Debug, Default)]
pub struct Agents(pub BTreeMap<String, Agent>);

impl Agents {
    /// Lit les sous-agents de la conversation dont `transcript` est le journal.
    pub fn read(&mut self, transcript: &Path, cwd: &Path) {
        let folder = transcript.with_extension("").join("subagents");
        for entry in std::fs::read_dir(&folder).into_iter().flatten().flatten() {
            let name = entry.file_name();
            let id = name.to_str().and_then(|name| name.strip_prefix("agent-"));
            let Some(id) = id.and_then(|name| name.strip_suffix(".jsonl")) else { continue };
            self.0.entry(id.to_owned()).or_insert_with(|| Agent {
                journal: Journal::new(entry.path(), cwd),
                meta: Value::Null,
            });
        }
        for (id, agent) in &mut self.0 {
            agent.journal.read(&mut Vec::new());
            if agent.meta["finished"] != true {
                let path = folder.join(format!("agent-{id}.meta.json"));
                agent.meta = read_json(&path).ok().flatten().unwrap_or_default();
            }
        }
    }

    /// Vrai si un sous-agent de cette conversation a écrit depuis moins de `recent`.
    pub fn stirring(transcript: &Path, recent: Duration) -> bool {
        let folder = transcript.with_extension("").join("subagents");
        std::fs::read_dir(folder).into_iter().flatten().flatten().any(|entry| {
            let written = entry.metadata().and_then(|meta| meta.modified()).ok();
            // Une date dans l'avenir vient d'une horloge remise à l'heure : le doute profite à l'affichage.
            written.is_some_and(|at| at.elapsed().map_or(true, |age| age < recent))
        })
    }

    /// État de chacun, du plus ancien au plus récent. `main` sait comment ceux de fond ont fini.
    /// `since` : ouverture de l'outil, s'il tourne. Muet depuis, un sous-agent est mort avec le précédent.
    pub fn list(&mut self, main: &mut Journal, since: Option<i64>) -> Vec<ChatAgent> {
        let mut list = Vec::new();
        for (id, agent) in &mut self.0 {
            let meta = &agent.meta;
            let parent = meta["toolUseId"]
                .as_str()
                .and_then(|wanted| main.parser.calls().iter().find(|call| call.id == wanted));
            let ending = main.parser.endings.get(id).copied();
            // Un sous-agent attendu par son appel finit avec lui.
            let returned = parent
                .filter(|call| call.done && call.tool.state != ToolState::Running)
                .map(|call| call.tool.state);
            let state = ending
                .or_else(|| (meta["finished"] == true).then_some(ToolState::Done))
                .or(returned)
                .unwrap_or_else(|| {
                    // Strictement : une copie du journal peut précéder l'ouverture de moins d'une milliseconde.
                    let alive = since.is_some_and(|at| written(agent.journal.tail.path()) > at);
                    if alive { ToolState::Running } else { ToolState::Stopped }
                });
            let text = |key: &str| meta[key].as_str().map(str::to_owned);
            let title = text("description");
            main.parser.settle_agent(id, state, &mut main.thread);
            let journal = &mut agent.journal;
            if state != ToolState::Running {
                journal.parser.stop_calls(journal.parser.last_at_ms, &mut journal.thread);
            }
            let ran = state == ToolState::Running;
            list.push(ChatAgent {
                id: id.clone(),
                kind: text("agentType"),
                title,
                state,
                model: journal.parser.model.clone().or_else(|| text("model")),
                tokens: journal.parser.tokens(),
                started_at_ms: journal.parser.first_at_ms,
                ended_at_ms: journal.parser.last_at_ms.filter(|_| !ran),
                activity: journal.parser.activity.clone(),
            });
        }
        list.sort_by(|left, right| {
            left.started_at_ms.cmp(&right.started_at_ms).then_with(|| left.id.cmp(&right.id))
        });
        list
    }
}

/// Dernière écriture d'un journal. Illisible, le doute profite à l'affichage.
fn written(path: &Path) -> i64 {
    let at = std::fs::metadata(path).and_then(|meta| meta.modified()).ok();
    at.and_then(|at| at.duration_since(UNIX_EPOCH).ok())
        .and_then(|age| i64::try_from(age.as_millis()).ok())
        .unwrap_or(i64::MAX)
}
