//! Conversation d'une session Claude Code ou Codex, présentée comme un fil de messages.
//!
//! La session reste celle du terminal : le chat lit ce que l'outil a noté et lui transmet des
//! réponses. Rien n'est déduit de l'écran.
//!
//! Lecture : `GET /v1/sessions/{id}/chat` donne la fin du fil. Ensuite, `?epoch=…&since=…` ne donne
//! que les éléments ajoutés ou modifiés depuis cette révision ; l'app les fusionne par `id` et les
//! trie par `order`. Un `epoch` différent de celui envoyé signifie que tout a été renvoyé.
//! L'événement `changed` de sujet `chat`, avec l'identifiant de la session, invite à relire.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use utoipa::ToSchema;

use crate::usage::TokenUsage;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum ChatState {
    Ready,
    /// L'outil n'a pas encore commencé : il démarre, ou attend une réponse dans le terminal
    /// (dossier à approuver, connexion).
    Starting,
    /// Le fil est lisible, mais les questions et autorisations se règlent dans le terminal :
    /// session ouverte par une version de l'agent qui ne les transmettait pas.
    ReadOnly,
    /// L'outil installé est trop ancien pour le chat.
    ToolTooOld,
    /// L'outil a rendu le terminal au shell : le fil reste lisible, et la session peut être rouverte.
    Closed,
    /// Session interrompue : le fil reste lisible.
    Interrupted,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ToSchema)]
pub struct Chat {
    pub state: ChatState,
    pub epoch: String,
    pub revision: u64,
    /// Vrai si la réponse remplace tout ce que l'app connaissait.
    pub full: bool,
    /// Vrai si des éléments plus anciens existent : `?before=<order>` les donne.
    pub has_earlier: bool,
    pub items: Vec<ChatItem>,
    /// Éléments disparus depuis `since` (texte provisoire, conversation effacée).
    pub removed: Vec<String>,
    /// L'outil travaille.
    pub busy: bool,
    /// Ce qui attend une réponse, du plus ancien au plus récent. Toujours complet.
    pub requests: Vec<ChatRequest>,
    /// Sous-agents de la conversation. Toujours complet.
    pub agents: Vec<ChatAgent>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ToSchema)]
pub struct ChatItem {
    pub id: String,
    /// Position dans le fil, croissante.
    pub order: u64,
    pub at_ms: Option<i64>,
    pub content: ChatContent,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ToSchema)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum ChatContent {
    /// Message de l'utilisateur, écrit ici ou dans le terminal.
    User {
        text: String,
        images: u32,
    },
    /// Réponse, en Markdown. `streaming` : le texte arrive encore.
    Assistant {
        text: String,
        streaming: bool,
    },
    /// Raisonnement que l'outil a accepté de montrer.
    Reasoning {
        text: String,
    },
    Tool(ChatTool),
    Notice {
        kind: NoticeKind,
        text: Option<String>,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum NoticeKind {
    /// Commande « / » lancée ; `text` : la commande.
    Command,
    /// Ce qu'une commande « / » a répondu.
    Output,
    /// Contexte résumé.
    Compacted,
    /// Arrêt demandé par l'utilisateur.
    Interrupted,
    /// Erreur annoncée par l'outil.
    Error,
}

/// Ce que fait un outil, pour choisir son icône et sa phrase.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum ToolAction {
    Command,
    Read,
    Edit,
    Search,
    Web,
    Agent,
    Tasks,
    Question,
    Plan,
    Mcp,
    Other,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum ToolState {
    Running,
    Done,
    Failed,
    /// Refusé par l'utilisateur.
    Denied,
    /// Interrompu, ou jamais terminé.
    Stopped,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ToSchema)]
pub struct ChatTool {
    /// Nom donné par l'outil : `Bash`, `mcp__serveur__action`…
    pub name: String,
    pub action: ToolAction,
    pub state: ToolState,
    /// Phrase écrite par le modèle pour décrire l'appel, si elle existe.
    pub title: Option<String>,
    /// Ce sur quoi il porte : commande, fichier (relatif au dossier de la session), recherche, adresse.
    pub subject: Option<String>,
    /// Résultat en texte, coupé.
    pub output: Option<String>,
    pub output_truncated: bool,
    pub duration_ms: Option<u64>,
    pub files: Vec<FileChange>,
    /// Sous-agent lancé par cet appel.
    pub agent_id: Option<String>,
    pub tasks: Vec<ChatTask>,
    /// Questions posées, avec les réponses données.
    pub answers: Vec<GivenAnswer>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub struct FileChange {
    /// Relatif au dossier de la session quand le fichier s'y trouve.
    pub path: String,
    pub added: u32,
    pub removed: u32,
    /// Morceaux au format unifié (`@@ … @@`, puis ` `, `+`, `-`), sans en-tête de fichier.
    pub patch: String,
    pub truncated: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum TaskState {
    Pending,
    Active,
    Done,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub struct ChatTask {
    pub label: String,
    pub state: TaskState,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub struct GivenAnswer {
    pub question: String,
    /// Vide si la question a été écartée.
    pub answers: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ToSchema)]
pub struct ChatRequest {
    pub id: String,
    pub at_ms: i64,
    /// Sous-agent qui demande, si ce n'est pas la conversation principale.
    pub agent_id: Option<String>,
    pub content: RequestContent,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ToSchema)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum RequestContent {
    /// Autorisation d'utiliser un outil. `tool.files` montre la modification proposée.
    Approval {
        tool: Box<ChatTool>,
        reason: Option<String>,
        choices: Vec<ApprovalChoice>,
    },
    Questions {
        questions: Vec<ChatQuestion>,
    },
    /// Dossier à approuver avant que l'outil ne démarre. `allow_always` vaut pour les suivants.
    Folder {
        path: String,
        choices: Vec<ApprovalChoice>,
    },
    /// Plan à approuver, en Markdown.
    Plan {
        plan: String,
        choices: Vec<ApprovalChoice>,
    },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub struct ApprovalChoice {
    /// À renvoyer tel quel.
    pub id: String,
    pub effect: ChoiceEffect,
    /// Ce qui sera retenu, pour `allow_session` et `allow_always` : dossier, commande.
    pub scope: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum ChoiceEffect {
    AllowOnce,
    /// Accepte aussi la suite, jusqu'à la fin de la session.
    AllowSession,
    /// Accepte aussi la suite, dans les réglages de l'outil.
    AllowAlways,
    /// Accepte, et laisse passer sans demander les modifications de fichiers de la session.
    AcceptEdits,
    Deny,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub struct ChatQuestion {
    pub id: String,
    pub header: Option<String>,
    pub question: String,
    pub options: Vec<QuestionOption>,
    /// Plusieurs réponses possibles.
    pub multiple: bool,
    /// Une réponse libre est acceptée.
    pub free_text: bool,
    /// La réponse ne doit pas s'afficher en clair.
    pub secret: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub struct QuestionOption {
    pub label: String,
    pub description: Option<String>,
    /// Aperçu en texte ou en Markdown proposé avec l'option.
    pub preview: Option<String>,
}

/// Réponse à une demande : `POST /v1/sessions/{id}/chat/requests/{request}`.
///
/// Erreur `request_closed` (409) si elle a déjà reçu une réponse, ici ou dans le terminal.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum ChatReply {
    /// Choix d'une autorisation ou d'un plan. `message` accompagne un refus.
    Choice { id: String, message: Option<String> },
    /// Réponses par identifiant de question.
    Answers { answers: BTreeMap<String, Vec<String>> },
    /// Écarte les questions sans y répondre.
    Dismiss,
}

/// Message envoyé : `POST /v1/sessions/{id}/chat/messages`.
///
/// Erreur `request_pending` (409) tant qu'une demande attend : le texte y répondrait par accident.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub struct SendMessage {
    /// Peut être vide si une image est jointe.
    pub text: String,
    /// Images déposées par `POST /v1/sessions/{id}/images`, dans l'ordre.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub images: Vec<String>,
}

/// Image déposée pour une session, gardée quelques jours.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub struct SavedImage {
    /// À citer dans le message.
    pub id: String,
    /// Emplacement sur le serveur : collé dans un terminal, il joint l'image.
    pub path: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub struct ChatCommand {
    /// Sans la barre oblique.
    pub name: String,
    pub description: Option<String>,
    pub argument_hint: Option<String>,
    /// La commande ouvre un menu dans le terminal, que le chat ne peut pas montrer.
    pub terminal: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ToSchema)]
pub struct ChatAgent {
    pub id: String,
    /// Type de sous-agent, tel que l'outil le nomme.
    pub kind: Option<String>,
    pub title: Option<String>,
    pub state: ToolState,
    pub model: Option<String>,
    pub tokens: Option<TokenUsage>,
    pub started_at_ms: Option<i64>,
    pub ended_at_ms: Option<i64>,
    /// Dernière action, en quelques mots.
    pub activity: Option<String>,
}
