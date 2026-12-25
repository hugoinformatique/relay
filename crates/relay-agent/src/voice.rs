//! Dictée : confie un enregistrement au service choisi et rend le texte.
//!
//! La clé reste sur ce serveur : ni le Mac ni l'iPhone ne la relisent. L'audio n'est jamais gardé.

use std::path::PathBuf;
use std::sync::{Mutex, PoisonError};
use std::time::Duration;

use axum::http::StatusCode;
use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use bytes::Bytes;
use hyper::{Uri, header};
use relay_protocol::voice::{SetVoice, Transcript, Voice, VoiceService, VoiceStatus};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::error::{ApiError, ApiResult};
use crate::outgoing::{self, Trouble, stays_private};
use crate::paths::Paths;
use crate::util::{random_hex, read_json, write_json};

/// Six minutes en 16 kHz, la limite la plus basse des services proposés.
pub const MAX_AUDIO: usize = 12 << 20;
const RATE: u32 = 16_000;
/// Un petit serveur sans carte graphique met parfois plus longtemps que la parole.
const LIMIT: Duration = Duration::from_secs(180);
/// L'app attend l'enregistrement du réglage : l'essai doit finir avant elle.
const TRIAL_LIMIT: Duration = Duration::from_secs(25);
/// En dessous, personne n'a parlé. Whisper inventerait une phrase.
const QUIET: f64 = 130.0;

/// Mots que les services de transcription écrivent de travers sans aide.
const WORDS: [&str; 16] = [
    "Claude Code",
    "Codex",
    "Relay",
    "worktree",
    "commit",
    "merge",
    "pull request",
    "branche",
    "API",
    "MCP",
    "VPS",
    "GitHub",
    "Tailscale",
    "TypeScript",
    "Rust",
    "Swift",
];

#[derive(Clone, Serialize, Deserialize)]
struct Saved {
    service: VoiceService,
    url: String,
    key: Option<String>,
    model: Option<String>,
    language: Option<String>,
}

impl Saved {
    fn shown(&self) -> Voice {
        Voice {
            service: self.service,
            url: self.url.clone(),
            model: self.model.clone(),
            language: self.language.clone(),
            has_key: self.key.is_some(),
        }
    }
}

pub struct Dictation {
    path: PathBuf,
    saved: Mutex<Option<Saved>>,
}

/// Échantillons d'un WAV mono, 16 bits, 16 kHz. Les apps n'envoient rien d'autre : c'est le seul
/// format que tous les services lisent sans conversion.
fn samples(wav: &[u8]) -> Option<&[u8]> {
    let word = |at: usize| Some(u32::from_le_bytes(wav.get(at..at + 4)?.try_into().ok()?));
    let half = |at: usize| Some(u16::from_le_bytes(wav.get(at..at + 2)?.try_into().ok()?));
    if wav.get(..4)? != b"RIFF" || wav.get(8..12)? != b"WAVE" {
        return None;
    }
    let (mut at, mut fits) = (12, false);
    loop {
        let (kind, size) = (wav.get(at..at + 4)?, word(at + 4)? as usize);
        let start = at + 8;
        match kind {
            b"fmt " => {
                fits = half(start)? == 1
                    && half(start + 2)? == 1
                    && word(start + 4)? == RATE
                    && half(start + 14)? == 16;
            }
            b"data" if fits => {
                let end = start.saturating_add(size).min(wav.len());
                return Some(&wav[start..end - (end - start) % 2]);
            }
            b"data" => return None,
            _ => {}
        }
        at = start.checked_add(size)?.checked_add(size % 2)?;
    }
}

fn wav(samples: &[u8]) -> Vec<u8> {
    let size = u32::try_from(samples.len()).unwrap_or(u32::MAX);
    let mut file = Vec::with_capacity(44 + samples.len());
    file.extend_from_slice(b"RIFF");
    file.extend_from_slice(&size.saturating_add(36).to_le_bytes());
    file.extend_from_slice(b"WAVEfmt ");
    file.extend_from_slice(&16_u32.to_le_bytes());
    file.extend_from_slice(&1_u16.to_le_bytes());
    file.extend_from_slice(&1_u16.to_le_bytes());
    file.extend_from_slice(&RATE.to_le_bytes());
    file.extend_from_slice(&(RATE * 2).to_le_bytes());
    file.extend_from_slice(&2_u16.to_le_bytes());
    file.extend_from_slice(&16_u16.to_le_bytes());
    file.extend_from_slice(b"data");
    file.extend_from_slice(&size.to_le_bytes());
    file.extend_from_slice(samples);
    file
}

/// Le passage le plus fort, par tranches de 30 ms : un mot suffit.
fn is_quiet(samples: &[u8]) -> bool {
    samples.chunks(960).all(|window| {
        let count = (window.len() / 2).max(1);
        let power: f64 = window
            .as_chunks::<2>()
            .0
            .iter()
            .map(|pair| f64::from(i16::from_le_bytes(*pair)).powi(2))
            .sum();
        #[allow(clippy::cast_precision_loss)]
        let mean = power / count as f64;
        mean.sqrt() < QUIET
    })
}

/// Adresses à essayer pour un serveur personnel, d'après ce qui a été saisi.
fn candidates(typed: &str) -> ApiResult<Vec<String>> {
    let bad = || ApiError::invalid("voice_bad_url", "this address is not usable");
    let typed = typed.trim().trim_end_matches('/');
    let full = if typed.contains("://") { typed.to_owned() } else { format!("http://{typed}") };
    let uri: Uri = full.parse().map_err(|_| bad())?;
    let host = uri.host().filter(|host| !host.is_empty()).ok_or_else(bad)?;
    if uri.query().is_some() || uri.authority().is_none_or(|all| all.as_str().contains('@')) {
        return Err(bad());
    }
    match uri.scheme_str() {
        Some("https") => {}
        Some("http") if stays_private(host) => {}
        Some("http") => {
            return Err(ApiError::invalid(
                "voice_not_encrypted",
                "plain http is only accepted on private networks",
            ));
        }
        _ => return Err(bad()),
    }
    let path = uri.path().trim_end_matches('/');
    Ok(if path.ends_with("/transcriptions") || path.ends_with("/inference") {
        vec![full]
    } else if path.is_empty() {
        // whisper.cpp répond sur `/inference`, tous les autres comme OpenAI.
        vec![format!("{full}/v1/audio/transcriptions"), format!("{full}/inference")]
    } else {
        vec![format!("{full}/audio/transcriptions")]
    })
}

fn plain(text: Option<String>, limit: usize) -> ApiResult<Option<String>> {
    let text = text.map(|text| text.trim().to_owned()).filter(|text| !text.is_empty());
    match &text {
        Some(text) if text.len() > limit || !text.bytes().all(|byte| byte.is_ascii_graphic()) => {
            Err(ApiError::invalid("invalid_request", "unexpected characters in a voice setting"))
        }
        _ => Ok(text),
    }
}

fn origin(url: &str) -> Option<(String, String)> {
    let uri: Uri = url.parse().ok()?;
    Some((uri.scheme_str()?.to_owned(), uri.authority()?.to_string()))
}

/// Champs d'un formulaire compatible avec l'API d'OpenAI.
fn fields(saved: &Saved) -> Vec<(&'static str, String)> {
    let model = match (saved.service, &saved.model) {
        (_, Some(model)) => model.clone(),
        (VoiceService::Groq, None) => "whisper-large-v3-turbo".to_owned(),
        // Un serveur personnel n'a souvent qu'un modèle : ce nom convenu désigne le sien.
        (VoiceService::Own, None) => "whisper-1".to_owned(),
        _ => "gpt-transcribe".to_owned(),
    };
    let mut fields = vec![("response_format", "json".to_owned())];
    if model.starts_with("gpt-transcribe") {
        fields.extend(saved.language.clone().map(|language| ("languages[]", language)));
        fields.extend(WORDS.map(|word| ("keywords[]", word.to_owned())));
    } else {
        let guess = saved.url.ends_with("/inference").then(|| "auto".to_owned());
        fields.extend(saved.language.clone().or(guess).map(|language| ("language", language)));
        fields.push(("prompt", format!("{}.", WORDS.join(", "))));
    }
    fields.push(("model", model));
    fields
}

fn form(boundary: &str, fields: &[(&str, String)], audio: &[u8]) -> Vec<u8> {
    let mut body = Vec::with_capacity(audio.len() + 4096);
    for (name, value) in fields {
        let part = format!(
            "--{boundary}\r\nContent-Disposition: form-data; name=\"{name}\"\r\n\r\n{value}\r\n"
        );
        body.extend_from_slice(part.as_bytes());
    }
    let head = format!(
        "--{boundary}\r\nContent-Disposition: form-data; name=\"file\"; filename=\"voice.wav\"\r\nContent-Type: audio/wav\r\n\r\n"
    );
    body.extend_from_slice(head.as_bytes());
    body.extend_from_slice(audio);
    body.extend_from_slice(format!("\r\n--{boundary}--\r\n").as_bytes());
    body
}

fn failed(code: &'static str, message: impl Into<String>) -> ApiError {
    ApiError::new(StatusCode::BAD_GATEWAY, code, message)
}

/// Ce qu'un service répond à la place d'un texte, en clair pour l'utilisateur.
fn refusal(status: StatusCode, body: &[u8]) -> ApiError {
    let said: Option<Value> = serde_json::from_slice(body).ok();
    let said = said.as_ref().and_then(|value| {
        let error = value.get("error")?;
        error.as_str().or_else(|| error.get("message")?.as_str())
    });
    let said: String = said.unwrap_or_default().chars().take(200).collect();
    match status.as_u16() {
        // Le message d'un service peut répéter une partie de la clé.
        401 | 403 => failed("voice_key_refused", "the service refused the key"),
        404 | 405 => failed("voice_not_found", format!("unknown address or model. {said}")),
        413 => failed("voice_too_long", "the recording is too long for this service"),
        402 | 429 => failed("voice_limited", format!("quota reached. {said}")),
        code => failed("voice_failed", format!("HTTP {code}. {said}")),
    }
}

async fn ask(saved: &Saved, samples: &[u8], limit: Duration) -> ApiResult<String> {
    let audio = wav(samples);
    let (kind, body) = if saved.service == VoiceService::Wispr {
        let mut body = json!({
            "audio": STANDARD.encode(audio),
            "context": { "app": { "type": "ai" }, "dictionary_context": WORDS },
        });
        if let Some(language) = &saved.language {
            body["language"] = json!([language]);
        }
        ("application/json".to_owned(), body.to_string().into_bytes())
    } else {
        let boundary =
            random_hex(16).map_err(|error| ApiError::internal("no randomness available", error))?;
        let body = form(&boundary, &fields(saved), &audio);
        (format!("multipart/form-data; boundary={boundary}"), body)
    };
    let mut headers = vec![(header::CONTENT_TYPE, kind)];
    headers.extend(saved.key.as_ref().map(|key| (header::AUTHORIZATION, format!("Bearer {key}"))));
    let url: Uri = saved
        .url
        .parse()
        .map_err(|_| ApiError::invalid("voice_bad_url", "this address is not usable"))?;
    let (status, answer) =
        outgoing::post(&url, &headers, Bytes::from(body), limit).await.map_err(|trouble| {
            match trouble {
                Trouble::Unreachable(cause) => failed("voice_unreachable", cause),
                Trouble::TooSlow => failed("voice_too_slow", "the service did not answer in time"),
                Trouble::Unreadable(cause) => failed("voice_unreadable", cause),
            }
        })?;
    if !status.is_success() {
        return Err(refusal(status, &answer));
    }
    let answer: Option<Value> = serde_json::from_slice(&answer).ok();
    let text = answer.as_ref().and_then(|value| value.get("text")?.as_str());
    let text = text.ok_or_else(|| failed("voice_unreadable", "the answer holds no text"))?;
    Ok(text.trim().to_owned())
}

impl Dictation {
    pub fn load(paths: &Paths) -> std::io::Result<Self> {
        let path = paths.config().join("voice.json");
        let saved = Mutex::new(read_json::<Option<Saved>>(&path)?.flatten());
        Ok(Self { path, saved })
    }

    fn current(&self) -> Option<Saved> {
        self.saved.lock().unwrap_or_else(PoisonError::into_inner).clone()
    }

    pub fn status(&self) -> VoiceStatus {
        VoiceStatus { voice: self.current().as_ref().map(Saved::shown) }
    }

    fn keep(&self, next: Option<Saved>) -> ApiResult<VoiceStatus> {
        let mut saved = self.saved.lock().unwrap_or_else(PoisonError::into_inner);
        write_json(&self.path, &next)
            .map_err(|error| ApiError::internal("the voice setting could not be saved", error))?;
        *saved = next;
        Ok(VoiceStatus { voice: saved.as_ref().map(Saved::shown) })
    }

    /// N'enregistre qu'un service qui vient de répondre.
    pub async fn set(&self, request: SetVoice) -> ApiResult<VoiceStatus> {
        let SetVoice { service, url, key, model, language } = request;
        let urls = match service {
            VoiceService::Openai => {
                vec!["https://api.openai.com/v1/audio/transcriptions".to_owned()]
            }
            VoiceService::Groq => {
                vec!["https://api.groq.com/openai/v1/audio/transcriptions".to_owned()]
            }
            VoiceService::Wispr => {
                vec!["https://platform-api.wisprflow.ai/api/v1/dash/api".to_owned()]
            }
            VoiceService::Own => candidates(url.as_deref().unwrap_or_default())?,
        };
        let known = self.current().filter(|saved| {
            // Une clé ne suit pas vers une autre adresse que la sienne.
            saved.service == service && urls.iter().any(|url| origin(url) == origin(&saved.url))
        });
        let key = plain(key, 512)?.or_else(|| known.and_then(|saved| saved.key));
        if key.is_none() && service != VoiceService::Own {
            return Err(ApiError::invalid("voice_key_missing", "this service needs a key"));
        }
        let language = plain(language, 2)?;
        if language.as_ref().is_some_and(|code| !code.bytes().all(|byte| byte.is_ascii_lowercase()))
        {
            return Err(ApiError::invalid("invalid_request", "the language takes two letters"));
        }
        let mut next =
            Saved { service, url: String::new(), key, model: plain(model, 120)?, language };
        // Une seconde de silence : le service répond, sa réponse ne compte pas.
        let silence = vec![0; RATE as usize * 2];
        let mut last = ApiError::invalid("voice_bad_url", "this address is not usable");
        for url in urls {
            next.url = url;
            match ask(&next, &silence, TRIAL_LIMIT).await {
                Ok(_) => return self.keep(Some(next)),
                Err(error) if error.code == "voice_not_found" => last = error,
                Err(error) => return Err(error),
            }
        }
        Err(last)
    }

    pub fn clear(&self) -> ApiResult<VoiceStatus> {
        self.keep(None)
    }

    pub async fn transcribe(&self, audio: &[u8]) -> ApiResult<Transcript> {
        let saved = self.current().ok_or_else(|| {
            ApiError::conflict("voice_not_set", "no transcription service is chosen")
        })?;
        let samples = samples(audio).ok_or_else(|| {
            ApiError::invalid("invalid_audio", "a mono 16-bit WAV file at 16 kHz is expected")
        })?;
        if is_quiet(samples) {
            return Ok(Transcript { text: String::new() });
        }
        Ok(Transcript { text: ask(&saved, samples, LIMIT).await? })
    }
}

#[cfg(test)]
mod tests;
