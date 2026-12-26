//! Tâches programmées : une demande que l'agent lance seul, à l'heure dite, app fermée ou non.
//!
//! Chaque passage ouvre une session ordinaire. Une autorisation y attend l'utilisateur comme ailleurs :
//! une tâche programmée n'a aucun droit de plus.

use serde::{Deserialize, Serialize};
use utoipa::ToSchema;

use crate::sessions::SessionKind;

#[derive(
    Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize, ToSchema,
)]
#[serde(rename_all = "snake_case")]
pub enum Weekday {
    Monday,
    Tuesday,
    Wednesday,
    Thursday,
    Friday,
    Saturday,
    Sunday,
}

/// Quand la tâche passe, à l'heure du fuseau de la tâche.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Rhythm {
    Once {
        at_ms: i64,
    },
    /// Au moins un jour. Tous les jours : les sept.
    Weekly {
        days: Vec<Weekday>,
        /// `HH:MM`, sur 24 heures.
        at: String,
    },
    /// Un mois plus court passe son dernier jour.
    Monthly {
        /// De 1 à 31.
        day: u8,
        at: String,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum RoutineOutcome {
    /// L'outil travaille.
    Running,
    /// Une question ou une autorisation attend l'utilisateur.
    Waiting,
    Done,
    /// La session n'a pas pu s'ouvrir, ou l'outil s'est arrêté avant la fin. `reason` dit pourquoi.
    Failed,
    /// La limite du compte est atteinte : la demande repart quand il revient.
    Limited,
    /// Le serveur était éteint, ou le passage précédent durait encore.
    Skipped,
}

/// Un passage de la tâche.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub struct RoutineRun {
    pub id: String,
    /// Heure prévue, ou celle du lancement à la main.
    pub at_ms: i64,
    pub ended_at_ms: Option<i64>,
    pub outcome: RoutineOutcome,
    /// Session du passage, tant qu'elle existe.
    pub session_id: Option<String>,
    /// Code stable : celui de l'erreur, `server_off` ou `still_running`.
    pub reason: Option<String>,
    /// Début de la dernière réponse de l'outil.
    pub summary: Option<String>,
}

/// Ce que l'utilisateur choisit : `POST /v1/routines` et `PUT /v1/routines/{id}`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub struct RoutineSettings {
    pub name: String,
    /// La demande envoyée à l'outil.
    pub text: String,
    /// Claude ou Codex.
    pub kind: SessionKind,
    pub cwd: String,
    /// Compte à utiliser. Par défaut, celui de la CLI.
    #[serde(default)]
    pub account_id: Option<String>,
    /// Travailler dans une copie du projet, toujours la même, plutôt que dans le dossier.
    #[serde(default)]
    pub copy: bool,
    pub rhythm: Rhythm,
    /// Fuseau de l'appareil qui l'a réglée, `Europe/Paris`.
    pub timezone: String,
    pub enabled: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub struct Routine {
    pub id: String,
    #[serde(flatten)]
    pub settings: RoutineSettings,
    /// Dossier du projet, quand `cwd` est dans une de ses copies.
    pub project_path: Option<String>,
    /// Absent si la tâche est arrêtée ou n'a plus de passage à venir.
    pub next_at_ms: Option<i64>,
    /// Derniers passages, le plus récent d'abord.
    pub runs: Vec<RoutineRun>,
    pub created_at_ms: i64,
}
