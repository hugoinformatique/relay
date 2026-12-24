use serde::{Deserialize, Serialize};
use utoipa::ToSchema;

/// Réglage de sécurité que Relay sait appliquer.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum Measure {
    /// SSH n'accepte plus que les clés.
    Ssh,
    Firewall,
    /// Bannissement des adresses qui échouent trop souvent.
    Bans,
    /// Mises à jour de sécurité installées seules.
    Updates,
}

/// Une protection du serveur, vue sans droits d'administrateur.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub struct Guard {
    /// `null` : un outil est en service, mais ses règles ne se lisent pas sans administrateur.
    pub active: Option<bool>,
    /// Programme qui s'en charge, par exemple `ufw`.
    pub by: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum Transport {
    Tcp,
    Udp,
}

/// Port ouvert par un programme du serveur sur une adresse visible de l'extérieur.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub struct PublicPort {
    pub port: u16,
    pub transport: Transport,
    /// Service habituel de ce port, par exemple `PostgreSQL`.
    pub service: Option<String>,
    /// Programme qui l'écoute. `null` s'il appartient à un autre utilisateur.
    pub program: Option<String>,
    /// Celui de SSH, toujours laissé ouvert.
    pub ssh: bool,
}

/// Ce qui empêche Relay d'appliquer ces réglages.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum Obstacle {
    /// Ni Debian ni Ubuntu avec systemd.
    System,
    /// L'utilisateur n'est pas administrateur.
    Admin,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum SecurityPhase {
    Applying,
    /// Attend la preuve qu'une nouvelle connexion aboutit.
    Confirm,
    Done,
    /// Aucune connexion n'a abouti : les réglages d'avant sont revenus.
    Undone,
    Cancelled,
    Failed,
}

/// Dernière application des réglages, depuis le démarrage du serveur.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub struct SecurityRun {
    /// À rapporter au serveur par une nouvelle connexion SSH pour confirmer.
    pub token: String,
    pub phase: SecurityPhase,
    /// Ce qui n'a pas été fait, par exemple `firewall_kept`. Un code inconnu est à ignorer.
    pub notes: Vec<String>,
}

/// Protection du serveur.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub struct Security {
    /// Connexion par clé seulement. Actif si Relay l'a réglé, sinon `null` : ce que SSH accepte se constate
    /// de l'extérieur.
    pub ssh: Guard,
    pub firewall: Guard,
    pub bans: Guard,
    pub updates: Guard,
    pub ports: Vec<PublicPort>,
    /// Les ports publiés par Docker passent à côté du pare-feu.
    pub docker: bool,
    pub reboot_required: bool,
    pub obstacle: Option<Obstacle>,
    /// Le script, tel qu'il sera exécuté.
    pub script: String,
    pub run: Option<SecurityRun>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub struct KeepPort {
    pub port: u16,
    pub transport: Transport,
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct Secure {
    pub measures: Vec<Measure>,
    /// Ports à laisser ouverts, en plus de celui de SSH.
    #[serde(default)]
    pub keep: Vec<KeepPort>,
}
