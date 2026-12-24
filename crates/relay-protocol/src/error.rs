use serde::{Deserialize, Serialize};
use utoipa::ToSchema;

/// Corps de toute réponse d'erreur.
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct ErrorBody {
    pub error: ErrorDetail,
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct ErrorDetail {
    /// Code stable, destiné au programme (`session_not_found`).
    pub code: String,
    /// Explication technique en anglais. Le texte montré à l'utilisateur est écrit dans l'app.
    pub message: String,
}
