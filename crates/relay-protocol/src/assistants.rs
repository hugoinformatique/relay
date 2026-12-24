use serde::{Deserialize, Serialize};
use utoipa::ToSchema;

/// Outil IA d'un autre éditeur que ceux de [`crate::tools`], ouvert tel quel dans un terminal : ni
/// chat, ni comptes, ni consommation.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub struct Assistant {
    pub id: String,
    pub name: String,
    pub vendor: String,
    /// Fait pour les modèles de plusieurs éditeurs, pas seulement du sien.
    pub open: bool,
    pub homepage: String,
    pub installed: bool,
    pub version: Option<String>,
    pub path: Option<String>,
    pub install_command: String,
    /// `null` si Relay ne sait pas mettre à jour la copie trouvée.
    pub update_command: Option<String>,
}
