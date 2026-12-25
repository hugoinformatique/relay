use serde::{Deserialize, Serialize};
use utoipa::ToSchema;

use crate::chat::FileChange;

/// Dossiers dans lesquels l'agent cherche des projets.
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct Roots {
    pub roots: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct Project {
    /// Identifiant stable, dérivé du chemin.
    pub id: String,
    pub name: String,
    pub path: String,
    /// `null` si le dossier n'est pas un dépôt Git ou si Git a échoué.
    pub git: Option<GitSummary>,
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct GitSummary {
    /// `null` si HEAD est détaché.
    pub branch: Option<String>,
    /// Commit courant, abrégé. `null` dans un dépôt sans commit.
    pub head: Option<String>,
    pub upstream: Option<String>,
    pub ahead: Option<u32>,
    pub behind: Option<u32>,
    pub staged: u32,
    pub modified: u32,
    pub untracked: u32,
    pub conflicted: u32,
    pub last_commit: Option<Commit>,
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct ProjectDetail {
    #[serde(flatten)]
    pub project: Project,
    /// Adresse du dépôt distant, sans identifiants.
    pub remote_url: Option<String>,
    pub files: Vec<ChangedFile>,
    /// Vrai si la liste des fichiers a été raccourcie.
    pub files_truncated: bool,
    pub worktrees: Vec<Worktree>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum ChangeKind {
    Added,
    Modified,
    Deleted,
    Renamed,
    Untracked,
    Conflicted,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub struct ChangedFile {
    pub path: String,
    pub change: ChangeKind,
    pub staged: bool,
}

/// Travail pas encore enregistré, tel qu'il le serait : `GET /v1/projects/{id}/changes`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub struct Changes {
    /// `null` si HEAD est détaché.
    pub branch: Option<String>,
    /// Commit d'où partent ces modifications. `null` dans un dépôt sans commit.
    pub head: Option<String>,
    pub files: Vec<UnsavedFile>,
    /// Vrai si la liste des fichiers a été raccourcie.
    pub truncated: bool,
    /// Une fusion ou un déplacement de commits est à finir d'abord, dans le terminal.
    pub unfinished: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub struct UnsavedFile {
    /// Sans `patch` pour un fichier binaire, vide, trop gros, ou renommé tel quel.
    #[serde(flatten)]
    pub file: FileChange,
    pub change: ChangeKind,
    /// Ancien chemin d'un fichier renommé.
    pub from: Option<String>,
    /// Change avec le contenu. À rendre dans `CommitChanges`, pour n'enregistrer que ce qui a été lu.
    pub stamp: String,
}

/// `POST /v1/projects/{id}/commit`.
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct CommitChanges {
    pub message: String,
    /// `head` de la relecture.
    pub head: Option<String>,
    /// Fichiers à enregistrer, en entier. Les autres restent comme ils sont.
    pub files: Vec<ReadFile>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub struct ReadFile {
    pub path: String,
    pub stamp: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct Worktree {
    pub path: String,
    pub branch: Option<String>,
    pub head: Option<String>,
    pub main: bool,
}

/// Copie de travail retirée : `DELETE /v1/projects/{id}/copies`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub struct RemovedCopy {
    /// Branche gardée : ses commits ne sont pas tous ailleurs, ou Relay ne l'a pas créée.
    pub kept_branch: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct Branch {
    pub name: String,
    pub current: bool,
    pub remote: bool,
    pub upstream: Option<String>,
    pub ahead: Option<u32>,
    pub behind: Option<u32>,
    pub last_commit: Option<Commit>,
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct Commit {
    pub hash: String,
    pub short_hash: String,
    pub subject: String,
    pub author: String,
    pub committed_at_ms: i64,
}

/// Historique de plusieurs branches à la fois, de quoi les dessiner.
#[derive(Debug, Clone, Default, Serialize, Deserialize, ToSchema)]
pub struct Graph {
    /// Du plus récent au plus ancien, un commit toujours avant ses parents.
    pub commits: Vec<GraphCommit>,
    /// Commit sur lequel se trouve le dossier du projet.
    pub head: Option<String>,
    /// Branches locales dont le dernier commit est trop ancien pour figurer ici.
    pub others: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct GraphCommit {
    pub commit: Commit,
    /// Identifiants complets, le premier est la branche suivie. Un parent absent de la liste est plus
    /// ancien que ce qu'elle montre.
    pub parents: Vec<String>,
    /// Branches qui en sont là.
    pub refs: Vec<GraphRef>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub struct GraphRef {
    pub name: String,
    pub remote: bool,
    pub current: bool,
    /// Branche par défaut du dépôt.
    pub main: bool,
    /// Ouverte dans un autre dossier de travail, souvent par un agent.
    pub worktree: bool,
}

/// Création d'un projet : dossier vide, ou clone si `clone_url` est fourni.
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct CreateProject {
    /// Nom du dossier. Déduit de l'adresse pour un clone.
    pub name: Option<String>,
    /// Dossier racine qui recevra le projet. Doit être l'une des racines réglées.
    pub root: String,
    pub clone_url: Option<String>,
}
