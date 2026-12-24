//! Recherche des projets sous les dossiers racines.

use std::collections::HashSet;
use std::ffi::OsStr;
use std::io::Read;
use std::path::{Path, PathBuf};

use futures_util::stream::{self, StreamExt};
use relay_protocol::projects::Project;
use rustix::fs::OFlags;

use crate::util::open_regular;

const MAX_DEPTH: u32 = 3;
const PARALLEL: usize = 8;
const IGNORED: [&str; 3] = ["node_modules", "target", "vendor"];

/// Dossiers racines utilisés tant que l'utilisateur n'en a pas réglé.
#[must_use]
pub fn default_roots(home: &Path) -> Vec<PathBuf> {
    ["projets", "projects", "Projects", "repos", "code", "src", "dev", "workspace"]
        .iter()
        .map(|name| home.join(name))
        .filter(|root| root.is_dir())
        .collect()
}

/// Projets des racines, triés par nom. Ce qui est absent ou illisible est ignoré.
pub async fn discover(roots: &[PathBuf]) -> Vec<Project> {
    let roots = roots.to_vec();
    let paths = match tokio::task::spawn_blocking(move || scan(&roots)).await {
        Ok(paths) => paths,
        Err(error) => {
            tracing::error!(%error, "project scan failed");
            return Vec::new();
        }
    };
    let mut projects: Vec<Project> =
        stream::iter(paths).map(super::summarize).buffer_unordered(PARALLEL).collect().await;
    projects.sort_by_cached_key(|p| (p.name.to_lowercase(), p.path.clone()));
    projects
}

/// Dossiers qui constituent des projets, sans doublon.
fn scan(roots: &[PathBuf]) -> Vec<PathBuf> {
    let mut repositories = Vec::new();
    let mut folders = Vec::new();
    for root in roots {
        if super::has_dot_git(root) {
            repositories.push(root.clone());
            continue;
        }
        for child in subdirectories(root) {
            let before = repositories.len();
            walk(&child, 1, &mut repositories);
            if repositories.len() == before && !roots.contains(&child) {
                folders.push(child);
            }
        }
    }

    // Un worktree lié disparaît au profit de son dépôt principal, s'il est lui aussi trouvé.
    let git_dirs: HashSet<PathBuf> = repositories
        .iter()
        .filter_map(|repository| {
            let dot_git = repository.join(".git");
            dot_git.is_dir().then(|| dot_git.canonicalize().ok()).flatten()
        })
        .collect();
    repositories.retain(|path| main_git_dir(path).is_none_or(|main| !git_dirs.contains(&main)));

    repositories.append(&mut folders);
    let mut seen = HashSet::new();
    repositories.retain(|path| seen.insert(path.clone()));
    repositories
}

fn walk(dir: &Path, depth: u32, repositories: &mut Vec<PathBuf>) {
    if super::has_dot_git(dir) {
        repositories.push(dir.to_path_buf());
    } else if depth < MAX_DEPTH {
        for child in subdirectories(dir) {
            walk(&child, depth + 1, repositories);
        }
    }
}

/// Sous-dossiers à explorer : ni cachés, ni dépendances, ni liens symboliques.
fn subdirectories(dir: &Path) -> Vec<PathBuf> {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return Vec::new();
    };
    entries
        .flatten()
        // `file_type` ne suit pas les liens.
        .filter(|entry| entry.file_type().is_ok_and(|kind| kind.is_dir()))
        .filter(|entry| {
            let name = entry.file_name();
            !name.as_encoded_bytes().starts_with(b".")
                && !IGNORED.iter().any(|ignored| name == OsStr::new(ignored))
        })
        .map(|entry| entry.path())
        .collect()
}

/// Pour un worktree lié, le dossier `.git` du dépôt principal.
pub(super) fn main_git_dir(worktree: &Path) -> Option<PathBuf> {
    let git_dir = linked_git_dir(worktree)?;
    let parent = git_dir.parent()?;
    if parent.file_name()? != "worktrees" {
        return None;
    }
    parent.parent()?.canonicalize().ok()
}

fn linked_git_dir(worktree: &Path) -> Option<PathBuf> {
    let content = short(&worktree.join(".git"))?;
    Some(worktree.join(content.strip_prefix("gitdir: ")?.trim_end_matches(['\r', '\n'])))
}

/// `HEAD` d'un dépôt ou d'un worktree.
pub(super) fn head(top: &Path) -> Option<String> {
    let git_dir = linked_git_dir(top).unwrap_or_else(|| top.join(".git"));
    short(&git_dir.join("HEAD"))
}

fn short(path: &Path) -> Option<String> {
    // Un dépôt hostile peut placer ici un tube ou `/dev/zero`.
    let file = open_regular(path, OFlags::empty()).ok()??;
    let mut content = String::new();
    file.take(8192).read_to_string(&mut content).ok()?;
    Some(content)
}
