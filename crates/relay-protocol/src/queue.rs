//! Demandes à la suite : l'agent les envoie une à une, quand l'outil a fini la précédente.

use serde::{Deserialize, Serialize};
use utoipa::ToSchema;

/// Ce qui retient la demande suivante. Rien, quand l'outil travaille encore.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum QueueHold {
    /// Mise en pause, ou outil arrêté par l'utilisateur.
    Paused,
    /// La limite du compte est atteinte : la suite part quand il revient.
    Limit,
    /// L'outil ne tourne plus : la session doit être rouverte.
    Closed,
    /// Une question ou une autorisation attend une réponse.
    Question,
    /// Le dernier envoi n'a pas abouti, ou son résultat est inconnu.
    Failed,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub struct QueuedMessage {
    pub id: String,
    pub at_ms: i64,
    pub text: String,
    /// Images déposées par `POST /v1/sessions/{id}/images`, dans l'ordre.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub images: Vec<String>,
    /// Reprend le travail arrêté par la limite du compte. Il n'y en a qu'une, en tête.
    #[serde(default)]
    pub resume: bool,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub struct Queue {
    /// Dans l'ordre d'envoi.
    pub items: Vec<QueuedMessage>,
    pub hold: Option<QueueHold>,
    /// Prochain envoi, quand la limite du compte le retient.
    pub resumes_at_ms: Option<i64>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub struct AddToQueue {
    /// Peut être vide si une image est jointe.
    pub text: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub images: Vec<String>,
    /// Voir `QueuedMessage::resume`.
    #[serde(default)]
    pub resume: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub struct SetQueue {
    pub paused: bool,
}
