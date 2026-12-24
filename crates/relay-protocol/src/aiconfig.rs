//! MCP, skills et consignes, en lecture seule.

use serde::{Deserialize, Serialize};
use utoipa::ToSchema;

use crate::tools::ToolId;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum Scope {
    User,
    Project,
    /// Réglage privé à un projet, rangé dans la configuration de l'utilisateur.
    Local,
    Plugin,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum McpTransport {
    Stdio,
    Http,
    Sse,
    Unknown,
}

/// Serveur MCP. Les valeurs susceptibles de contenir un secret ne quittent jamais l'agent.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub struct McpServer {
    pub name: String,
    pub tool: ToolId,
    pub scope: Scope,
    pub account_id: Option<String>,
    pub project_path: Option<String>,
    pub transport: McpTransport,
    /// Programme lancé, sans ses arguments.
    pub command: Option<String>,
    /// Nombre d'arguments masqués.
    pub hidden_args: u32,
    /// Protocole et hôte seulement (`https://mcp.example.com`).
    pub origin: Option<String>,
    /// Noms des variables d'environnement, sans leur valeur.
    pub env_names: Vec<String>,
    /// Noms des en-têtes, sans leur valeur.
    pub header_names: Vec<String>,
    /// `null` si la configuration ne le dit pas.
    pub enabled: Option<bool>,
    pub source_path: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub struct Skill {
    pub name: String,
    pub description: Option<String>,
    pub tool: ToolId,
    pub scope: Scope,
    pub account_id: Option<String>,
    pub project_path: Option<String>,
    pub path: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub struct InstructionFile {
    /// Identifiant à passer à `/v1/config/instructions/{id}`.
    pub id: String,
    /// `CLAUDE.md`, `AGENTS.md`…
    pub name: String,
    pub tool: ToolId,
    pub scope: Scope,
    pub account_id: Option<String>,
    pub project_path: Option<String>,
    pub path: String,
    pub size_bytes: u64,
    pub modified_at_ms: Option<i64>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub struct InstructionContent {
    pub file: InstructionFile,
    pub content: String,
    pub truncated: bool,
}

/// Fichier de configuration illisible : signalé plutôt qu'ignoré.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub struct ConfigProblem {
    pub path: String,
    pub message: String,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub struct McpServers {
    pub servers: Vec<McpServer>,
    pub problems: Vec<ConfigProblem>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub struct Skills {
    pub skills: Vec<Skill>,
    pub problems: Vec<ConfigProblem>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub struct Instructions {
    pub files: Vec<InstructionFile>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum McpState {
    /// Le serveur a répondu.
    Connected,
    /// L'accès est enregistré ; la connexion elle-même n'a pas été essayée.
    SignedIn,
    NeedsLogin,
    Failed,
    Pending,
    Disabled,
    Unknown,
}

/// État d'un serveur MCP, d'après la CLI du compte.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub struct McpHealth {
    pub tool: ToolId,
    pub account_id: String,
    pub name: String,
    pub state: McpState,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub struct McpCheck {
    /// Une vérification est en cours.
    pub checking: bool,
    /// Fin de la dernière vérification.
    pub checked_at_ms: Option<i64>,
    pub servers: Vec<McpHealth>,
}

/// Serveur MCP à reconnecter.
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct McpLogin {
    pub account_id: String,
    pub name: String,
}
