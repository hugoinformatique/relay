//! Conversations passées : la recherche dans toutes, et le résumé d'une journée. Tout est lu dans les
//! journaux de Claude Code et de Codex, sur le serveur : rien n'est envoyé à une IA.

use serde::{Deserialize, Serialize};
use utoipa::ToSchema;

use crate::projects::Commit;
use crate::routines::RoutineRun;
use crate::sessions::SessionKind;
use crate::usage::TokenUsage;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum Speaker {
    User,
    Assistant,
}

/// Une phrase trouvée. Les trois morceaux se lisent à la suite ; `matched` est ce qui correspond.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub struct SearchHit {
    pub speaker: Speaker,
    pub at_ms: Option<i64>,
    pub before: String,
    pub matched: String,
    pub after: String,
}

/// Une conversation qui contient les mots cherchés.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub struct FoundConversation {
    pub conversation_id: String,
    /// Claude ou Codex.
    pub kind: SessionKind,
    pub account_id: Option<String>,
    /// Session ouverte sur cette conversation. Sinon, `POST /v1/conversations/open` la rouvre.
    pub session_id: Option<String>,
    /// Nom de la session, à défaut le début de la première demande.
    pub name: Option<String>,
    pub folder: Option<String>,
    pub project_path: Option<String>,
    pub last_at_ms: Option<i64>,
    /// Les premières phrases trouvées, les plus récentes d'abord.
    pub hits: Vec<SearchHit>,
    pub hits_total: u32,
}

/// `GET /v1/search?q=…`. Majuscules et accents ne comptent pas ; tous les mots doivent être présents.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub struct SearchResults {
    /// La plus récente d'abord.
    pub conversations: Vec<FoundConversation>,
    /// Vrai si la recherche s'est arrêtée avant les conversations les plus anciennes.
    pub partial: bool,
}

/// Rouvre une conversation passée dans une nouvelle session : `POST /v1/conversations/open`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub struct OpenConversation {
    pub kind: SessionKind,
    pub conversation_id: String,
    #[serde(default)]
    pub account_id: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum DigestState {
    Working,
    Waiting,
    Limited,
    Done,
}

/// Une conversation où quelque chose s'est passé dans la journée.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub struct DigestConversation {
    pub conversation_id: String,
    pub kind: SessionKind,
    pub account_id: Option<String>,
    pub session_id: Option<String>,
    pub name: Option<String>,
    pub state: DigestState,
    /// Demandes de l'utilisateur ce jour-là.
    pub requests: u32,
    /// Début de la dernière demande.
    pub asked: Option<String>,
    /// Début de la dernière réponse.
    pub answered: Option<String>,
    pub last_at_ms: Option<i64>,
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct DigestProject {
    pub name: String,
    pub path: String,
    pub conversations: Vec<DigestConversation>,
    /// Commits de la journée, toutes branches locales et copies confondues.
    pub commits: Vec<Commit>,
    pub commits_total: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub struct DigestRoutine {
    pub routine_id: String,
    pub name: String,
    pub run: RoutineRun,
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct DigestAccount {
    pub account_id: String,
    pub usage: TokenUsage,
}

/// `GET /v1/digest?day=2026-12-26&timezone=Europe/Paris`.
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct Digest {
    pub day: String,
    /// Le projet touché en dernier d'abord.
    pub projects: Vec<DigestProject>,
    /// Conversations hors d'un projet connu.
    pub elsewhere: Vec<DigestConversation>,
    pub routines: Vec<DigestRoutine>,
    /// Consommation de la journée, par compte.
    pub accounts: Vec<DigestAccount>,
}
