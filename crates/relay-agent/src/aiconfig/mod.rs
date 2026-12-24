//! MCP, skills et consignes de Claude Code et de Codex, en lecture seule.
//!
//! Fonctions synchrones : l'appelant passe par `spawn_blocking`.

pub mod health;
mod instructions;
mod mcp;
mod skills;
#[cfg(test)]
mod tests;

use std::collections::BTreeSet;
use std::fs::File;
use std::io::{self, Read};
use std::path::{Path, PathBuf};

use relay_protocol::aiconfig::ConfigProblem;
use relay_protocol::tools::ToolId;
use rustix::fs::OFlags;

use crate::accounts::AccountRef;
use crate::util::{is_absent, open_regular};

pub use instructions::{instruction_content, instructions};
pub use mcp::mcp;
pub(crate) use skills::parse_header;
pub use skills::skills;

/// Où chercher la configuration.
#[derive(Debug, Clone)]
pub struct Sources {
    pub home: PathBuf,
    pub accounts: Vec<AccountRef>,
    pub projects: Vec<PathBuf>,
}

const MAX_CONFIG_BYTES: u64 = 32 * 1024 * 1024;
/// Borne le nombre d'entrées examinées dans un même parcours.
const MAX_DIR_ENTRIES: usize = 10_000;

impl Sources {
    pub(crate) fn accounts_of(&self, tool: ToolId) -> impl Iterator<Item = &AccountRef> {
        self.accounts.iter().filter(move |account| account.tool == tool)
    }

    /// Projets sans doublon, dans un ordre stable.
    pub(crate) fn unique_projects(&self) -> BTreeSet<&Path> {
        self.projects.iter().map(PathBuf::as_path).collect()
    }
}

fn text(path: &Path) -> String {
    path.to_string_lossy().into_owned()
}

fn problem(problems: &mut Vec<ConfigProblem>, path: &Path, message: impl Into<String>) {
    problems.push(ConfigProblem { path: text(path), message: message.into() });
}

fn sort_problems(problems: &mut Vec<ConfigProblem>) {
    problems.sort_by(|a, b| (&a.path, &a.message).cmp(&(&b.path, &b.message)));
    problems.dedup();
}

fn read_up_to(file: File, limit: u64) -> io::Result<Vec<u8>> {
    let mut data = Vec::new();
    file.take(limit).read_to_end(&mut data)?;
    Ok(data)
}

/// Lit un fichier de configuration. Tout échec devient un problème qui ne cite pas le contenu.
fn read_config(path: &Path, problems: &mut Vec<ConfigProblem>) -> Option<String> {
    let data = open_regular(path, OFlags::empty())
        .and_then(|file| file.map(|file| read_up_to(file, MAX_CONFIG_BYTES + 1)).transpose());
    match data {
        Ok(Some(data)) if data.len() as u64 > MAX_CONFIG_BYTES => {
            problem(problems, path, "fichier de plus de 32 Mio, ignoré");
            None
        }
        Ok(Some(data)) => String::from_utf8(data)
            .map_err(|_| problem(problems, path, "le fichier n'est pas en UTF-8"))
            .ok(),
        Ok(None) => None,
        Err(error) => {
            problem(problems, path, format!("lecture impossible : {}", error.kind()));
            None
        }
    }
}

/// Noms des entrées d'un dossier, triés. Un dossier absent est vide.
fn list_dir(path: &Path, problems: &mut Vec<ConfigProblem>) -> Vec<PathBuf> {
    let entries = match std::fs::read_dir(path) {
        Ok(entries) => entries,
        Err(error) => {
            if !is_absent(&error) {
                problem(problems, path, format!("lecture impossible : {}", error.kind()));
            }
            return Vec::new();
        }
    };
    let mut paths: Vec<PathBuf> =
        entries.filter_map(Result::ok).take(MAX_DIR_ENTRIES).map(|entry| entry.path()).collect();
    paths.sort();
    paths
}
