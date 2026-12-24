//! Rangement des secrets. Sur Mac c'est le Trousseau, fourni par la coque de l'app.

use std::collections::HashMap;
use std::sync::{Mutex, PoisonError};

use serde::{Deserialize, Serialize};
use zeroize::Zeroize;

use crate::failure::{Failure, Outcome};
use crate::store::Server;

/// Lecture et écriture bloquantes : à appeler hors des tâches réseau.
pub trait Secrets: Send + Sync {
    fn get(&self, name: &str) -> Outcome<Option<String>>;
    fn set(&self, name: &str, value: &str) -> Outcome<()>;
    fn delete(&self, name: &str) -> Outcome<()>;
}

/// Secrets d'un serveur. Le mot de passe SSH n'en fait jamais partie.
#[derive(Clone, Default, Serialize, Deserialize)]
pub struct ServerSecrets {
    #[serde(default)]
    pub ssh_key: Option<String>,
    #[serde(default)]
    pub token: Option<String>,
    /// Empreinte SSH du serveur auquel ces secrets sont destinés.
    #[serde(default)]
    pub host: Option<String>,
    /// Empreinte du certificat de l'agent qui a délivré le jeton.
    #[serde(default)]
    pub certificate: Option<String>,
}

impl ServerSecrets {
    /// `servers.json` n'est pas protégé : un autre programme peut y changer l'adresse et les
    /// empreintes. Celles rangées avec les secrets font foi, pour ne les envoyer à personne d'autre.
    pub fn check(&self, server: &Server) -> Outcome<()> {
        let host = self.host.as_ref().ok_or(Failure::new("token_missing"))?;
        if *host != server.host_fingerprint {
            return Err(Failure::new("host_key_changed"));
        }
        match &server.agent {
            Some(agent) if self.certificate.as_ref() != Some(&agent.fingerprint) => {
                Err(Failure::new("certificate_changed"))
            }
            _ => Ok(()),
        }
    }
}

impl Drop for ServerSecrets {
    fn drop(&mut self) {
        self.ssh_key.zeroize();
        self.token.zeroize();
    }
}

impl std::fmt::Debug for ServerSecrets {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str("ServerSecrets(…)")
    }
}

fn entry(server_id: &str) -> String {
    format!("server:{server_id}")
}

pub fn load(secrets: &dyn Secrets, server_id: &str) -> Outcome<ServerSecrets> {
    let Some(mut text) = secrets.get(&entry(server_id))? else { return Ok(Default::default()) };
    let parsed = serde_json::from_str(&text).map_err(|_| Failure::new("secrets_damaged"));
    text.zeroize();
    parsed
}

pub fn save(secrets: &dyn Secrets, server_id: &str, value: &ServerSecrets) -> Outcome<()> {
    let mut text =
        serde_json::to_string(value).map_err(|error| Failure::with("secrets_failed", error))?;
    let result = secrets.set(&entry(server_id), &text);
    text.zeroize();
    result
}

pub fn forget(secrets: &dyn Secrets, server_id: &str) -> Outcome<()> {
    secrets.delete(&entry(server_id))
}

/// Secrets perdus à la fermeture, pour les tests et le pont de développement.
#[derive(Default)]
pub struct Volatile(Mutex<HashMap<String, String>>);

impl Secrets for Volatile {
    fn get(&self, name: &str) -> Outcome<Option<String>> {
        Ok(self.0.lock().unwrap_or_else(PoisonError::into_inner).get(name).cloned())
    }

    fn set(&self, name: &str, value: &str) -> Outcome<()> {
        let mut entries = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        entries.insert(name.to_owned(), value.to_owned());
        Ok(())
    }

    fn delete(&self, name: &str) -> Outcome<()> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner).remove(name);
        Ok(())
    }
}
