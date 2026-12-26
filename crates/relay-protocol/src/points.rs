//! Retour en arrière : l'état des fichiers du projet avant chaque demande, gardé dans Git.
//!
//! Un point ne touche ni à la branche, ni aux commits, ni à ce qui est préparé pour le prochain. Le
//! rétablir ne change que les fichiers, et garde d'abord leur état présent.

use serde::{Deserialize, Serialize};
use utoipa::ToSchema;

use crate::chat::FileChange;

/// Ce qui empêche de garder des points.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum PointsAccess {
    Ready,
    /// Le dossier n'est pas dans un dépôt Git, ou le dépôt n'a aucun commit.
    NoRepository,
    /// Trop de fichiers non suivis pour les garder à chaque demande.
    TooLarge,
    /// Terminal, ou outil du catalogue.
    Unsupported,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum PointKind {
    /// Pris juste avant une demande.
    Request,
    /// Pris juste avant un retour en arrière : il permet de l'annuler.
    Restore,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub struct Point {
    pub id: String,
    pub kind: PointKind,
    pub at_ms: i64,
    /// Début de la demande qui a suivi.
    pub text: Option<String>,
}

/// `GET /v1/sessions/{id}/points`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub struct Points {
    pub access: PointsAccess,
    /// Le plus récent d'abord.
    pub items: Vec<Point>,
}

/// Ce que changerait un retour : `GET /v1/sessions/{id}/points/{point}`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub struct PointDetail {
    #[serde(flatten)]
    pub point: Point,
    /// De l'état présent vers celui du point : une ligne ajoutée depuis y est retirée.
    pub files: Vec<FileChange>,
    pub files_total: u32,
    /// Fichiers trop lourds pour être gardés : ils resteront tels quels.
    pub skipped: Vec<String>,
    /// Commits faits depuis. Ils restent dans l'historique.
    pub commits_since: Option<u32>,
    /// Autres sessions ouvertes dans le même dossier, dont le travail serait touché.
    pub shared_with: Vec<String>,
}

/// `POST /v1/sessions/{id}/points/{point}/restore`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub struct Restored {
    pub files: u32,
    /// État gardé juste avant : le rétablir annule ce retour.
    pub undo: Point,
}
