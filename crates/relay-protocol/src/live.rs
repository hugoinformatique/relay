//! Ce que font les agents en ce moment, en assez peu d'octets pour une Dynamic Island.
//!
//! `GET /v1/live` le donne à une app ouverte ; une notification le porte, chiffré, à un iPhone fermé.
//! Une seule source pour l'île, l'écran verrouillé, les widgets et l'écran d'accueil de l'app.

use serde::{Deserialize, Serialize};
use utoipa::ToSchema;

use crate::chat::{ApprovalChoice, ToolAction};
use crate::sessions::SessionKind;

/// Du moins pressant au plus pressant.
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, ToSchema,
)]
#[serde(rename_all = "snake_case")]
pub enum LiveMood {
    /// A fini depuis peu.
    Done,
    /// Arrêté sur la limite de son compte.
    Limited,
    Working,
    /// Une question ou une autorisation attend.
    Asking,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub struct Live {
    pub at_ms: i64,
    /// Nom du serveur, tel qu'il se nomme lui-même.
    pub server: String,
    pub working: u32,
    pub waiting: u32,
    /// Les plus pressantes d'abord. Les sessions au repos n'y figurent pas.
    pub lines: Vec<LiveLine>,
    /// Sessions actives qui n'ont pas tenu dans `lines`.
    pub more: u32,
    /// La plus ancienne demande sans réponse.
    pub ask: Option<LiveAsk>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub struct LiveLine {
    pub session: String,
    pub name: String,
    /// Nom du dossier de travail.
    pub folder: Option<String>,
    pub kind: SessionKind,
    pub assistant: Option<String>,
    pub mood: LiveMood,
    /// Depuis quand elle est dans cet état.
    pub since_ms: i64,
    pub step: Option<LiveStep>,
    pub tasks: Option<LiveTasks>,
    /// Sous-agents au travail.
    pub agents: u32,
    /// Durée du travail qui vient de finir.
    pub worked_ms: Option<i64>,
}

/// Dernière action de l'outil.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub struct LiveStep {
    pub action: ToolAction,
    /// Phrase du modèle, sinon ce sur quoi porte l'action. Coupé.
    pub text: Option<String>,
}

/// Avancement annoncé par l'outil dans sa propre liste de tâches. Jamais estimé.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub struct LiveTasks {
    pub done: u32,
    pub total: u32,
    /// Tâche en cours.
    pub current: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub struct LiveAsk {
    pub session: String,
    /// À renvoyer à `POST /v1/sessions/{session}/chat/requests/{request}`.
    pub request: String,
    pub at_ms: i64,
    pub content: LiveAskContent,
    /// Autres demandes en attente, toutes sessions confondues.
    pub others: u32,
}

/// Une demande raccourcie. `partial` : le texte a été coupé, ou la réponse demande l'app.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum LiveAskContent {
    Approval {
        action: ToolAction,
        /// Nom donné par l'outil : `Bash`, `Edit`…
        tool: String,
        title: Option<String>,
        /// Commande, fichier ou adresse.
        subject: Option<String>,
        /// Lignes ajoutées et retirées, quand la demande porte sur des fichiers.
        added: Option<u32>,
        removed: Option<u32>,
        choices: Vec<ApprovalChoice>,
        partial: bool,
    },
    Question {
        /// Identifiant de la question, clé de la réponse.
        id: String,
        text: String,
        options: Vec<String>,
        /// Plusieurs questions, plusieurs réponses ou réponse secrète : à régler dans l'app.
        partial: bool,
    },
    Folder {
        path: String,
        choices: Vec<ApprovalChoice>,
    },
    Plan {
        excerpt: String,
        choices: Vec<ApprovalChoice>,
        partial: bool,
    },
}
