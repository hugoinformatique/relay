//! Copies de travail : un worktree par agent, chacun sur sa branche, pour que plusieurs agents d'un
//! même projet n'écrivent pas dans les mêmes fichiers.
//!
//! Rien ne se perd ici : une copie qui contient du travail non enregistré n'est jamais retirée, et sa
//! branche ne disparaît que si Relay l'a créée et que ses commits sont déjà ailleurs.

use std::path::{Path, PathBuf};
use std::time::Duration;

use super::exec::{Repo, failure};
use super::{in_main_worktree, open, top};
use crate::error::{ApiError, ApiResult};

/// Sortir tous les fichiers d'un gros dépôt prend du temps.
const LIMIT: Duration = Duration::from_secs(120);
/// `branch.<nom>.relaycopy` : Git l'efface avec la branche.
const MARK: &str = "relaycopy";
const MAX_NAME: usize = 60;

#[derive(Debug)]
pub struct Copy {
    /// Dépôt d'où elle vient.
    source: PathBuf,
    top: PathBuf,
    /// Où travailler : le même sous-dossier que dans le projet, s'il existe dans la copie.
    pub folder: PathBuf,
    pub branch: String,
    /// La branche n'existait pas.
    pub created: bool,
}

impl Copy {
    /// Retire une copie dont personne ne s'est encore servi.
    pub async fn undo(self) {
        if let Err(error) = remove(&self.source, &self.top).await {
            tracing::warn!(%error, copy = %self.top.display(), "unused copy not removed");
        }
    }
}

/// Dossier qui reçoit les copies de tous les projets.
fn shelf(home: &Path) -> PathBuf {
    home.join("worktrees")
}

/// Copie du dépôt qui contient `folder`, à partir de son dernier commit.
pub async fn add(folder: &Path, name: Option<&str>, home: &Path) -> ApiResult<Copy> {
    let source = top(folder).ok_or_else(|| {
        ApiError::conflict("not_a_git_repository", "this folder is not in a git repository")
    })?;
    let repo = Repo::open(source).await?;
    if repo.head().await.is_none() {
        return Err(ApiError::conflict("no_commit", "this repository has no commit yet"));
    }
    let main = in_main_worktree(source).unwrap_or_else(|| source.to_path_buf());
    let project = main.file_name().unwrap_or_default().to_string_lossy().into_owned();
    let place = |branch: &str| shelf(home).join(format!("{project}-{}", branch.replace('/', "-")));

    let known = repo.read(&["for-each-ref", "--format=%(refname:strip=2)", "refs/heads"]).await?;
    let known = String::from_utf8_lossy(&known);
    let exists = |branch: &str| known.lines().any(|name| name == branch);
    let branch = match name.map(str::trim).filter(|name| !name.is_empty()) {
        None => {
            let mut numbered = (1..).map(|number| format!("relay-{number}"));
            numbered.find(|name| !exists(name) && !place(name).exists()).unwrap_or_default()
        }
        Some(name) if exists(name) && !name.starts_with('-') => name.to_owned(),
        Some(name) => branch_name(name).ok_or_else(|| {
            ApiError::invalid("invalid_copy_name", "this name has no letter or digit")
        })?,
    };
    let created = !exists(&branch);
    let elsewhere =
        |tree: &relay_protocol::projects::Worktree| tree.branch.as_ref() == Some(&branch);
    if repo.worktrees().await.iter().any(elsewhere) {
        return Err(ApiError::conflict("branch_in_use", "this branch is open in another folder"));
    }

    let failed = |error| ApiError::internal("the copy could not be created", error);
    std::fs::create_dir_all(shelf(home)).map_err(failed)?;
    let free = place(&branch);
    let numbered = (2..).map(|number| {
        let mut name = free.clone().into_os_string();
        name.push(format!("-{number}"));
        PathBuf::from(name)
    });
    let mut places = std::iter::once(free.clone()).chain(numbered);
    let top = places.find(|place| place.symlink_metadata().is_err()).unwrap_or(free);
    let target = text(&top)?;
    let mut args = vec!["worktree", "add", "-q"];
    if created {
        args.extend(["--no-track", "-b", &branch, target, "HEAD"]);
    } else {
        args.extend([target, &branch]);
    }
    let output = repo.run_within(&args, LIMIT).await.map_err(failure)?;
    if !output.success {
        return Err(refused(&output.stderr));
    }
    if created {
        repo.succeeds(&["config", &mark(&branch), "true"]).await;
    }
    let top = top.canonicalize().map_err(failed)?;
    let inside = folder.strip_prefix(source).ok().filter(|inside| top.join(inside).is_dir());
    let folder =
        inside.map_or_else(|| top.clone(), |inside| top.join(inside).components().collect());
    Ok(Copy { source: source.to_path_buf(), top, folder, branch, created })
}

/// Retire une copie du projet. Rend sa branche si elle est gardée.
pub async fn remove(project: &Path, copy: &Path) -> ApiResult<Option<String>> {
    let repo = open(project).await?;
    let real = |path: &Path| path.canonicalize().unwrap_or_else(|_| path.to_path_buf());
    let copy = real(copy);
    let mut trees = repo.worktrees().await.into_iter();
    let tree =
        trees.find(|tree| !tree.main && real(Path::new(&tree.path)) == copy).ok_or_else(|| {
            ApiError::not_found("copy_not_found", "this is not a copy of the project")
        })?;
    // Le dossier a pu être effacé à la main : il ne reste alors qu'à l'oublier.
    if copy.is_dir() {
        let changes = unsaved(&copy).await?;
        if changes > 0 {
            return Err(ApiError::conflict(
                "copy_has_changes",
                format!("{changes} file(s) of this copy are not committed"),
            ));
        }
        if tree.branch.is_none() {
            let head = open(&copy).await?.head().await.unwrap_or_default();
            let holders = ["for-each-ref", "--count=1", "--contains", &head];
            if repo.read(&holders).await?.is_empty() {
                return Err(ApiError::conflict(
                    "copy_has_commits",
                    "commits of this copy are on no branch",
                ));
            }
        }
    }
    let output = repo.run_within(&["worktree", "remove", &tree.path], LIMIT).await;
    let output = output.map_err(failure)?;
    if !output.success {
        return Err(refused(&output.stderr));
    }
    let Some(branch) = tree.branch else { return Ok(None) };
    let ours = repo.succeeds(&["config", "--get", &mark(&branch)]).await;
    // `-d` refuse de lui-même une branche dont les commits ne sont pas ailleurs.
    let gone = ours && repo.succeeds(&["branch", "-q", "-d", &branch]).await;
    Ok((!gone).then_some(branch))
}

/// Fichiers d'un dossier de travail qui ne sont dans aucun commit.
pub async fn unsaved(top: &Path) -> ApiResult<usize> {
    let status = open(top).await?.status().await;
    let status = status.ok_or_else(|| ApiError::internal("git status failed", top.display()))?;
    Ok(status.files.len())
}

/// Commits de `branch` qui ne sont pas encore dans la branche ouverte en `top`.
pub async fn ahead(top: &Path, branch: &str) -> Option<u32> {
    let range = format!("HEAD..refs/heads/{branch}");
    let count = open(top).await.ok()?.read(&["rev-list", "--count", &range, "--"]).await.ok()?;
    String::from_utf8_lossy(&count).trim().parse().ok()
}

fn mark(branch: &str) -> String {
    format!("branch.{branch}.{MARK}")
}

fn text(path: &Path) -> ApiResult<&str> {
    path.to_str().ok_or_else(|| ApiError::internal("this path is not text", path.display()))
}

fn refused(reason: &str) -> ApiError {
    let reason = reason.trim();
    tracing::warn!(reason, "git refused the copy");
    ApiError::conflict("copy_failed", reason)
}

/// « Page d'accueil (été) » devient `page-d-accueil-ete`. Les `/` qui rangent les branches restent.
fn branch_name(name: &str) -> Option<String> {
    let mut plain = String::new();
    for character in name.chars().flat_map(char::to_lowercase) {
        match character {
            'à' | 'á' | 'â' | 'ã' | 'ä' | 'å' => plain.push('a'),
            'ç' => plain.push('c'),
            'è' | 'é' | 'ê' | 'ë' => plain.push('e'),
            'ì' | 'í' | 'î' | 'ï' => plain.push('i'),
            'ñ' => plain.push('n'),
            'ò' | 'ó' | 'ô' | 'õ' | 'ö' => plain.push('o'),
            'ù' | 'ú' | 'û' | 'ü' => plain.push('u'),
            'ÿ' | 'ý' => plain.push('y'),
            'œ' => plain.push_str("oe"),
            'æ' => plain.push_str("ae"),
            '/' | '_' => plain.push(character),
            other if other.is_alphanumeric() => plain.push(other),
            _ => plain.push('-'),
        }
    }
    let plain: String = plain.chars().take(MAX_NAME).collect();
    // Git refuse aussi les points au bord, `..` et la fin `.lock`.
    let parts = plain.split('/').map(|part| {
        let words = part.split('-').filter(|word| !word.is_empty());
        words.collect::<Vec<_>>().join("-")
    });
    let parts: Vec<String> = parts.filter(|part| !part.is_empty()).collect();
    (!parts.is_empty()).then(|| parts.join("/"))
}

#[cfg(test)]
mod tests {
    use super::branch_name;

    #[test]
    fn a_name_becomes_a_branch() {
        for (name, branch) in [
            ("Page d’accueil (été)", "page-d-accueil-ete"),
            ("  Feature/Login  ", "feature/login"),
            ("version 1.2.lock", "version-1-2-lock"),
            ("../../etc", "etc"),
            ("-rf", "rf"),
            ("Œuvre", "oeuvre"),
        ] {
            assert_eq!(branch_name(name).as_deref(), Some(branch), "{name}");
        }
        assert_eq!(branch_name(" /.-/ "), None);
        assert!(branch_name(&"a".repeat(200)).unwrap().len() <= 60);
    }
}
