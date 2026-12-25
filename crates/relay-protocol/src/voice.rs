//! Dictée : le service qui transcrit la voix en texte, et ce qu'il rend.

use serde::{Deserialize, Serialize};
use utoipa::ToSchema;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum VoiceService {
    Openai,
    Groq,
    Wispr,
    /// Un serveur compatible, à l'adresse donnée : whisper.cpp, faster-whisper, LocalAI…
    Own,
}

/// Service choisi. Sa clé ne se relit jamais.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub struct Voice {
    pub service: VoiceService,
    /// Adresse complète appelée par l'agent.
    pub url: String,
    pub model: Option<String>,
    /// Langue parlée, sur deux lettres. Absente : le service la devine.
    pub language: Option<String>,
    pub has_key: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub struct VoiceStatus {
    /// Absent tant qu'aucun service n'est choisi.
    pub voice: Option<Voice>,
}

#[derive(Clone, Serialize, Deserialize, ToSchema)]
pub struct SetVoice {
    pub service: VoiceService,
    /// Pour `own` seulement, vue depuis le serveur : `http://127.0.0.1:8080`.
    #[serde(default)]
    pub url: Option<String>,
    /// Absente : garder celle déjà enregistrée pour ce même service.
    #[serde(default)]
    pub key: Option<String>,
    #[serde(default)]
    pub model: Option<String>,
    #[serde(default)]
    pub language: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub struct Transcript {
    /// Vide si rien n'a été dit.
    pub text: String,
}
