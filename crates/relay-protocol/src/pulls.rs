//! Pull requests des projets hébergés sur GitHub, lues par `gh`, l'outil officiel de GitHub.

use serde::{Deserialize, Serialize};
use utoipa::ToSchema;

use crate::chat::FileChange;

/// Ce qui permet, ou empêche, de lire GitHub.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum PullAccess {
    Ready,
    /// `gh` n'est pas installé.
    ToolMissing,
    /// `gh` n'est connecté à aucun compte.
    SignedOut,
    /// Aucun projet n'a son dépôt distant sur GitHub.
    NoRepository,
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct Pulls {
    pub access: PullAccess,
    /// Nom du compte GitHub connecté.
    pub me: Option<String>,
    pub repositories: Vec<PullRepository>,
    pub read_at_ms: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct PullRepository {
    /// `proprietaire/depot`.
    pub name: String,
    /// Projets du serveur dont c'est le dépôt distant, au moins un.
    pub projects: Vec<String>,
    /// Faux si GitHub n'a pas montré ce dépôt à ce compte.
    pub readable: bool,
    /// Pull requests ouvertes, la dernière modifiée d'abord.
    pub pulls: Vec<Pull>,
    /// Nombre total de pull requests ouvertes : `pulls` peut en montrer moins.
    pub open: Option<u32>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum CheckState {
    Passed,
    Failed,
    Running,
    Skipped,
}

/// Ce que les relectures décident, selon les règles du dépôt.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum PullDecision {
    Approved,
    ChangesRequested,
    Required,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum PullState {
    Open,
    Merged,
    Closed,
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct Pull {
    pub number: u32,
    pub title: String,
    pub url: String,
    pub state: PullState,
    /// `null` si le compte n'existe plus.
    pub author: Option<String>,
    /// Ouverte par le compte connecté.
    pub mine: bool,
    /// Une relecture est demandée au compte connecté, ou à une de ses équipes.
    pub asked: bool,
    /// Le compte connecté a déjà relu ce dernier commit.
    pub reviewed: bool,
    pub draft: bool,
    /// Branche proposée, et celle qui la recevrait.
    pub branch: String,
    pub base: String,
    /// Commit proposé, à redonner pour relire ou fusionner : c'est celui-là qui a été lu.
    pub head: String,
    pub added: u32,
    pub removed: u32,
    pub changed_files: u32,
    pub comments: Option<u32>,
    pub created_at_ms: Option<i64>,
    pub updated_at_ms: Option<i64>,
    /// Verdict de toutes les vérifications. `null` s'il n'y en a aucune.
    pub checks: Option<CheckState>,
    /// `null` si le dépôt n'exige aucune relecture.
    pub decision: Option<PullDecision>,
    /// `null` tant que GitHub ne l'a pas calculé.
    pub conflict: Option<bool>,
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct PullCheck {
    pub name: String,
    pub state: CheckState,
    /// Le dépôt l'exige avant de fusionner.
    pub required: bool,
    pub url: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum PullVerdict {
    Approve,
    RequestChanges,
    Comment,
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct PullReview {
    pub author: Option<String>,
    pub verdict: PullVerdict,
    pub body: String,
    pub at_ms: Option<i64>,
    /// Porte sur un commit plus ancien que le dernier.
    pub outdated: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct PullComment {
    pub author: Option<String>,
    pub body: String,
    pub at_ms: Option<i64>,
}

/// Discussion attachée à une ligne.
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct PullThread {
    pub path: String,
    pub line: Option<u32>,
    pub resolved: bool,
    pub outdated: bool,
    pub comments: Vec<PullComment>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum MergeMethod {
    /// Un commit de fusion garde l'historique tel quel.
    Merge,
    /// Tout est réuni en un seul commit.
    Squash,
    /// Chaque commit est rejoué sur la branche d'arrivée.
    Rebase,
}

/// Ce que GitHub répondrait à une demande de fusion.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum MergeReadiness {
    Ready,
    /// Possible, mais une vérification facultative échoue ou n'est pas finie.
    Unstable,
    /// Une règle du dépôt n'est pas remplie : relecture ou vérification.
    Blocked,
    /// La branche doit d'abord recevoir les derniers changements.
    Behind,
    Conflict,
    Draft,
    /// GitHub ne l'a pas encore calculé.
    Unknown,
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct PullDetail {
    #[serde(flatten)]
    pub pull: Pull,
    /// `proprietaire/depot`.
    pub repository: String,
    pub body: String,
    pub commits: Option<u32>,
    pub checks_list: Vec<PullCheck>,
    /// Nombre total de vérifications : `checks_list` peut en montrer moins.
    pub checks_total: u32,
    /// Comptes et équipes dont la relecture est attendue.
    pub waiting_for: Vec<String>,
    /// Dernier avis de chacun.
    pub opinions: Vec<PullReview>,
    /// Relectures accompagnées d'un texte, de la plus ancienne à la plus récente.
    pub reviews: Vec<PullReview>,
    pub comments_list: Vec<PullComment>,
    pub threads: Vec<PullThread>,
    /// Vrai si une partie de la discussion ne figure pas ici.
    pub discussion_truncated: bool,
    /// Un fichier sans `patch` est binaire ou trop gros pour GitHub.
    pub files: Vec<FileChange>,
    /// Vrai si la liste des fichiers a été raccourcie.
    pub files_truncated: bool,
    pub merge: MergeReadiness,
    /// Façons de fusionner permises par le dépôt, l'habituelle d'abord.
    pub methods: Vec<MergeMethod>,
    /// Le compte connecté a le droit de fusionner dans ce dépôt.
    pub can_merge: bool,
    /// Fusion déjà demandée : GitHub la fera à son tour, ou une fois les vérifications passées.
    pub merge_pending: bool,
}

/// Avis à publier sur GitHub, au nom du compte connecté.
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct ReviewPull {
    pub verdict: PullVerdict,
    /// Facultatif pour un accord, obligatoire sinon.
    #[serde(default)]
    pub body: String,
    /// Commit lu.
    pub head: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct MergePull {
    pub method: MergeMethod,
    /// Commit lu : GitHub refuse la fusion si un autre a été poussé depuis.
    pub head: String,
}

/// État relu sur GitHub après une demande de fusion.
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct Merged {
    pub state: PullState,
    /// Acceptée, mais pas encore faite.
    pub pending: bool,
}
