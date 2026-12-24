//! Serveurs connus de l'app. Aucun secret ici.

use std::io::Write;
use std::net::IpAddr;
use std::path::PathBuf;
use std::sync::{Mutex, PoisonError};

use serde::{Deserialize, Serialize};

use crate::failure::{Failure, Outcome};
use crate::ssh::{Accepted, Target};

/// Étape à laquelle reprendre la configuration.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Step {
    Network,
    Agent,
    Secure,
    Tools,
    Verify,
    Done,
}

/// Agent installé sur le serveur.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AgentIdentity {
    pub port: u16,
    /// SHA-256 du certificat, reçu par SSH et exigé ensuite à chaque connexion.
    pub fingerprint: String,
    pub device_id: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Server {
    pub id: String,
    pub name: String,
    pub target: Target,
    pub host_fingerprint: String,
    pub accepted: Accepted,
    pub step: Step,
    #[serde(default)]
    pub tailscale: Vec<IpAddr>,
    #[serde(default)]
    pub agent: Option<AgentIdentity>,
}

pub struct Store {
    path: PathBuf,
    servers: Mutex<Vec<Server>>,
}

impl Store {
    pub fn load(path: PathBuf) -> Outcome<Self> {
        let failed = |error: std::io::Error| Failure::with("settings_unreadable", error);
        let servers = match std::fs::read(&path) {
            Ok(data) => serde_json::from_slice(&data).map_err(|error| failed(error.into()))?,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => Vec::new(),
            Err(error) => return Err(failed(error)),
        };
        Ok(Self { path, servers: Mutex::new(servers) })
    }

    pub fn list(&self) -> Vec<Server> {
        self.servers.lock().unwrap_or_else(PoisonError::into_inner).clone()
    }

    pub fn get(&self, id: &str) -> Outcome<Server> {
        let servers = self.servers.lock().unwrap_or_else(PoisonError::into_inner);
        servers.iter().find(|server| server.id == id).cloned().ok_or(Failure::new("unknown_server"))
    }

    /// Ajoute le serveur, ou remplace celui de même identifiant.
    pub fn put(&self, server: Server) -> Outcome<()> {
        self.change(|servers| match servers.iter_mut().find(|known| known.id == server.id) {
            Some(known) => *known = server,
            None => servers.push(server),
        })
    }

    pub fn update(&self, id: &str, change: impl FnOnce(&mut Server)) -> Outcome<Server> {
        let mut server = self.get(id)?;
        change(&mut server);
        self.put(server.clone())?;
        Ok(server)
    }

    pub fn remove(&self, id: &str) -> Outcome<()> {
        self.change(|servers| servers.retain(|server| server.id != id))
    }

    fn change(&self, change: impl FnOnce(&mut Vec<Server>)) -> Outcome<()> {
        let mut servers = self.servers.lock().unwrap_or_else(PoisonError::into_inner);
        let mut next = servers.clone();
        change(&mut next);
        let write = || -> std::io::Result<()> {
            if let Some(parent) = self.path.parent() {
                std::fs::create_dir_all(parent)?;
            }
            let temporary = self.path.with_extension("new");
            let mut file = std::fs::File::create(&temporary)?;
            file.write_all(&serde_json::to_vec_pretty(&next)?)?;
            file.sync_all()?;
            std::fs::rename(&temporary, &self.path)
        };
        write().map_err(|error| Failure::with("settings_not_saved", error))?;
        *servers = next;
        Ok(())
    }
}
