use serde::{Deserialize, Serialize};
use utoipa::ToSchema;

use crate::tools::ToolId;

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub struct TokenUsage {
    /// Jetons d'entrée hors cache.
    pub input: u64,
    pub cache_read: u64,
    pub cache_write: u64,
    pub output: u64,
}

/// Limite d'un compte sur une fenêtre de temps.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ToSchema)]
pub struct RateLimit {
    /// Durée de la fenêtre : 300 pour cinq heures, 10080 pour sept jours.
    pub window_minutes: u32,
    pub used_percent: f64,
    pub resets_at_ms: Option<i64>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum UsageSource {
    /// Journaux de conversation écrits par la CLI.
    Transcript,
    /// Données transmises par Claude Code à sa ligne d'état.
    Statusline,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ToSchema)]
pub struct RateLimits {
    pub limits: Vec<RateLimit>,
    pub source: UsageSource,
    pub observed_at_ms: i64,
}

/// Jetons d'une journée, au fuseau du VPS.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub struct DailyUsage {
    /// `AAAA-MM-JJ`.
    pub date: String,
    pub tokens: TokenUsage,
    /// `null` quand l'outil ne permet pas de le mesurer, et dans le détail par projet.
    #[serde(default)]
    pub habits: Option<Habits>,
}

/// Façon dont les conversations se relisent en une journée, sous-agents exclus.
///
/// À chaque réponse, le modèle relit toute la conversation. Le cache rend cette relecture bien moins
/// chère, sauf après une pause trop longue ou un changement de modèle.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(default)]
pub struct Habits {
    pub replies: u64,
    /// Somme des tokens relus ou lus pour ces réponses. Divisée par `replies` : taille moyenne.
    pub context_tokens: u64,
    /// Reprises après une pause plus longue que la durée du cache.
    pub cold_resumes: u32,
    /// Tokens relus sans cache à cause d'elles.
    pub cold_resume_tokens: u64,
    pub model_switches: u32,
    pub model_switch_tokens: u64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ToSchema)]
pub struct AccountUsage {
    pub account_id: String,
    pub tool: ToolId,
    /// `null` si aucun journal lisible n'existe sur la période.
    pub tokens: Option<TokenUsage>,
    pub daily: Vec<DailyUsage>,
    /// `null` si la CLI n'a encore rien transmis.
    pub rate_limits: Option<RateLimits>,
    /// Durées des fenêtres déjà vues et arrivées à échéance depuis. Le compte y repart de zéro, sauf s'il
    /// a servi ailleurs entre-temps.
    #[serde(default)]
    pub renewed_minutes: Vec<u32>,
    pub plan: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ToSchema)]
pub struct SessionUsage {
    pub session_id: String,
    pub conversation_id: String,
    pub tokens: Option<TokenUsage>,
    pub model: Option<String>,
    /// Part de la fenêtre de contexte occupée, si la CLI la donne.
    pub context_used_percent: Option<f64>,
    /// Estimation en dollars faite par la CLI au tarif public.
    pub cost_usd: Option<f64>,
    /// Tokens que la conversation fait relire à chaque message.
    #[serde(default)]
    pub context_tokens: Option<u64>,
    /// Fin de vie du cache de la conversation, d'après sa dernière réponse.
    #[serde(default)]
    pub cache_expires_at_ms: Option<i64>,
    pub observed_at_ms: Option<i64>,
}

/// Consommation du travail fait dans un projet, tous comptes confondus.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ToSchema)]
pub struct ProjectUsage {
    /// `null` pour ce qui s'est passé hors des projets connus.
    pub project_id: Option<String>,
    pub name: Option<String>,
    pub tokens: TokenUsage,
    pub daily: Vec<DailyUsage>,
    pub tools: Vec<ToolUsage>,
    pub last_used_at_ms: Option<i64>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ToSchema)]
pub struct ToolUsage {
    pub tool: ToolId,
    pub tokens: TokenUsage,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ToSchema)]
pub struct Usage {
    /// Nombre de jours couverts par les totaux.
    pub days: u32,
    /// Vrai tant que la première lecture des journaux n'est pas terminée.
    pub indexing: bool,
    pub accounts: Vec<AccountUsage>,
    pub sessions: Vec<SessionUsage>,
    /// Du plus gros au plus petit.
    #[serde(default)]
    pub projects: Vec<ProjectUsage>,
}
