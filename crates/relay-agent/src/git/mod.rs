//! Projets et dépôts Git : découverte et lecture, plus la préparation d'une création.

pub mod copies;
mod discover;
mod exec;
mod parse;
mod plan;
pub mod points;
pub mod review;
#[cfg(test)]
mod tests;

use std::path::{Path, PathBuf};

use relay_protocol::projects::{
    Branch, Commit, GitSummary, Graph, GraphRef, Project, ProjectDetail,
};

pub use discover::{default_roots, discover};
pub use plan::{CreatePlan, plan_create};

use crate::error::{ApiError, ApiResult};
use crate::util;
use exec::Repo;

const MAX_FILES: usize = 500;
const MAX_COMMITS: u32 = 200;
/// Au-delà, le dessin ne se lit plus.
const DRAWN_BRANCHES: usize = 6;

/// Pour un dossier situé dans un worktree lié : le même emplacement dans le dépôt principal.
#[must_use]
pub fn in_main_worktree(folder: &Path) -> Option<PathBuf> {
    // Le premier `.git` rencontré est celui du dépôt qui contient le dossier.
    let top = top(folder)?;
    let main = discover::main_git_dir(top)?;
    // Recomposé : joindre un chemin vide laisserait une barre à la fin.
    Some(main.parent()?.join(folder.strip_prefix(top).ok()?).components().collect())
}

/// Racine du dépôt ou du worktree qui contient ce dossier.
#[must_use]
pub fn top(folder: &Path) -> Option<&Path> {
    folder.ancestors().find(|dir| has_dot_git(dir))
}

/// Branche du dossier, lue sans lancer Git. `None` hors de Git ou détaché.
#[must_use]
pub fn branch_at(top: &Path) -> Option<String> {
    let head = discover::head(top)?;
    Some(head.trim_end().strip_prefix("ref: refs/heads/")?.to_owned())
}

/// Détail d'un projet. Un dossier sans Git, ou que Git ne sait pas lire, a `git: None`.
pub async fn detail(path: &Path) -> ApiResult<ProjectDetail> {
    require_dir(path)?;
    let mut detail = ProjectDetail {
        project: project(path, None),
        remote_url: None,
        files: Vec::new(),
        files_truncated: false,
        worktrees: Vec::new(),
    };
    if !has_dot_git(path) {
        return Ok(detail);
    }
    let Ok(repo) = Repo::open(path).await else {
        return Ok(detail);
    };
    if let Some(mut status) = repo.status().await {
        detail.project.git = Some(repo.summary(&status).await);
        detail.files_truncated = status.files.len() > MAX_FILES;
        status.files.truncate(MAX_FILES);
        detail.files = status.files;
    }
    detail.remote_url = repo.remote_url().await;
    detail.worktrees = repo.worktrees().await;
    Ok(detail)
}

/// Adresse du dépôt distant, sans identifiants. `None` hors de Git ou sans dépôt distant.
pub async fn remote(path: &Path) -> Option<String> {
    if !has_dot_git(path) {
        return None;
    }
    Repo::open(path).await.ok()?.remote_url().await
}

/// Branches locales et distantes : la courante d'abord, puis les plus récentes.
pub async fn branches(path: &Path) -> ApiResult<Vec<Branch>> {
    let repo = open(path).await?;
    let format = format!("--format={}", parse::BRANCH_FORMAT);
    let output = repo.read(&["for-each-ref", &format, "refs/heads", "refs/remotes"]).await?;
    let mut branches = parse::branches(&output);
    branches.sort_by(|a, b| {
        let date = |branch: &Branch| branch.last_commit.as_ref().map(|c| c.committed_at_ms);
        b.current.cmp(&a.current).then(date(b).cmp(&date(a))).then_with(|| a.name.cmp(&b.name))
    });
    Ok(branches)
}

/// Derniers commits de HEAD, au plus 200.
pub async fn commits(path: &Path, limit: u32) -> ApiResult<Vec<Commit>> {
    let repo = open(path).await?;
    match repo.log(limit.min(MAX_COMMITS)).await {
        Ok(commits) => Ok(commits),
        // `git log` échoue dans un dépôt sans commit : ce n'est pas une erreur pour le client.
        Err(_) if repo.is_unborn().await => Ok(Vec::new()),
        Err(error) => Err(error),
    }
}

/// Commits des branches locales datés de `since` à `until` compris (secondes), les plus récents
/// d'abord, `max` au plus, et leur nombre total. Rien hors d'un dépôt.
pub async fn commits_between(path: &Path, since: i64, until: i64, max: u32) -> (Vec<Commit>, u32) {
    if !has_dot_git(path) {
        return (Vec::new(), 0);
    }
    let Ok(repo) = Repo::open(path).await else { return (Vec::new(), 0) };
    repo.between(since, until, max).await.unwrap_or_default()
}

/// Branches qui comptent en ce moment, et comment elles se rejoignent : la courante et celle qu'elle
/// suit, la branche par défaut, celles des autres dossiers de travail, puis les plus récentes.
pub async fn graph(path: &Path, limit: u32) -> ApiResult<Graph> {
    let (branches, repo) = (branches(path).await?, open(path).await?);
    let (head, default, worktrees) =
        tokio::join!(repo.head(), repo.default_branch(), repo.worktrees());
    let local = |name: &str| branches.iter().any(|branch| !branch.remote && branch.name == name);
    let default = default
        .or_else(|| ["main", "master"].into_iter().find(|name| local(name)).map(str::to_owned));
    let here = std::fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf());
    let elsewhere = |name: &str| {
        worktrees.iter().any(|tree| {
            tree.branch.as_deref() == Some(name) && Path::new(&tree.path) != here.as_path()
        })
    };
    let upstream =
        branches.iter().find(|branch| branch.current).and_then(|branch| branch.upstream.as_deref());
    let describe = |branch: &Branch| {
        let name = if branch.remote {
            branch.name.strip_prefix("origin/")
        } else {
            Some(branch.name.as_str())
        };
        GraphRef {
            name: branch.name.clone(),
            remote: branch.remote,
            current: branch.current,
            main: name.is_some() && name == default.as_deref(),
            worktree: !branch.remote && !branch.current && elsewhere(&branch.name),
        }
    };
    let mut drawn: Vec<(&Branch, GraphRef)> = branches
        .iter()
        .map(|branch| (branch, describe(branch)))
        .filter(|(branch, shown)| {
            !branch.remote || shown.main || upstream == Some(branch.name.as_str())
        })
        .collect();
    // Tri stable : à importance égale, la plus récente reste devant.
    drawn.sort_by_key(|(branch, shown)| {
        let followed = branch.remote && upstream == Some(branch.name.as_str());
        !(shown.current || shown.main || shown.worktree || followed)
    });

    let tip = |branch: &Branch| branch.last_commit.as_ref().map(|commit| commit.hash.clone());
    let mut starts: Vec<String> = head.iter().cloned().collect();
    for hash in drawn.iter().filter_map(|(branch, _)| tip(branch)) {
        if starts.len() < DRAWN_BRANCHES && !starts.contains(&hash) {
            starts.push(hash);
        }
    }
    if starts.is_empty() {
        return Ok(Graph::default());
    }
    let starts: Vec<&str> = starts.iter().map(String::as_str).collect();
    let mut commits = repo.graph(limit.clamp(1, MAX_COMMITS), &starts).await?;
    let mut others = 0;
    for (branch, shown) in drawn {
        let place =
            tip(branch).and_then(|hash| commits.iter_mut().find(|item| item.commit.hash == hash));
        match place {
            Some(place) => place.refs.push(shown),
            None => others += u32::from(!branch.remote),
        }
    }
    Ok(Graph { commits, head, others })
}

async fn open(path: &Path) -> ApiResult<Repo> {
    require_dir(path)?;
    if !has_dot_git(path) {
        return Err(ApiError::not_found("not_a_git_repository", "project has no git repository"));
    }
    Repo::open(path).await
}

fn require_dir(path: &Path) -> ApiResult<()> {
    if path.is_dir() {
        Ok(())
    } else {
        Err(ApiError::not_found("project_not_found", "project directory does not exist"))
    }
}

/// Sans ce test, git remonterait l'arborescence et décrirait un dépôt parent.
fn has_dot_git(path: &Path) -> bool {
    path.join(".git").symlink_metadata().is_ok()
}

fn project(path: &Path, git: Option<GitSummary>) -> Project {
    Project {
        id: util::path_id(path),
        name: path.file_name().unwrap_or(path.as_os_str()).to_string_lossy().into_owned(),
        path: path.to_string_lossy().into_owned(),
        git,
    }
}

async fn summarize(path: PathBuf) -> Project {
    let git = async {
        if !has_dot_git(&path) {
            return None;
        }
        let repo = Repo::open(&path).await.ok()?;
        let status = repo.status().await?;
        Some(repo.summary(&status).await)
    }
    .await;
    project(&path, git)
}
