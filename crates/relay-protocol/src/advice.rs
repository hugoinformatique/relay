//! Réglages qui font consommer plus que nécessaire.

use serde::{Deserialize, Serialize};
use utoipa::ToSchema;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum FindingKind {
    /// Le cache est coupé : tout est relu au plein tarif.
    CacheOff,
    /// La durée du cache est ramenée à cinq minutes.
    CacheShort,
    /// Les outils MCP sont tous décrits à chaque message.
    ToolsUpfront,
    /// Une conversation trop longue n'est plus résumée d'elle-même.
    CompactionOff,
    /// Fichier de consignes plus long que ce que conseille Claude Code.
    LongInstructions,
}

/// Réglage de Claude Code à revoir. Aucune valeur de fichier n'est transmise.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub struct Finding {
    /// À passer à `/v1/advice/{id}/fix`.
    pub id: String,
    pub kind: FindingKind,
    pub path: String,
    /// Nom du réglage en cause.
    pub setting: Option<String>,
    /// Ligne du réglage, ou nombre de lignes du fichier de consignes.
    pub lines: Option<u32>,
    pub account_id: Option<String>,
    pub project_path: Option<String>,
    /// L'agent sait retirer ce réglage. Sinon, le fichier se modifie à la main.
    pub fixable: bool,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub struct Advice {
    pub findings: Vec<Finding>,
}
