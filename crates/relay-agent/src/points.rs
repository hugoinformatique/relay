//! Retour en arrière : avant chaque demande, l'état des fichiers du projet est gardé dans Git.
//!
//! Les références `refs/relay/points/<session>/<point>` retiennent les objets ; le reste (texte de la
//! demande, ce qui ne doit pas être touché) est dans le dossier d'état, privé. Un retour ne change
//! que des fichiers, après avoir gardé leur état présent.

mod disk;
#[cfg(test)]
mod tests;

use std::collections::{BTreeSet, HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError, Weak};
use std::time::{Duration, Instant};

use relay_protocol::chat::ToolState;
use relay_protocol::points::{Point, PointDetail, PointKind, Points, PointsAccess, Restored};
use relay_protocol::sessions::{Session, SessionKind};
use serde::{Deserialize, Serialize};

use self::disk::{Found, Root};
use crate::app::App;
use crate::error::{ApiError, ApiResult};
use crate::git;
use crate::git::points::{Cache, Entry, REFS, Snapshot, Tree, Worktree, prune};
use crate::paths::Paths;
use crate::sessions::Sessions;
use crate::util::{create_private_dir, cut, now_ms, random_hex, read_json, write_json};

/// Un message n'attend pas son point plus longtemps.
pub const BEFORE_SEND: Duration = Duration::from_secs(3);
/// Le hook de Claude Code abandonne après deux secondes.
pub const BEFORE_HOOK: Duration = Duration::from_millis(1_500);
const KEPT: usize = 40;
const KEPT_MS: i64 = 14 * 24 * 3_600_000;
const SWEEP: Duration = Duration::from_secs(3_600);
const TEXT: usize = 200;
/// Fichiers détaillés au plus ; le total reste exact.
const DETAILED: usize = 500;
/// Au-delà, l'annonce d'un tour sans texte ne vient plus de notre envoi.
const HEARD: Duration = Duration::from_secs(30);
/// Un message peut attendre longtemps dans l'outil avant qu'il l'annonce.
const WAITED: Duration = Duration::from_secs(3_600);

#[derive(Debug, Clone, Serialize, Deserialize)]
struct Stored {
    id: String,
    kind: PointKind,
    at_ms: i64,
    text: Option<String>,
    commit: String,
    head: String,
    /// Dossier de travail, et dossier Git qui porte la référence.
    top: PathBuf,
    common: PathBuf,
    /// Chemins à ne jamais toucher, chaque octet écrit comme un caractère.
    protected: Vec<String>,
    skipped: Vec<String>,
}

impl Stored {
    fn point(&self) -> Point {
        Point { id: self.id.clone(), kind: self.kind, at_ms: self.at_ms, text: self.text.clone() }
    }
}

/// Texte d'une demande sans les repères d'images que l'outil y ajoute, ni les blancs.
fn said(text: &str) -> String {
    let mut rest = text;
    let mut kept = String::new();
    while let Some(at) = rest.find("[Image #") {
        let Some(end) = rest[at..].find(']') else { break };
        kept.push_str(&rest[..at]);
        rest = &rest[at + end + 1..];
    }
    kept.push_str(rest);
    kept.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Un nom de fichier n'est pas forcément du texte.
fn pack(path: &[u8]) -> String {
    path.iter().map(|byte| char::from(*byte)).collect()
}

fn unpack(text: &str) -> Vec<u8> {
    text.chars().filter_map(|c| u8::try_from(c).ok()).collect()
}

fn covered(protected: &BTreeSet<Vec<u8>>, path: &[u8]) -> bool {
    protected.contains(path)
        || path
            .iter()
            .enumerate()
            .any(|(at, byte)| *byte == b'/' && protected.contains(&path[..=at]))
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

fn unsupported() -> ApiError {
    ApiError::conflict("points_unsupported", "this session keeps no restore point")
}

fn no_repository() -> ApiError {
    ApiError::conflict("not_a_git_repository", "this folder has no git repository with a commit")
}

fn too_large() -> ApiError {
    ApiError::conflict("points_too_large", "too many untracked files to keep them")
}

fn unknown_point() -> ApiError {
    ApiError::not_found("point_not_found", "this restore point is gone")
}

/// Ce qu'un retour changerait.
struct Plan {
    remove: Vec<Vec<u8>>,
    write: Vec<Vec<u8>>,
}

#[derive(Debug)]
pub struct Store {
    paths: Paths,
    sessions: Arc<Sessions>,
    /// Une prise ou un retour à la fois par dossier.
    folders: Mutex<HashMap<PathBuf, Arc<tokio::sync::Mutex<Cache>>>>,
    /// Les fichiers d'état se lisent et se réécrivent d'un bloc.
    records: tokio::sync::Mutex<()>,
    /// Messages envoyés par Relay, dont l'outil va annoncer le tour.
    sent: Mutex<HashMap<String, Vec<(String, Instant)>>>,
    /// Sessions Codex vues au travail ou au repos.
    turns: Mutex<HashMap<String, bool>>,
}

impl Store {
    #[must_use]
    pub fn new(paths: Paths, sessions: Arc<Sessions>) -> Self {
        Self {
            paths,
            sessions,
            folders: Mutex::default(),
            records: tokio::sync::Mutex::default(),
            sent: Mutex::default(),
            turns: Mutex::default(),
        }
    }

    fn shelf(&self) -> PathBuf {
        self.paths.state().join("points")
    }

    fn file(&self, session: &str) -> PathBuf {
        self.shelf().join(format!("{session}.json"))
    }

    fn scratch(&self) -> PathBuf {
        self.shelf().join("tmp")
    }

    fn read(&self, session: &str) -> ApiResult<Vec<Stored>> {
        let read = read_json(&self.file(session));
        let read = read.map_err(|error| ApiError::internal("the points cannot be read", error))?;
        Ok(read.unwrap_or_default())
    }

    fn folder(&self, top: &Path) -> Arc<tokio::sync::Mutex<Cache>> {
        Arc::clone(lock(&self.folders).entry(top.to_path_buf()).or_default())
    }

    /// Dossier de travail d'une session qui peut avoir des points.
    fn place(&self, session: &str) -> ApiResult<PathBuf> {
        let info = self.sessions.watched(session);
        let info =
            info.ok_or_else(|| ApiError::not_found("session_not_found", "unknown session"))?;
        if !matches!(info.kind, SessionKind::Claude | SessionKind::Codex) {
            return Err(unsupported());
        }
        git::top(&info.cwd).map(Path::to_path_buf).ok_or_else(no_repository)
    }

    async fn open(&self, session: &str) -> ApiResult<(PathBuf, Worktree, String)> {
        let top = self.place(session)?;
        let tree = Worktree::open(&top).await?;
        let head = tree.head().await.ok_or_else(no_repository)?;
        Ok((top, tree, head))
    }

    async fn present(&self, tree: &Worktree, cache: &mut Cache) -> ApiResult<Snapshot> {
        let listing = tree.list().await?;
        if listing.too_large {
            return Err(too_large());
        }
        create_private_dir(&self.scratch())
            .map_err(|error| ApiError::internal("the point could not be written", error))?;
        tree.snapshot(listing, &self.scratch(), cache).await
    }

    /// Garde l'état présent. Passé `deadline`, la demande est partie et l'outil a pu écrire : rien
    /// n'est enregistré, la lecture n'aura servi qu'à aller plus vite la fois suivante.
    pub async fn take(
        &self,
        session: &str,
        text: Option<&str>,
        deadline: Option<Instant>,
    ) -> ApiResult<Option<Point>> {
        let (top, tree, head) = self.open(session).await?;
        let folder = self.folder(&top);
        let mut cache = folder.lock().await;
        let snapshot = self.present(&tree, &mut cache).await?;
        if deadline.is_some_and(|deadline| Instant::now() >= deadline) {
            return Ok(None);
        }
        let text = text.map(str::trim).filter(|text| !text.is_empty());
        let text = text.map(|text| cut(text, TEXT).0);
        let kind = PointKind::Request;
        let stored = self.record(session, &top, &tree, &head, &snapshot, kind, text).await?;
        Ok(Some(stored.point()))
    }

    #[allow(clippy::too_many_arguments)]
    async fn record(
        &self,
        session: &str,
        top: &Path,
        tree: &Worktree,
        head: &str,
        snapshot: &Snapshot,
        kind: PointKind,
        text: Option<String>,
    ) -> ApiResult<Stored> {
        let id = random_hex(8).map_err(|error| ApiError::internal("no random numbers", error))?;
        let commit = tree.commit(&snapshot.id, head).await?;
        let stored = Stored {
            id,
            kind,
            at_ms: now_ms(),
            text,
            commit,
            head: head.to_owned(),
            top: top.to_path_buf(),
            common: tree.common_dir().await?,
            protected: snapshot.protected.iter().map(|path| pack(path)).collect(),
            skipped: snapshot.skipped.iter().map(|path| pack(path)).collect(),
        };
        let _guard = self.records.lock().await;
        tree.keep_ref(&format!("{REFS}/{session}/{}", stored.id), &stored.commit).await?;
        let mut kept = self.read(session)?;
        kept.push(stored.clone());
        self.save(session, kept).await?;
        Ok(stored)
    }

    /// Applique les limites de nombre et d'âge, puis retire les références qui ne servent plus.
    /// Sous le verrou des fichiers d'état.
    async fn save(&self, session: &str, mut points: Vec<Stored>) -> ApiResult<()> {
        let commons: BTreeSet<PathBuf> = points.iter().map(|point| point.common.clone()).collect();
        let oldest = now_ms() - KEPT_MS;
        points.retain(|point| point.at_ms >= oldest);
        let excess = points.len().saturating_sub(KEPT);
        points.drain(..excess);
        let failed = |error| ApiError::internal("the points cannot be saved", error);
        if points.is_empty() {
            if let Err(error) = std::fs::remove_file(self.file(session))
                && error.kind() != std::io::ErrorKind::NotFound
            {
                return Err(failed(error));
            }
        } else {
            create_private_dir(&self.shelf()).map_err(failed)?;
            write_json(&self.file(session), &points).map_err(failed)?;
        }
        for common in commons {
            let keep: HashSet<String> = points
                .iter()
                .filter(|point| point.common == common)
                .map(|point| point.id.clone())
                .collect();
            if let Err(error) = prune(&common, session, &keep).await {
                tracing::warn!(%error, "old restore points not removed");
            }
        }
        Ok(())
    }

    /// Prend un point avant une demande, sans jamais la retenir au-delà de `limit`.
    pub async fn before(self: &Arc<Self>, session: &str, text: Option<&str>, limit: Duration) {
        let (store, session) = (Arc::clone(self), session.to_owned());
        let text = text.map(str::to_owned);
        let deadline = Instant::now() + limit;
        let task = tokio::spawn(async move {
            if let Err(error) = store.take(&session, text.as_deref(), Some(deadline)).await
                && !matches!(error.code, "not_a_git_repository" | "points_unsupported")
            {
                tracing::warn!(%error, session, "no restore point before this request");
            }
        });
        if tokio::time::timeout(limit, task).await.is_err() {
            tracing::warn!("the restore point took too long, the request goes without it");
        }
    }

    /// Relay envoie ce message : l'annonce qu'en fera l'outil ne demandera pas un second point.
    pub fn sending(&self, session: &str, text: &str) {
        let mut sent = lock(&self.sent);
        let waiting = sent.entry(session.to_owned()).or_default();
        waiting.retain(|(_, at)| at.elapsed() < WAITED);
        waiting.push((said(text), Instant::now()));
        let excess = waiting.len().saturating_sub(20);
        waiting.drain(..excess);
    }

    /// Vrai si l'outil annonce un message que Relay vient d'envoyer. `None` : il n'en dit pas le
    /// texte.
    pub fn heard(&self, session: &str, prompt: Option<&str>) -> bool {
        let mut sent = lock(&self.sent);
        let Some(waiting) = sent.get_mut(session) else { return false };
        let prompt = prompt.map(said);
        let found = waiting.iter().position(|(text, at)| match &prompt {
            // Le même texte en entier : un « ok » envoyé ne doit pas couvrir une demande qui le cite.
            Some(prompt) if !text.is_empty() => at.elapsed() < WAITED && prompt == text,
            _ => at.elapsed() < HEARD,
        });
        found.map(|rank| waiting.remove(rank)).is_some()
    }

    /// Codex n'annonce pas ses demandes tapées au terminal : le point est pris quand le tour
    /// commence.
    pub fn turn(self: &Arc<Self>, session: &str, busy: bool) {
        let before = lock(&self.turns).insert(session.to_owned(), busy);
        if before == Some(false) && busy && !self.heard(session, None) {
            let (store, session) = (Arc::clone(self), session.to_owned());
            tokio::spawn(async move { store.before(&session, None, BEFORE_SEND).await });
        }
    }

    pub async fn list(&self, session: &str) -> ApiResult<Points> {
        let access = match self.open(session).await {
            Ok((_, tree, _)) => {
                if tree.list().await?.too_large {
                    PointsAccess::TooLarge
                } else {
                    PointsAccess::Ready
                }
            }
            Err(error) if error.code == "points_unsupported" => PointsAccess::Unsupported,
            Err(error) if error.code == "not_a_git_repository" => PointsAccess::NoRepository,
            Err(error) => return Err(error),
        };
        let top = self.place(session).ok();
        let points = self.read(session)?;
        let oldest = now_ms() - KEPT_MS;
        let items = points
            .iter()
            .rev()
            .filter(|point| point.at_ms >= oldest && Some(&point.top) == top.as_ref())
            .map(Stored::point)
            .collect();
        Ok(Points { access, items })
    }

    fn wanted(&self, session: &str, top: &Path, point: &str) -> ApiResult<Stored> {
        let mut points = self.read(session)?.into_iter();
        points.find(|one| one.id == point && one.top == top).ok_or_else(unknown_point)
    }

    /// Autres sessions ouvertes dans le même dossier de travail.
    fn neighbours(&self, top: &Path) -> Vec<Session> {
        let mut sessions = self.sessions.list();
        sessions.retain(|session| git::top(Path::new(&session.cwd)) == Some(top));
        sessions
    }

    pub async fn detail(&self, session: &str, point: &str) -> ApiResult<PointDetail> {
        let (top, tree, _) = self.open(session).await?;
        let stored = self.wanted(session, &top, point)?;
        let folder = self.folder(&top);
        let mut cache = folder.lock().await;
        let present = self.present(&tree, &mut cache).await?;
        let wanted = tree.files_of(&stored.commit).await?;
        let plan = plan(&top, &present, &wanted, &stored)?;
        let mut paths: Vec<&[u8]> =
            plan.remove.iter().chain(&plan.write).map(Vec::as_slice).collect();
        paths.sort_unstable();
        paths.dedup();
        let files_total = u32::try_from(paths.len()).unwrap_or(u32::MAX);
        paths.truncate(DETAILED);
        let sizes = paths
            .iter()
            .filter_map(|path| {
                let file = std::str::from_utf8(path).ok()?;
                let size = top.join(file).symlink_metadata().ok()?.len();
                Some((file.to_owned(), size))
            })
            .collect();
        let files = tree.diff(&present.id, &stored.commit, &paths, &sizes).await?;
        let skipped: BTreeSet<Vec<u8>> = stored
            .skipped
            .iter()
            .map(|path| unpack(path))
            .chain(present.skipped.iter().cloned())
            .collect();
        let others = self.neighbours(&top).into_iter().filter(|other| other.id != session);
        Ok(PointDetail {
            point: stored.point(),
            files,
            files_total,
            skipped: skipped
                .iter()
                .map(|path| String::from_utf8_lossy(path).into_owned())
                .collect(),
            commits_since: tree.commits_since(&stored.head).await,
            shared_with: others.map(|other| other.id).collect(),
        })
    }

    /// Remet les fichiers dans l'état d'un point. L'appelant tient le verrou des copies et des
    /// commits.
    pub async fn restore(&self, session: &str, point: &str) -> ApiResult<Restored> {
        let (top, tree, head) = self.open(session).await?;
        let stored = self.wanted(session, &top, point)?;
        let working = |other: &Session| {
            other.working == Some(true)
                || other.waiting
                || other.agents.iter().any(|agent| agent.state == ToolState::Running)
        };
        if self.neighbours(&top).iter().any(working) {
            return Err(ApiError::conflict("session_busy", "a tool is working in this folder"));
        }
        let folder = self.folder(&top);
        let mut cache = folder.lock().await;
        let present = self.present(&tree, &mut cache).await?;
        let wanted = tree.files_of(&stored.commit).await?;
        let plan = plan(&top, &present, &wanted, &stored)?;
        // Tous les contenus sont lus avant la première écriture, ceux du retour sur ses pas compris.
        let needed: Vec<&str> = plan
            .write
            .iter()
            .filter_map(|path| wanted.get(path))
            .chain(plan.write.iter().chain(&plan.remove).filter_map(|path| present.files.get(path)))
            .map(|entry| entry.oid.as_str())
            .collect();
        let blobs = tree.blobs(&needed, &self.scratch()).await?;
        let kind = PointKind::Restore;
        let undo = self.record(session, &top, &tree, &head, &present, kind, None).await?;

        let root = Root::new(&top);
        let mut touched = Vec::new();
        if let Err((path, error)) =
            apply(&root, &plan, &present.files, &wanted, &blobs, &mut touched)
        {
            let back = revert(&root, &touched, &present.files, &blobs);
            // Des dossiers ont pu être créés pour le fichier refusé.
            if !present.files.contains_key(&path) {
                root.prune(&path);
            }
            let path = String::from_utf8_lossy(&path).into_owned();
            tracing::warn!(%error, path, "restore stopped, going back");
            let state = if back {
                "the files were put back as they were"
            } else {
                "some files could not be put back, the point made just before holds them"
            };
            return Err(ApiError::conflict("restore_failed", format!("{path}: {error}; {state}")));
        }
        let mut changed: Vec<&Vec<u8>> = plan.remove.iter().chain(&plan.write).collect();
        changed.sort_unstable();
        changed.dedup();
        Ok(Restored { files: u32::try_from(changed.len()).unwrap_or(u32::MAX), undo: undo.point() })
    }

    /// La session est fermée pour de bon : ses points et leurs références partent avec elle.
    pub async fn forget(&self, session: &str) {
        let _guard = self.records.lock().await;
        let Ok(points) = self.read(session) else { return };
        lock(&self.sent).remove(session);
        lock(&self.turns).remove(session);
        let commons: BTreeSet<PathBuf> = points.into_iter().map(|point| point.common).collect();
        for common in commons {
            if let Err(error) = prune(&common, session, &HashSet::new()).await {
                // Le fichier reste : le prochain ménage réessaiera.
                tracing::warn!(%error, "restore points not removed");
                return;
            }
        }
        let _ = std::fs::remove_file(self.file(session));
    }

    /// Ménage : sessions disparues, points trop vieux.
    pub async fn sweep(&self) {
        let Ok(entries) = std::fs::read_dir(self.shelf()) else { return };
        let sessions: Vec<String> = entries
            .filter_map(|entry| {
                let name = entry.ok()?.file_name().into_string().ok()?;
                name.strip_suffix(".json").map(str::to_owned)
            })
            .collect();
        for session in sessions {
            if self.sessions.get(&session).is_err() {
                self.forget(&session).await;
                continue;
            }
            let _guard = self.records.lock().await;
            let Ok(points) = self.read(&session) else { continue };
            if let Err(error) = self.save(&session, points).await {
                tracing::warn!(%error, "restore points not tidied");
            }
        }
    }
}

pub async fn watch(app: Weak<App>) {
    tokio::time::sleep(Duration::from_secs(60)).await;
    loop {
        let Some(app) = app.upgrade() else { return };
        app.chats.points().sweep().await;
        drop(app);
        tokio::time::sleep(SWEEP).await;
    }
}

/// Fichiers à effacer et à écrire. Refuse d'emblée ce qui ne pourrait se faire qu'en écrasant un
/// fichier qui n'est pas gardé.
fn plan(top: &Path, present: &Snapshot, wanted: &Tree, stored: &Stored) -> ApiResult<Plan> {
    let mut protected: BTreeSet<Vec<u8>> =
        stored.protected.iter().map(|path| unpack(path)).collect();
    protected.extend(present.skipped.iter().cloned());
    let remove: Vec<Vec<u8>> = present
        .files
        .keys()
        .filter(|path| !wanted.contains_key(*path) && !covered(&protected, path))
        .cloned()
        .collect();
    let removed: HashSet<&[u8]> = remove.iter().map(Vec::as_slice).collect();
    let root = Root::new(top);
    let mut write = Vec::new();
    for (path, entry) in wanted {
        match present.files.get(path) {
            Some(now) if now.same(entry) => continue,
            Some(_) => {}
            None => {
                let blocked = || {
                    let path = String::from_utf8_lossy(path);
                    let message = format!("{path} is taken by a file that is not kept");
                    ApiError::conflict("restore_blocked", message)
                };
                // Un fichier ou un lien effacé par ce retour libère la place de ses enfants.
                let freed = path
                    .iter()
                    .enumerate()
                    .any(|(at, byte)| *byte == b'/' && removed.contains(&path[..at]));
                if !freed {
                    match root.find(path).map_err(|_| blocked())?.0 {
                        Found::Nothing => {}
                        // Ignoré ou trop lourd aujourd'hui : il reste tel quel.
                        Found::File => continue,
                        Found::Folder => {
                            if !emptied(top, path, &removed) {
                                return Err(blocked());
                            }
                        }
                    }
                }
            }
        }
        write.push(path.clone());
    }
    Ok(Plan { remove, write })
}

/// Vrai si le retour efface tout ce que ce dossier contient.
fn emptied(top: &Path, folder: &[u8], removed: &HashSet<&[u8]>) -> bool {
    use std::os::unix::ffi::{OsStrExt, OsStringExt};
    let Ok(entries) = std::fs::read_dir(top.join(std::ffi::OsStr::from_bytes(folder))) else {
        return false;
    };
    entries.into_iter().all(|entry| {
        let Ok(entry) = entry else { return false };
        let child = [folder, b"/", &entry.file_name().into_vec()].concat();
        if entry.file_type().is_ok_and(|kind| kind.is_dir()) {
            emptied(top, &child, removed)
        } else {
            removed.contains(child.as_slice())
        }
    })
}

type Blobs = HashMap<String, Vec<u8>>;

/// Chaque chemin est revérifié juste avant d'être touché : ce qui a changé depuis que l'état présent a
/// été gardé n'est pas écrasé.
fn apply(
    root: &Root<'_>,
    plan: &Plan,
    present: &Tree,
    wanted: &Tree,
    blobs: &Blobs,
    touched: &mut Vec<Vec<u8>>,
) -> Result<(), (Vec<u8>, std::io::Error)> {
    let moved = || std::io::Error::other("it changed during the restore");
    let unchanged = |path: &[u8], known: &Entry| {
        let (_, stamp) = root.find(path)?;
        if stamp == known.stamp { Ok(()) } else { Err(moved()) }
    };
    for path in &plan.remove {
        let step = || {
            if let Some(known) = present.get(path) {
                unchanged(path, known)?;
            }
            root.remove(path)
        };
        step().map_err(|error| (path.clone(), error))?;
        touched.push(path.clone());
        root.prune(path);
    }
    for path in &plan.write {
        let Some(entry) = wanted.get(path) else { continue };
        let step = || {
            if let Some(known) = present.get(path) {
                unchanged(path, known)?;
            } else {
                match root.find(path)?.0 {
                    Found::Nothing => {}
                    Found::Folder => root.clear(path)?,
                    Found::File => return Err(moved()),
                }
            }
            let content = blobs.get(&entry.oid).ok_or_else(moved)?;
            root.write(path, entry.mode, content)
        };
        step().map_err(|error| (path.clone(), error))?;
        touched.push(path.clone());
    }
    Ok(())
}

/// Revient sur les chemins déjà touchés. Faux si l'un d'eux n'a pas pu être remis.
fn revert(root: &Root<'_>, touched: &[Vec<u8>], present: &Tree, blobs: &Blobs) -> bool {
    let mut whole = true;
    // D'abord ce que le retour a créé : un fichier neuf peut occuper la place d'un ancien dossier.
    for path in touched.iter().rev().filter(|path| !present.contains_key(*path)) {
        match root.remove(path) {
            Ok(()) => root.prune(path),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
            Err(error) => {
                tracing::error!(%error, "a restored file could not be removed");
                whole = false;
            }
        }
    }
    for path in touched.iter().rev() {
        let Some(entry) = present.get(path) else { continue };
        let Some(content) = blobs.get(&entry.oid) else { continue };
        if let Err(error) = root.write(path, entry.mode, content) {
            tracing::error!(%error, "a file could not be put back");
            whole = false;
        }
    }
    whole
}
