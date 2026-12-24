//! Bibliothèque de skills : banques sur GitHub, aperçu avant installation, retrait.
//!
//! Une skill vient d'un inconnu et parle à un agent qui agit : rien ne s'installe sans qu'on ait pu
//! lire exactement ce qui le sera. `commit` lie l'installation à l'aperçu.

use serde::{Deserialize, Serialize};
use utoipa::ToSchema;

use crate::tools::ToolId;

/// Dépôt GitHub public qui contient des skills.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub struct Bank {
    /// `propriétaire/dépôt`.
    pub source: String,
    pub title: String,
    /// À quoi elle sert, en une phrase simple.
    pub summary: String,
}

/// Skill conseillée à quelqu'un qui débute.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub struct Pick {
    pub source: String,
    /// Dossier de la skill dans le dépôt.
    pub path: String,
    pub name: String,
    /// Ce qu'elle apporte, en une phrase simple.
    pub summary: String,
    pub theme: PickTheme,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum PickTheme {
    /// Sites et interfaces.
    Interface,
    /// Méthode de travail de l'agent.
    Method,
    /// Qualité, sécurité et vitesse.
    Quality,
    /// Documents, données et mise en ligne.
    Services,
}

/// Skill installée par Relay.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub struct InstalledSkill {
    pub id: String,
    pub name: String,
    pub source: String,
    pub path: String,
    pub commit: String,
    /// Empreinte Git du dossier installé : une autre dans la banque signale une nouvelle version.
    pub tree: String,
    pub tools: Vec<ToolId>,
    pub folders: Vec<String>,
    pub installed_at_ms: i64,
    /// Fichiers changés, ajoutés ou effacés depuis l'installation.
    pub modified: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub struct Library {
    pub banks: Vec<Bank>,
    pub picks: Vec<Pick>,
    pub installed: Vec<InstalledSkill>,
}

/// Skill trouvée dans une banque.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub struct BankSkill {
    pub path: String,
    pub name: String,
    pub description: Option<String>,
    pub tree: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub struct BankContent {
    pub source: String,
    pub commit: String,
    pub committed_at_ms: Option<i64>,
    pub skills: Vec<BankSkill>,
    /// Vrai si la liste a été coupée.
    pub truncated: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub struct SkillFile {
    pub path: String,
    pub size_bytes: u64,
    /// Programme que l'agent pourrait lancer.
    pub program: bool,
}

/// Ce qu'il faut savoir avant d'accepter une skill.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum SkillWarning {
    /// Contient des programmes.
    Programs,
    /// Lance des commandes dès son chargement par Claude Code.
    RunsOnLoad,
    /// Dispense certains outils de demander l'autorisation.
    SkipsPermission,
    /// Branche ses propres automatismes (hooks).
    Hooks,
}

/// Tout ce qui serait installé.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub struct SkillPreview {
    pub source: String,
    pub commit: String,
    pub path: String,
    /// Nom du dossier à créer.
    pub name: String,
    pub description: Option<String>,
    pub tree: String,
    /// `SKILL.md` en entier, ou son début.
    pub content: String,
    pub truncated: bool,
    pub files: Vec<SkillFile>,
    pub warnings: Vec<SkillWarning>,
    /// Licence reconnue, `null` si aucune ne l'est.
    pub license: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub struct InstallSkill {
    pub source: String,
    /// Celui de l'aperçu accepté.
    pub commit: String,
    pub path: String,
    pub tools: Vec<ToolId>,
    /// Remplace aussi une skill installée par Relay puis modifiée à la main.
    #[serde(default)]
    pub replace: bool,
}
