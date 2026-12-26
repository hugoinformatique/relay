//! Tickets GitHub des projets, lus par `gh`. Leur contenu peut venir de n'importe qui.

use serde::{Deserialize, Serialize};
use utoipa::ToSchema;

use crate::pulls::{PullAccess, PullComment};
use crate::sessions::SessionKind;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub struct IssueLabel {
    pub name: String,
    /// Six chiffres hexadécimaux, sans dièse.
    pub color: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub struct Issue {
    pub number: u32,
    pub title: String,
    pub url: String,
    pub author: Option<String>,
    /// Confié au compte connecté.
    pub mine: bool,
    pub assignees: Vec<String>,
    pub labels: Vec<IssueLabel>,
    pub comments: Option<u32>,
    pub created_at_ms: Option<i64>,
    pub updated_at_ms: Option<i64>,
    /// Pull requests ouvertes qui le fermeraient.
    pub pulls: Vec<u32>,
    /// Session que Relay a ouverte pour lui, tant qu'elle existe.
    pub session_id: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub struct IssueRepository {
    /// `proprietaire/depot`.
    pub name: String,
    /// Projets du serveur dont c'est le dépôt distant, au moins un.
    pub projects: Vec<String>,
    /// Faux si GitHub n'a pas montré ce dépôt à ce compte, ou si ses tickets sont fermés.
    pub readable: bool,
    /// Tickets ouverts, le dernier modifié d'abord.
    pub issues: Vec<Issue>,
    /// Nombre total de tickets ouverts : `issues` peut en montrer moins.
    pub open: Option<u32>,
}

/// `GET /v1/issues`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub struct Issues {
    pub access: PullAccess,
    pub me: Option<String>,
    pub repositories: Vec<IssueRepository>,
    pub read_at_ms: i64,
}

/// `GET /v1/projects/{id}/issues/{number}`.
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct IssueDetail {
    #[serde(flatten)]
    pub issue: Issue,
    pub repository: String,
    pub open: bool,
    pub body: String,
    pub comments_list: Vec<PullComment>,
    /// Des commentaires plus anciens manquent.
    pub discussion_truncated: bool,
}

/// Confie un ticket à un agent, dans une copie du projet : `POST /v1/projects/{id}/issues/{number}/start`.
/// Il ouvre la pull request ; personne d'autre que l'utilisateur ne la fusionne.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub struct StartIssue {
    /// Claude ou Codex.
    pub kind: SessionKind,
    #[serde(default)]
    pub account_id: Option<String>,
    /// Consignes ajoutées par l'utilisateur.
    #[serde(default)]
    pub note: Option<String>,
}
