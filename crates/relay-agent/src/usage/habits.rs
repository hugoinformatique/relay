//! Relecture des conversations Claude : leur taille, et les fois où le cache n'a pas servi.

use relay_protocol::usage::{Habits, TokenUsage};
use serde::{Deserialize, Serialize};
use serde_json::Value;

const HOUR_MS: i64 = 3_600_000;
const FIVE_MINUTES_MS: i64 = 300_000;
/// En dessous, une relecture sans cache ne coûte presque rien.
const NOTABLE: u64 = 20_000;

/// Dernière réponse d'une conversation, pour juger la suivante.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub(super) struct Last {
    pub(super) context: u64,
    pub(super) at_ms: i64,
    cache_ms: i64,
    model: Option<String>,
}

impl Last {
    pub(super) fn expires_at_ms(&self) -> i64 {
        self.at_ms.saturating_add(self.cache_ms)
    }
}

/// Durée du cache demandée par la CLI, lisible seulement quand elle y a écrit.
fn cache_ms(usage: &Value) -> Option<i64> {
    let written = |key: &str| {
        usage.pointer(&format!("/cache_creation/{key}")).and_then(Value::as_u64).unwrap_or(0) > 0
    };
    if written("ephemeral_1h_input_tokens") {
        Some(HOUR_MS)
    } else {
        written("ephemeral_5m_input_tokens").then_some(FIVE_MINUTES_MS)
    }
}

/// Compte une réponse de la conversation principale.
pub(super) fn note(
    day: &mut Habits,
    last: &mut Option<Last>,
    message: &Value,
    tokens: &TokenUsage,
    at_ms: i64,
) {
    let context = tokens.input.saturating_add(tokens.cache_read).saturating_add(tokens.cache_write);
    let model = message.get("model").and_then(Value::as_str).map(str::to_owned);
    day.replies += 1;
    day.context_tokens = day.context_tokens.saturating_add(context);

    let known = message.get("usage").and_then(cache_ms);
    if let Some(last) = last.as_ref() {
        // Une conversation résumée ou vidée repart plus petite : ce n'est pas une relecture.
        let same = context >= NOTABLE && context >= last.context / 2;
        if same && tokens.cache_read < last.context / 2 {
            let missed = context - tokens.cache_read;
            if at_ms > last.expires_at_ms() {
                day.cold_resumes += 1;
                day.cold_resume_tokens = day.cold_resume_tokens.saturating_add(missed);
            } else if model != last.model {
                day.model_switches += 1;
                day.model_switch_tokens = day.model_switch_tokens.saturating_add(missed);
            }
        }
    }
    let cache_ms = known.or(last.as_ref().map(|last| last.cache_ms)).unwrap_or(FIVE_MINUTES_MS);
    *last = Some(Last { context, at_ms, cache_ms, model });
}

pub(super) fn less(total: &Habits, before: &Habits) -> Habits {
    Habits {
        replies: total.replies.saturating_sub(before.replies),
        context_tokens: total.context_tokens.saturating_sub(before.context_tokens),
        cold_resumes: total.cold_resumes.saturating_sub(before.cold_resumes),
        cold_resume_tokens: total.cold_resume_tokens.saturating_sub(before.cold_resume_tokens),
        model_switches: total.model_switches.saturating_sub(before.model_switches),
        model_switch_tokens: total.model_switch_tokens.saturating_sub(before.model_switch_tokens),
    }
}

pub(super) fn add(total: &mut Habits, more: &Habits) {
    total.replies += more.replies;
    total.context_tokens = total.context_tokens.saturating_add(more.context_tokens);
    total.cold_resumes += more.cold_resumes;
    total.cold_resume_tokens = total.cold_resume_tokens.saturating_add(more.cold_resume_tokens);
    total.model_switches += more.model_switches;
    total.model_switch_tokens = total.model_switch_tokens.saturating_add(more.model_switch_tokens);
}
