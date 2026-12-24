use serde::{Deserialize, Serialize};
use utoipa::ToSchema;

/// Port ouvert sur le serveur par un programme de l'utilisateur lancé dans un projet, et qui répond en
/// HTTP : l'app en développement d'un dépôt ou d'un de ses worktrees.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub struct Port {
    pub port: u16,
    /// Adresse à joindre depuis le serveur lui-même : `127.0.0.1` ou `::1`.
    pub host: String,
    /// Programme qui écoute, par exemple `node`.
    pub program: String,
    pub project_id: String,
    /// Racine du projet ou du worktree où il a été lancé.
    pub folder: String,
    /// Branche de ce dossier. `None` hors de Git ou détaché.
    pub branch: Option<String>,
    /// Vrai si l'accueil est une page. Sinon, sans doute une API.
    pub page: bool,
}
