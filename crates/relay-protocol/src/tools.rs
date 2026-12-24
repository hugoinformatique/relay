use serde::{Deserialize, Serialize};
use utoipa::ToSchema;

/// CLI d'agent IA prise en charge.
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize, ToSchema,
)]
#[serde(rename_all = "snake_case")]
pub enum ToolId {
    Claude,
    Codex,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum InstallMethod {
    /// Script officiel, dans le home.
    Native,
    Npm,
    Other,
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct Tool {
    pub id: ToolId,
    pub name: String,
    pub installed: bool,
    pub version: Option<String>,
    pub path: Option<String>,
    pub method: Option<InstallMethod>,
    /// Autres copies trouvées, que Relay n'utilise pas.
    pub other_paths: Vec<String>,
    /// Dernière version publiée. `null` si elle n'a pas pu être vérifiée.
    pub latest_version: Option<String>,
    pub update_available: Option<bool>,
    /// Commande qui serait exécutée pour l'installation.
    pub install_command: String,
    /// Commande qui serait exécutée pour la mise à jour.
    pub update_command: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum LoginState {
    LoggedIn,
    LoggedOut,
    Unknown,
}

/// Compte : une CLI et son dossier de configuration.
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct Account {
    pub id: String,
    pub tool: ToolId,
    pub label: String,
    pub config_dir: String,
    /// Vrai pour le compte utilisé quand on lance la CLI sans réglage.
    pub default: bool,
    pub login: LoginState,
    /// Identité renvoyée par la CLI, quand elle la donne.
    pub identity: Option<String>,
    /// Abonnement renvoyé par la CLI, quand elle le donne.
    pub plan: Option<String>,
    /// Fin de la connexion annoncée par la CLI. Codex n'en annonce pas.
    #[serde(default)]
    pub login_expires_at_ms: Option<i64>,
}

/// Mise à jour des outils sans intervention, quand aucune session ne s'en sert.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub struct AutoUpdate {
    pub enabled: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct Accounts {
    pub accounts: Vec<Account>,
    /// Dossiers de configuration repérés mais pas encore ajoutés.
    pub detected: Vec<DetectedAccount>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub struct DetectedAccount {
    pub tool: ToolId,
    pub label: String,
    pub config_dir: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct AddAccount {
    pub tool: ToolId,
    pub label: String,
    /// Dossier existant à adopter. Absent : un nouveau dossier est créé dans le home.
    pub config_dir: Option<String>,
}
