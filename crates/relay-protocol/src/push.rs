//! Notifications d'un iPhone : clé du compte développeur, inscription de l'appareil, activité en cours.
//!
//! L'agent parle directement à Apple. Ce qu'il envoie est chiffré avec une clé créée par l'iPhone :
//! Apple transporte la notification sans pouvoir la lire.

use serde::{Deserialize, Serialize};
use utoipa::ToSchema;

/// Serveur d'Apple qui connaît le jeton : une app lancée par Xcode n'a pas le même que celle de
/// TestFlight ou de l'App Store.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum PushEnvironment {
    Sandbox,
    Production,
}

/// Clé APNs du compte développeur : `PUT /v1/push/key`. Jamais rendue ensuite.
#[derive(Clone, Serialize, Deserialize, ToSchema)]
pub struct PushKey {
    /// Dix caractères, affichés par Apple à côté de la clé.
    pub key_id: String,
    /// Identifiant de l'équipe, dix caractères.
    pub team_id: String,
    /// Contenu du fichier `.p8`.
    pub pem: String,
}

impl std::fmt::Debug for PushKey {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.debug_struct("PushKey").field("key_id", &self.key_id).finish_non_exhaustive()
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub struct PushKeyInfo {
    pub key_id: String,
    pub team_id: String,
}

/// Ce que l'utilisateur veut recevoir.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(default)]
pub struct PushPreferences {
    /// Activité en direct : Dynamic Island et écran verrouillé.
    pub activity: bool,
    /// Questions et autorisations.
    pub asks: bool,
    /// Un agent a fini.
    pub done: bool,
    /// Un compte a atteint sa limite.
    pub limits: bool,
}

impl Default for PushPreferences {
    fn default() -> Self {
        Self { activity: true, asks: true, done: true, limits: true }
    }
}

/// Inscription de l'appareil qui appelle : `PUT /v1/push/device`. Remplace la précédente.
#[derive(Clone, Serialize, Deserialize, ToSchema)]
pub struct PushDevice {
    pub environment: PushEnvironment,
    /// Identifiant de l'app.
    pub bundle: String,
    /// Clé AES de 256 bits créée par l'appareil, en base64.
    pub seal_key: String,
    /// Jeton des notifications ordinaires. Absent si l'utilisateur les a refusées.
    #[serde(default)]
    pub alert_token: Option<String>,
    /// Jeton qui permet de lancer une activité app fermée.
    #[serde(default)]
    pub start_token: Option<String>,
    #[serde(default)]
    pub preferences: PushPreferences,
}

impl std::fmt::Debug for PushDevice {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("PushDevice")
            .field("environment", &self.environment)
            .field("bundle", &self.bundle)
            .field("alert", &self.alert_token.is_some())
            .field("start", &self.start_token.is_some())
            .field("preferences", &self.preferences)
            .finish_non_exhaustive()
    }
}

/// Activité affichée par l'appareil : `PUT /v1/push/activity`. Sans jeton : elle est terminée.
#[derive(Clone, Serialize, Deserialize, ToSchema)]
pub struct PushActivity {
    #[serde(default)]
    pub token: Option<String>,
    /// Début de l'activité : iOS les arrête toutes après huit heures.
    pub started_at_ms: i64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub struct PushStatus {
    /// Clé enregistrée, sans son contenu.
    pub key: Option<PushKeyInfo>,
    /// Cet appareil est inscrit.
    pub registered: bool,
    /// L'agent connaît le jeton d'une activité affichée par cet appareil.
    pub activity: bool,
    pub last: Option<PushOutcome>,
}

/// Dernier envoi pour cet appareil.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub struct PushOutcome {
    pub at_ms: i64,
    pub accepted: bool,
    /// Raison donnée par Apple (`BadDeviceToken`…), ou `unreachable`.
    pub reason: Option<String>,
}
