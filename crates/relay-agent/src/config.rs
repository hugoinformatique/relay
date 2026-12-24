//! Réglages de l'agent, dans `~/.config/relay/config.json`.

use std::io;
use std::path::PathBuf;
use std::sync::{Mutex, PoisonError};

use relay_protocol::DEFAULT_PORT;
use relay_protocol::tools::ToolId;
use serde::{Deserialize, Serialize};

use crate::paths::Paths;
use crate::util::{read_json, write_json};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub port: u16,
    /// Écouter aussi sur Tailscale. À `false`, seul un tunnel SSH donne accès à l'agent.
    pub tailscale: bool,
    /// Dossiers de projets. Absent : ceux trouvés par défaut dans le home.
    pub roots: Option<Vec<PathBuf>>,
    /// Comptes ajoutés, en plus du compte par défaut de chaque CLI.
    pub accounts: Vec<SavedAccount>,
    /// Mettre à jour les outils dès qu'aucune session ne s'en sert.
    pub auto_update: bool,
    /// Approuver sans demander les dossiers ouverts depuis Relay.
    pub trust_folders: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SavedAccount {
    pub id: String,
    pub tool: ToolId,
    pub label: String,
    pub config_dir: PathBuf,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            port: DEFAULT_PORT,
            tailscale: true,
            roots: None,
            accounts: Vec::new(),
            auto_update: false,
            trust_folders: false,
        }
    }
}

#[derive(Debug)]
pub struct Config {
    path: PathBuf,
    settings: Mutex<Settings>,
}

impl Config {
    pub fn load(paths: &Paths) -> io::Result<Self> {
        let path = paths.config().join("config.json");
        let settings = read_json(&path)?.unwrap_or_default();
        Ok(Self { path, settings: Mutex::new(settings) })
    }

    pub fn get(&self) -> Settings {
        self.settings.lock().unwrap_or_else(PoisonError::into_inner).clone()
    }

    /// Modifie et enregistre. En cas d'échec d'écriture, rien ne change en mémoire.
    pub fn update<T>(&self, change: impl FnOnce(&mut Settings) -> T) -> io::Result<T> {
        let mut settings = self.settings.lock().unwrap_or_else(PoisonError::into_inner);
        let mut next = settings.clone();
        let result = change(&mut next);
        write_json(&self.path, &next)?;
        *settings = next;
        Ok(result)
    }
}
