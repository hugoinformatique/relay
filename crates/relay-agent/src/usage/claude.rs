//! Lignes des journaux de Claude Code.

use jiff::tz::TimeZone;
use relay_protocol::usage::TokenUsage;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use super::scan::{moment, optional_count};
use super::{FileData, habits, weight};

/// Les lignes d'une même réponse se suivent ; la marge couvre un éventuel entrelacement.
const RECENT: usize = 8;

/// Ce qui a été compté pour une réponse, afin de le remplacer si elle est réécrite.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub(super) struct Seen {
    id: String,
    day: String,
    #[serde(default)]
    folder: String,
    tokens: TokenUsage,
}

/// Écrit par Claude Code quand il résume la conversation.
const COMPACTED: &str = "\"compact_boundary\"";

pub(super) fn relevant(line: &str) -> bool {
    (line.contains("\"usage\"") && line.contains("\"assistant\"")) || line.contains(COMPACTED)
}

fn tokens(usage: &Value) -> Option<TokenUsage> {
    Some(TokenUsage {
        input: usage.get("input_tokens")?.as_u64()?,
        cache_read: optional_count(usage, "cache_read_input_tokens")?,
        cache_write: optional_count(usage, "cache_creation_input_tokens")?,
        output: usage.get("output_tokens")?.as_u64()?,
    })
}

pub(super) fn apply(data: &mut FileData, line: &Value, tz: &TimeZone) {
    let named = |key: &str| line.get(key).and_then(Value::as_str);
    let main = line.get("isSidechain").and_then(Value::as_bool) != Some(true);
    if main && named("type") == Some("system") && named("subtype") == Some("compact_boundary") {
        // Résumée, elle ne pèse plus ce que disait la dernière réponse. La prochaine le dira.
        data.last = None;
        return;
    }
    if named("type") != Some("assistant") {
        return;
    }
    let Some(message) = line.get("message") else { return };
    let Some(tokens) = message.get("usage").and_then(tokens) else { return };
    let Some((at, day)) = moment(line, tz) else { return };
    // Les réponses fabriquées par la CLI (erreurs) n'ont rien consommé.
    if weight(&tokens) == 0 {
        return;
    }
    if data.conversation_id.is_none() {
        data.conversation_id = line.get("sessionId").and_then(Value::as_str).map(str::to_owned);
    }
    data.observed_at_ms = data.observed_at_ms.max(Some(at));
    // Le modèle d'un sous-agent n'est pas celui de la conversation.
    if main && let Some(model) = message.get("model").and_then(Value::as_str) {
        data.model = Some(model.to_owned());
    }

    let folder = data.folder_key(line.get("cwd").and_then(Value::as_str));
    let mut first = true;
    if let Some(id) = message.get("id").and_then(Value::as_str) {
        if let Some(index) = data.recent.iter().position(|seen| seen.id == id) {
            let old = data.recent.remove(index);
            first = false;
            subtract(data, &old);
        } else if data.recent.len() >= RECENT {
            data.recent.remove(0);
        }
        let (id, day, folder) = (id.to_owned(), day.clone(), folder.clone());
        data.recent.push(Seen { id, day, folder, tokens: tokens.clone() });
    }
    // Une réponse s'écrit en plusieurs lignes, mais n'a relu la conversation qu'une fois.
    if main && first {
        let habits = data.habits.entry(day.clone()).or_default();
        habits::note(habits, &mut data.last, message, &tokens, at);
    }
    data.count(&folder, day, at, &tokens);
}

fn subtract(data: &mut FileData, old: &Seen) {
    let Some(folder) = data.folders.get_mut(&old.folder) else { return };
    let Some(total) = folder.days.get_mut(&old.day) else { return };
    total.input = total.input.saturating_sub(old.tokens.input);
    total.cache_read = total.cache_read.saturating_sub(old.tokens.cache_read);
    total.cache_write = total.cache_write.saturating_sub(old.tokens.cache_write);
    total.output = total.output.saturating_sub(old.tokens.output);
    if weight(total) == 0 {
        folder.days.remove(&old.day);
    }
    if folder.days.is_empty() {
        data.folders.remove(&old.folder);
    }
}
