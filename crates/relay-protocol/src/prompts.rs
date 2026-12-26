//! Demandes enregistrées : les phrases qui reviennent, gardées sur le serveur pour tous les appareils.

use serde::{Deserialize, Serialize};
use utoipa::ToSchema;

/// `POST /v1/prompts` et `PUT /v1/prompts/{id}`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub struct PromptSettings {
    pub name: String,
    pub text: String,
    /// Projet où la proposer. Partout, s'il est absent.
    #[serde(default)]
    pub project_path: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub struct SavedPrompt {
    pub id: String,
    #[serde(flatten)]
    pub settings: PromptSettings,
    pub created_at_ms: i64,
}
