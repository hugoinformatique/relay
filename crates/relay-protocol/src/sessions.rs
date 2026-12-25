use serde::{Deserialize, Serialize};
use utoipa::ToSchema;

use crate::chat::ToolState;
use crate::queue::QueueHold;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum SessionKind {
    Shell,
    Claude,
    Codex,
    /// Outil du catalogue, nommé par `assistant`.
    Assistant,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum SessionState {
    Running,
    /// Le VPS ou tmux a redémarré : les processus sont perdus, la session peut être rouverte.
    Interrupted,
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct Session {
    pub id: String,
    pub name: String,
    pub kind: SessionKind,
    /// Outil du catalogue, pour le genre `assistant`.
    #[serde(default)]
    pub assistant: Option<String>,
    pub state: SessionState,
    pub cwd: String,
    pub account_id: Option<String>,
    /// Identifiant de conversation Claude ou Codex, quand il est connu avec certitude.
    pub conversation_id: Option<String>,
    /// Programme au premier plan, d'après tmux.
    pub foreground: Option<String>,
    /// Tâche en cours, annoncée par Claude Code ou Codex dans le titre du terminal.
    /// Absent si l'utilisateur a choisi le nom de la session.
    pub title: Option<String>,
    /// Une question ou une autorisation attend l'utilisateur.
    #[serde(default)]
    pub waiting: bool,
    /// L'outil travaille ou non, d'après lui-même. Absent quand il ne le dit pas : terminal, outil du
    /// catalogue, session que l'agent vient de retrouver.
    #[serde(default)]
    pub working: Option<bool>,
    /// Le compte a refusé la dernière demande : sa limite d'utilisation est atteinte.
    #[serde(default)]
    pub limited: bool,
    /// Sous-agents au travail, et ceux qui viennent de finir. Du plus ancien au plus récent.
    #[serde(default)]
    pub agents: Vec<SessionAgent>,
    /// Demandes à la suite, celle qui part comprise.
    #[serde(default)]
    pub queued: u32,
    /// Ce qui retient la suivante.
    #[serde(default)]
    pub queue_hold: Option<QueueHold>,
    pub cols: u16,
    pub rows: u16,
    /// Clients reliés en ce moment au terminal.
    pub viewers: u32,
    pub created_at_ms: i64,
    pub last_activity_ms: Option<i64>,
}

/// Sous-agent, tel qu'on le montre sous sa session. Le détail est dans le fil de la conversation.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub struct SessionAgent {
    pub id: String,
    pub kind: Option<String>,
    pub title: Option<String>,
    pub state: ToolState,
    pub started_at_ms: Option<i64>,
    pub ended_at_ms: Option<i64>,
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct CreateSession {
    pub kind: SessionKind,
    /// Outil à ouvrir, pour le genre `assistant`.
    #[serde(default)]
    pub assistant: Option<String>,
    /// Nom affiché. Par défaut, celui de l'outil, numéroté s'il est déjà pris dans ce dossier.
    pub name: Option<String>,
    /// Dossier de départ. Par défaut, le home.
    pub cwd: Option<String>,
    /// Compte à utiliser pour Claude ou Codex. Par défaut, celui de la CLI.
    pub account_id: Option<String>,
    pub cols: Option<u16>,
    pub rows: Option<u16>,
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct RenameSession {
    pub name: String,
}

/// Continuer une conversation avec un autre compte du même outil : `POST /v1/sessions/{id}/account`.
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct SwitchAccount {
    pub account_id: String,
}

/// Approbation des dossiers ouverts depuis Relay : `GET` et `PUT /v1/folders/trust`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub struct TrustFolders {
    /// Répondre oui à la place de l'utilisateur quand un outil demande s'il peut travailler dans un
    /// dossier. Les fichiers d'un dossier approuvé peuvent lancer du code.
    pub enabled: bool,
}
