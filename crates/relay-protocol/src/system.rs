use serde::{Deserialize, Serialize};
use utoipa::ToSchema;

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct Health {
    pub version: String,
    /// Empreinte courte du binaire en cours d'exécution.
    pub build_id: String,
    pub api: String,
    /// Fonctions prises en charge, pour qu'une app récente s'adapte à un agent ancien.
    pub capabilities: Vec<String>,
    pub started_at_ms: i64,
    pub uptime_s: u64,
    pub host: HostInfo,
    /// `null` tant qu'un premier intervalle de mesure n'est pas écoulé.
    pub cpu_percent: Option<f32>,
    pub load_average: Option<[f32; 3]>,
    pub memory: Option<Capacity>,
    pub disk: Option<Capacity>,
    pub tmux: TmuxInfo,
    pub service: ServiceInfo,
    /// Adresses sur lesquelles l'agent écoute réellement.
    pub listening: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct HostInfo {
    pub hostname: String,
    pub os: String,
    pub kernel: String,
    pub arch: String,
    pub cpus: u32,
    pub uptime_s: Option<u64>,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, ToSchema)]
pub struct Capacity {
    pub total_bytes: u64,
    pub available_bytes: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct TmuxInfo {
    pub version: Option<String>,
    /// Vrai si Relay utilise son propre binaire tmux.
    pub bundled: bool,
    pub running: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum ServiceMode {
    Systemd,
    Detached,
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct ServiceInfo {
    pub mode: ServiceMode,
    /// Vrai si le service survit à la fermeture de toutes les connexions de l'utilisateur.
    pub linger: Option<bool>,
}

/// Ce qui manque au serveur et que seul un administrateur peut ajouter.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum Need {
    /// Les sessions s'arrêtent à la déconnexion.
    Linger,
    Git,
    /// Nécessaire aux scripts d'installation de Claude Code et de Codex.
    Curl,
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct Needs {
    pub missing: Vec<Need>,
    /// Commande unique qui règle tout. `null` si Relay ne sait pas l'écrire pour ce système.
    pub command: Option<String>,
    /// Vrai si l'utilisateur semble pouvoir l'exécuter lui-même.
    pub can_run: bool,
}

/// Appareil autorisé à parler à l'agent.
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct Device {
    pub id: String,
    pub name: String,
    pub created_at_ms: i64,
    pub last_seen_ms: Option<i64>,
    /// Vrai pour l'appareil qui fait la requête.
    pub current: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct PairingCode {
    /// Code à usage unique à saisir sur le nouvel appareil.
    pub code: String,
    pub expires_at_ms: i64,
}

/// iPhone du même compte Tailscale, à qui proposer ce serveur.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub struct PhoneOffer {
    /// Où l'app iPhone écoute, si elle attend un serveur.
    pub address: String,
    /// Lien à usage unique, accepté seulement s'il revient de cette adresse.
    pub link: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct ClaimPairing {
    pub code: String,
    pub device_name: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct DeviceCredentials {
    pub device_id: String,
    /// Remis une seule fois : l'agent n'en conserve que l'empreinte.
    pub token: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum JobState {
    Running,
    Succeeded,
    Failed,
}

/// Opération longue, suivie par `/v1/events` ou `/v1/jobs/{id}`.
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct Job {
    pub id: String,
    /// Nature de l'opération (`tool_install`, `tool_update`, `project_clone`).
    pub kind: String,
    /// Objet de l'opération, par exemple `claude`.
    pub subject: String,
    /// Commande exécutée, telle qu'affichée à l'utilisateur.
    pub command: String,
    pub state: JobState,
    pub started_at_ms: i64,
    pub finished_at_ms: Option<i64>,
    pub exit_code: Option<i32>,
    /// Fin de la sortie de la commande.
    pub output: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum UpdatePhase {
    Idle,
    Restarting,
    Succeeded,
    RolledBack,
    Failed,
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct UpdateStatus {
    pub phase: UpdatePhase,
    pub from: Option<String>,
    pub to: Option<String>,
    /// Raison du retour à l'ancienne version.
    pub reason: Option<String>,
    pub updated_at_ms: Option<i64>,
}

/// Sujet dont l'état a changé : le client recharge la ressource correspondante.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum Topic {
    Sessions,
    Projects,
    Tools,
    Accounts,
    Usage,
    /// Fil d'une session ; `id` est la sienne.
    Chat,
    Devices,
    Update,
    Mcp,
    Routines,
    Prompts,
}

/// Message reçu sur `/v1/events`.
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Event {
    /// Premier message, ou client trop en retard : tout recharger.
    Resync,
    Changed {
        topic: Topic,
        id: Option<String>,
    },
    Job {
        job: Job,
    },
}
