//! Relire le travail d'un agent, puis l'enregistrer : un commit ne contient que ce qui a été lu.

use std::collections::{HashMap, HashSet};
use std::io::Read;
use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};
use std::time::Duration;

use relay_protocol::chat::FileChange;
use relay_protocol::projects::{ChangeKind, Changes, Commit, CommitChanges, UnsavedFile};
use rustix::fs::OFlags;

use super::exec::{Repo, failure};
use super::{MAX_FILES, open, parse};
use crate::error::{ApiError, ApiResult};
use crate::run::RunError;
use crate::util;

/// Au-delà, un fichier se lit sur le serveur.
pub(super) const MAX_LINES: u32 = 3_000;
pub(super) const MAX_BYTES: u64 = 400_000;
/// Pour tous les fichiers réunis : au-delà, les suivants n'ont plus d'aperçu.
pub(super) const MAX_TOTAL: usize = 4_000_000;
/// Les contrôles d'un projet, lancés par son hook, prennent parfois des minutes.
const LIMIT: Duration = Duration::from_secs(300);
const MAX_MESSAGE: usize = 20_000;
const MAX_REASON: usize = 4_000;

/// Travail pas encore enregistré, avec son contenu.
pub async fn changes(top: &Path) -> ApiResult<Changes> {
    let repo = open(top).await?;
    let mut changes = list(&repo, top).await?;
    preview(&repo, top, &mut changes).await?;
    Ok(changes)
}

/// Enregistre les fichiers relus, s'ils n'ont pas changé depuis.
pub async fn commit(top: &Path, wanted: &CommitChanges, home: &Path) -> ApiResult<Commit> {
    let message = wanted.message.trim();
    if message.is_empty() || message.len() > MAX_MESSAGE {
        return Err(ApiError::invalid("invalid_message", "a commit needs a message"));
    }
    if wanted.files.is_empty() {
        return Err(ApiError::invalid("no_files", "no file to commit"));
    }
    let repo = open(top).await?;
    let now = list(&repo, top).await?;
    if now.unfinished {
        return Err(ApiError::conflict("merge_in_progress", "a merge or rebase is in progress"));
    }
    let moved = || ApiError::conflict("changes_moved", "the files changed since they were read");
    if now.head != wanted.head {
        return Err(moved());
    }
    let known: HashMap<&str, &UnsavedFile> =
        now.files.iter().map(|file| (file.file.path.as_str(), file)).collect();
    let mut gone = Vec::new();
    let mut kept = Vec::new();
    for read in &wanted.files {
        let file = known.get(read.path.as_str()).filter(|file| file.stamp == read.stamp);
        let file = file.ok_or_else(moved)?;
        gone.extend(file.from.as_deref());
        let list = if file.change == ChangeKind::Deleted { &mut gone } else { &mut kept };
        list.push(&file.file.path);
    }

    // Le commit se prépare dans un index à part : ce que l'utilisateur avait indexé lui-même n'y entre
    // pas, et un refus ne laisse aucune trace dans le sien.
    let folder = git_dir(&repo, top).await?;
    let index = folder.join("relay-index");
    clear(&index);
    if folder.join("index").exists() {
        // Repartir de l'index évite de relire tous les fichiers du dépôt.
        std::fs::copy(folder.join("index"), &index)
            .map_err(|error| ApiError::internal("the index could not be copied", error))?;
    }
    let result = record(&repo, &index, now.head.is_some(), &gone, &kept, message, home).await;
    clear(&index);
    result?;

    // Git montrerait sinon ces fichiers comme encore à enregistrer.
    let reset = [&["reset", "-q", "--"], &gone[..], &kept[..]].concat();
    match repo.write(&reset, home, None, LIMIT).await {
        Ok(output) if output.success => {}
        Ok(output) => tracing::warn!(reason = %output.stderr.trim(), "index not refreshed"),
        Err(error) => tracing::warn!(%error, "index not refreshed"),
    }
    let commit = repo.log(1).await?.pop();
    commit.ok_or_else(|| ApiError::internal("the new commit could not be read", top.display()))
}

/// Remplit l'index à part, puis enregistre.
async fn record(
    repo: &Repo,
    index: &Path,
    born: bool,
    gone: &[&str],
    kept: &[&str],
    message: &str,
    home: &Path,
) -> ApiResult<()> {
    // `-i` : le dossier peut différer de l'index, c'est même ce qu'on enregistre.
    let start: &[&str] = if born { &["-m", "-i", "HEAD"] } else { &["--empty"] };
    let mut steps = vec![[&["read-tree"], start].concat()];
    if !gone.is_empty() {
        steps.push([&["update-index", "--force-remove", "--"], gone].concat());
    }
    if !kept.is_empty() {
        steps.push([&["add", "-f", "--"], kept].concat());
    }
    steps.push(vec!["commit", "-q", "-m", message]);
    for step in steps {
        match repo.write(&step, home, Some(index), LIMIT).await {
            Ok(output) if output.success => {}
            // Un hook écrit ses raisons sur l'une ou l'autre sortie.
            Ok(output) => {
                let said = String::from_utf8_lossy(&output.stdout);
                return Err(refused(&format!("{}\n{}", said.trim(), output.stderr.trim())));
            }
            Err(RunError::Timeout { .. }) => {
                let message = "the commit did not finish in time";
                return Err(ApiError::conflict("commit_too_slow", message));
            }
            Err(error) => return Err(failure(error)),
        }
    }
    Ok(())
}

/// Retire l'index à part, et le verrou qu'un arrêt brutal y aurait laissé.
fn clear(index: &Path) {
    let _ = std::fs::remove_file(index);
    let _ = std::fs::remove_file(index.with_extension("lock"));
}

fn refused(reason: &str) -> ApiError {
    let reason = reason.trim();
    let unknown = ["Please tell me who you are", "auto-detect email", "empty ident name"];
    if unknown.iter().any(|words| reason.contains(words)) {
        return ApiError::conflict("git_identity_missing", "git does not know the author");
    }
    // La fin d'un contrôle dit ce qui a échoué.
    let start = reason.len().saturating_sub(MAX_REASON);
    let start = (start..=reason.len()).find(|at| reason.is_char_boundary(*at)).unwrap_or(0);
    ApiError::conflict("commit_refused", &reason[start..])
}

/// Fichiers modifiés depuis HEAD, indexés ou non, sans leur contenu.
async fn list(repo: &Repo, top: &Path) -> ApiResult<Changes> {
    let status = repo.status().await;
    let status = status.ok_or_else(|| ApiError::internal("git status failed", top.display()))?;
    let conflicts: HashSet<&str> = status
        .files
        .iter()
        .filter(|file| file.change == ChangeKind::Conflicted)
        .map(|file| file.path.as_str())
        .collect();
    let base = base(repo).await?;
    let mut files: Vec<UnsavedFile> = names(repo, &base, &[])
        .await?
        .into_iter()
        .filter(|(_, _, path)| !conflicts.contains(path.as_str()))
        .map(|(letter, from, path)| {
            let change = match letter {
                b'A' | b'C' => ChangeKind::Added,
                b'D' => ChangeKind::Deleted,
                b'R' => ChangeKind::Renamed,
                _ => ChangeKind::Modified,
            };
            file(top, path, change, from.filter(|_| letter == b'R'))
        })
        .collect();
    files.extend(
        conflicts.iter().map(|path| file(top, (*path).to_owned(), ChangeKind::Conflicted, None)),
    );
    // Un dossier neuf se lit fichier par fichier, et non d'un bloc comme dans `git status`.
    let args = ["ls-files", "-z", "--others", "--exclude-standard"];
    let others = repo.read(&args).await?;
    // Un dépôt posé dans un autre finit par `/` : il s'enregistre chez lui.
    let others = others.split(|byte| *byte == 0);
    let others = others.filter(|path| !path.is_empty() && !path.ends_with(b"/"));
    files.extend(others.map(|path| {
        file(top, String::from_utf8_lossy(path).into_owned(), ChangeKind::Untracked, None)
    }));
    files.sort_by(|left, right| left.file.path.cmp(&right.file.path));
    files.dedup_by(|left, right| left.file.path == right.file.path);
    let truncated = files.len() > MAX_FILES;
    files.truncate(MAX_FILES);
    Ok(Changes {
        branch: status.branch().map(str::to_owned),
        head: status.oid.clone(),
        files,
        truncated,
        unfinished: !conflicts.is_empty() || unfinished(repo, top).await,
    })
}

/// HEAD, ou l'arbre vide dans un dépôt sans commit.
async fn base(repo: &Repo) -> ApiResult<String> {
    if let Some(head) = repo.head().await {
        return Ok(head);
    }
    let empty = repo.read(&["hash-object", "-t", "tree", "/dev/null"]).await?;
    Ok(String::from_utf8_lossy(&empty).trim().to_owned())
}

/// Dossier de Git propre à ce worktree.
async fn git_dir(repo: &Repo, top: &Path) -> ApiResult<PathBuf> {
    let folder = repo.read(&["rev-parse", "--absolute-git-dir"]).await?;
    Ok(top.join(String::from_utf8_lossy(&folder).trim_end_matches('\n')))
}

async fn unfinished(repo: &Repo, top: &Path) -> bool {
    let Ok(folder) = git_dir(repo, top).await else { return false };
    ["MERGE_HEAD", "CHERRY_PICK_HEAD", "REVERT_HEAD", "rebase-merge", "rebase-apply"]
        .iter()
        .any(|name| folder.join(name).exists())
}

fn file(top: &Path, path: String, change: ChangeKind, from: Option<String>) -> UnsavedFile {
    let stamp = stamp(&top.join(&path));
    let file = FileChange { path, added: 0, removed: 0, patch: String::new(), truncated: false };
    UnsavedFile { file, change, from, stamp }
}

/// Change à chaque écriture du fichier, sans avoir à le lire.
fn stamp(path: &Path) -> String {
    let Ok(facts) = path.symlink_metadata() else { return "absent".to_owned() };
    let seconds = facts.ctime();
    format!("{:x}.{:x}.{seconds:x}.{:x}", facts.ino(), facts.len(), facts.ctime_nsec())
}

type Named = (u8, Option<String>, String);

/// Options communes : aucun programme choisi par le dépôt n'est lancé.
pub(super) const COMPARE: [&str; 7] = [
    "diff",
    "-M",
    "--no-color",
    "--no-ext-diff",
    "--no-textconv",
    "--ignore-submodules=dirty",
    "--submodule=short",
];

async fn names(repo: &Repo, base: &str, paths: &[&str]) -> ApiResult<Vec<Named>> {
    let args = [&COMPARE[..], &["--name-status", "-z", base, "--"], paths].concat();
    Ok(parse::names(&repo.read(&args).await?))
}

/// Ajoute à chaque fichier son différentiel, dans des limites qui gardent la page lisible.
async fn preview(repo: &Repo, top: &Path, changes: &mut Changes) -> ApiResult<()> {
    let base = base(repo).await?;
    let sums = [&COMPARE[..], &["--numstat", "-z", &base, "--"]].concat();
    let sums = parse::sums(&repo.read(&sums).await?);
    let mut room = MAX_TOTAL;
    let mut small = Vec::new();
    for file in &mut changes.files {
        let shown = &mut file.file;
        if file.change == ChangeKind::Untracked {
            read_new(&top.join(&shown.path), shown, &mut room);
            continue;
        }
        let Some((added, removed)) = sums.get(&shown.path) else { continue };
        (shown.added, shown.removed) = (*added, *removed);
        let size = top.join(&shown.path).symlink_metadata().map_or(0, |facts| facts.len());
        if file.change == ChangeKind::Conflicted {
            continue;
        }
        if added + removed > MAX_LINES || size > MAX_BYTES {
            shown.truncated = true;
        } else {
            small.extend(file.from.clone());
            small.push(shown.path.clone());
        }
    }
    if small.is_empty() {
        return Ok(());
    }
    // La même comparaison donne les noms puis les contenus, dans le même ordre. Un fichier devenu un
    // lien occuperait deux places.
    let small: Vec<&str> = small.iter().map(String::as_str).collect();
    let mut names = names(repo, &base, &small).await?;
    names.retain(|(letter, ..)| *letter != b'T');
    let paths: Vec<&str> = names
        .iter()
        .flat_map(|(_, from, path)| from.as_deref().into_iter().chain([path.as_str()]))
        .collect();
    if paths.is_empty() {
        return Ok(());
    }
    let args = ["--src-prefix=a/", "--dst-prefix=b/", "--unified=3", &base, "--"];
    let patches = parse::patches(&repo.read(&[&COMPARE[..], &args, &paths[..]].concat()).await?);
    let mut found: HashMap<String, String> = HashMap::new();
    // Les fichiers ont bougé entre les deux lectures : mieux vaut pas d'aperçu que celui d'un autre.
    if names.len() == patches.len() {
        found.extend(names.into_iter().map(|(_, _, path)| path).zip(patches));
    }
    for file in &mut changes.files {
        if let Some(patch) = found.remove(&file.file.path) {
            keep(&mut file.file, patch, &mut room);
        }
    }
    Ok(())
}

pub(super) fn keep(file: &mut FileChange, patch: String, room: &mut usize) {
    if patch.len() > *room || patch.len() as u64 > MAX_BYTES {
        file.truncated = true;
    } else {
        *room -= patch.len();
        file.patch = patch;
    }
}

/// Un fichier que Git ne suit pas encore : tout y est ajouté.
fn read_new(path: &Path, file: &mut FileChange, room: &mut usize) {
    let mut content = Vec::new();
    if let Ok(target) = std::fs::read_link(path) {
        content = target.to_string_lossy().into_owned().into_bytes();
    } else if let Ok(Some(source)) = util::open_regular(path, OFlags::NOFOLLOW)
        && source.take(MAX_BYTES + 1).read_to_end(&mut content).is_err()
    {
        return;
    }
    if content.len() as u64 > MAX_BYTES {
        file.truncated = true;
        return;
    }
    if content.is_empty() || content.contains(&0) {
        return;
    }
    let text = String::from_utf8_lossy(&content);
    let lines: Vec<&str> = text.lines().collect();
    file.added = u32::try_from(lines.len()).unwrap_or(u32::MAX);
    if file.added > MAX_LINES {
        file.truncated = true;
        return;
    }
    let mut patch = format!("@@ -0,0 +1,{} @@\n", lines.len());
    for line in lines {
        patch.push('+');
        patch.push_str(line);
        patch.push('\n');
    }
    keep(file, patch, room);
}
