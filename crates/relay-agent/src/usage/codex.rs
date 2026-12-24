//! Lignes des journaux de Codex.

use jiff::tz::TimeZone;
use relay_protocol::usage::{RateLimit, TokenUsage};
use serde::{Deserialize, Serialize};
use serde_json::Value;

use super::scan::{moment, optional_count};
use super::{FileData, Limits, weight};

/// Cumul tel que Codex l'écrit : `input` inclut les jetons lus et écrits en cache.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub(super) struct Counters {
    input: u64,
    cached: u64,
    cache_write: u64,
    output: u64,
}

impl Counters {
    fn parse(value: &Value) -> Option<Self> {
        Some(Self {
            input: value.get("input_tokens")?.as_u64()?,
            cached: optional_count(value, "cached_input_tokens")?,
            cache_write: optional_count(value, "cache_write_input_tokens")?,
            output: value.get("output_tokens")?.as_u64()?,
        })
    }

    /// `None` si le cumul a reculé.
    fn since(self, before: Self) -> Option<Self> {
        Some(Self {
            input: self.input.checked_sub(before.input)?,
            cached: self.cached.checked_sub(before.cached)?,
            cache_write: self.cache_write.checked_sub(before.cache_write)?,
            output: self.output.checked_sub(before.output)?,
        })
    }

    fn tokens(self) -> TokenUsage {
        TokenUsage {
            input: self.input.saturating_sub(self.cached).saturating_sub(self.cache_write),
            cache_read: self.cached,
            cache_write: self.cache_write,
            output: self.output,
        }
    }
}

pub(super) fn relevant(line: &str) -> bool {
    line.contains("\"token_count\"")
        || line.contains("\"session_meta\"")
        || line.contains("\"turn_context\"")
}

pub(super) fn apply(data: &mut FileData, line: &Value, tz: &TimeZone) {
    let Some(payload) = line.get("payload") else { return };
    let text = |key: &str| payload.get(key).and_then(Value::as_str).map(str::to_owned);
    match line.get("type").and_then(Value::as_str) {
        // Seule la première compte : un sous-agent recopie ensuite celle de son parent. Son
        // `session_id` désigne la conversation parente.
        Some("session_meta") if data.conversation_id.is_none() => {
            data.conversation_id = text("session_id").or_else(|| text("id"));
            data.cwd = text("cwd");
        }
        Some("turn_context") => {
            data.model = text("model").or_else(|| data.model.take());
            data.cwd = text("cwd").or_else(|| data.cwd.take());
        }
        _ if text("type").as_deref() == Some("token_count") => token_count(data, line, payload, tz),
        _ => {}
    }
}

fn token_count(data: &mut FileData, line: &Value, payload: &Value, tz: &TimeZone) {
    let Some((at, day)) = moment(line, tz) else { return };
    data.observed_at_ms = data.observed_at_ms.max(Some(at));
    if let Some(rates) = payload.get("rate_limits") {
        limits(data, rates, at);
    }

    let Some(info) = payload.get("info") else { return };
    let Some(total) = info.get("total_token_usage").and_then(Counters::parse) else { return };
    let last = info.get("last_token_usage").and_then(Counters::parse);
    // Au premier relevé, ou si le cumul recule, seule la dernière réponse est sûre : un cumul
    // hérité d'une autre conversation ne doit pas être recompté.
    let delta = data.codex_total.and_then(|before| total.since(before)).or(last).unwrap_or(total);
    data.codex_total = Some(total);
    let tokens = delta.tokens();
    if weight(&tokens) > 0 {
        let folder = data.folder_key(data.cwd.as_deref());
        data.count(&folder, day, at, &tokens);
    }
}

fn limits(data: &mut FileData, rates: &Value, at: i64) {
    // D'autres compteurs (`premium`…) ne sont pas les limites générales du compte.
    if rates.get("limit_id").and_then(Value::as_str).is_some_and(|id| id != "codex") {
        return;
    }
    if let Some(plan) = rates.get("plan_type").and_then(Value::as_str) {
        data.plan = Some(plan.to_owned());
    }
    let limits: Vec<RateLimit> = ["primary", "secondary"]
        .iter()
        .filter_map(|name| {
            let window = rates.get(name)?;
            Some(RateLimit {
                window_minutes: u32::try_from(window.get("window_minutes")?.as_u64()?).ok()?,
                used_percent: window.get("used_percent")?.as_f64()?,
                resets_at_ms: window
                    .get("resets_at")
                    .and_then(Value::as_i64)
                    .and_then(|seconds| seconds.checked_mul(1000)),
            })
        })
        .collect();
    if !limits.is_empty() {
        data.limits = Some(Limits { limits, observed_at_ms: at });
    }
}
