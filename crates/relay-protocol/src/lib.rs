//! Contrat de l'API `/v1` entre l'agent Relay et ses clients.
//!
//! Règle de stabilité : on ajoute des champs optionnels, on n'en retire pas et on n'en change pas
//! le sens. Les dates sont des millisecondes Unix. Une valeur inconnue vaut `null`, jamais zéro.

pub mod advice;
pub mod aiconfig;
pub mod assistants;
pub mod chat;
pub mod error;
pub mod history;
pub mod issues;
pub mod library;
pub mod live;
pub mod pairing;
pub mod points;
pub mod ports;
pub mod projects;
pub mod prompts;
pub mod pulls;
pub mod push;
pub mod queue;
pub mod routines;
pub mod security;
pub mod sessions;
pub mod stream;
pub mod system;
pub mod tools;
pub mod usage;
pub mod voice;

/// Version de l'API servie sous `/v1`.
pub const API_VERSION: &str = "v1";
/// Port d'écoute par défaut de l'agent.
pub const DEFAULT_PORT: u16 = 7410;
