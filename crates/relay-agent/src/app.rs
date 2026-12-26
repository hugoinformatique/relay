//! État partagé par toutes les routes, et tâches de fond.

use std::collections::HashMap;
use std::hash::{Hash, Hasher};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicI64, Ordering};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

use relay_protocol::API_VERSION;
use relay_protocol::points::Restored;
use relay_protocol::projects::{Commit, CommitChanges, Project};
use relay_protocol::sessions::{CreateSession, Session, SessionKind};
use relay_protocol::system::{Health, Needs, ServiceInfo, ServiceMode, TmuxInfo, Topic};
use relay_protocol::tools::ToolId;
use tokio::sync::Notify;

use crate::accounts::{self, AccountRef, Logins};
use crate::aiconfig::health::{self, Checks};
use crate::assistants::Versions;
use crate::auth::Devices;
use crate::chat::{Chats, codex};
use crate::config::Config;
use crate::error::{ApiError, ApiResult};
use crate::events::Events;
use crate::jobs::Jobs;
use crate::live::Board;
use crate::paths::Paths;
use crate::phones::{self, Phones};
use crate::points;
use crate::ports::Ports;
use crate::prompts::Prompts;
use crate::push::{self, Push};
use crate::queue::{self, Lines};
use crate::routines::{self, Routines};
use crate::service::{self, Service};
use crate::sessions::Sessions;
use crate::system::{self, Cpu};
use crate::tmux::server::Tmux;
use crate::tools::Latest;
use crate::update::Updates;
use crate::upkeep::{self, Busy};
use crate::usage::UsageIndex;
use crate::util::{now_ms, path_id, sha256_hex};
use crate::voice::Dictation;
use crate::{aiconfig, git, github, handover, history, library, needs, team};

pub const VERSION: &str = env!("CARGO_PKG_VERSION");
const CAPABILITIES: [&str; 40] = [
    "sessions",
    "sessions.reopen",
    "sessions.account",
    "ports",
    "ports.stream",
    "security",
    "sessions.chat",
    "sessions.images",
    "sessions.queue",
    "sessions.trust",
    "team",
    "projects",
    "projects.graph",
    "projects.create",
    "projects.copies",
    "projects.commit",
    "pulls",
    "tools",
    "assistants",
    "auto_update",
    "mcp_health",
    "accounts",
    "usage",
    "usage.projects",
    "config.mcp",
    "config.skills",
    "config.instructions",
    "library",
    "devices.pairing",
    "devices.phones",
    "live",
    "push",
    "agent.update",
    "voice",
    "routines",
    "prompts",
    "sessions.points",
    "search",
    "digest",
    "issues",
];
const USAGE_MAX_AGE_MS: i64 = 10_000;

pub struct App {
    pub paths: Paths,
    pub config: Arc<Config>,
    pub devices: Devices,
    pub events: Events,
    pub sessions: Arc<Sessions>,
    pub chats: Chats,
    /// Demandes à la suite, par session.
    pub queue: Lines,
    /// Tâches programmées.
    pub routines: Routines,
    /// Demandes enregistrées.
    pub prompts: Prompts,
    pub jobs: Jobs,
    pub logins: Logins,
    switching: tokio::sync::Mutex<()>,
    /// Une copie ou un commit à la fois : deux noms libres seraient sinon le même, deux commits se
    /// partageraient le même index.
    copying: tokio::sync::Mutex<()>,
    pub latest: Latest,
    pub assistants: Versions,
    /// Réveille la mise à jour automatique des outils.
    pub upkeep: Arc<Notify>,
    pub busy: Busy,
    pub mcp: Checks,
    pub usage: UsageIndex,
    pub history: history::State,
    pub library: library::Store,
    pub updates: Updates,
    pub ports: Ports,
    pub live: Board,
    pub push: Push,
    pub phones: Arc<Phones>,
    pub dictation: Dictation,
    pub pulls: github::Store,
    pub issues: github::issues::Store,
    pub service: Service,
    pub build_id: String,
    pub listening: Mutex<Vec<String>>,
    cpu: Cpu,
    linger: Mutex<Option<bool>>,
    started: Instant,
    started_at_ms: i64,
    usage_read_at_ms: AtomicI64,
    /// Chemins des projets vus au dernier parcours. Seuls ceux-là sont accessibles par l'API.
    projects: Mutex<HashMap<String, PathBuf>>,
}

/// Empreinte courte du binaire en cours d'exécution, qui distingue deux compilations d'une même version.
pub fn build_id() -> std::io::Result<String> {
    Ok(sha256_hex(&std::fs::read("/proc/self/exe")?)[..12].to_owned())
}

impl App {
    pub async fn start(paths: Paths, mode: ServiceMode) -> std::io::Result<Arc<Self>> {
        let events = Events::default();
        let service = Service::new(mode, paths.clone());
        let tmux = Tmux::locate(&paths).await;
        let sessions =
            Sessions::start(paths.clone(), tmux, service.clone(), events.clone()).await?;
        let config = Arc::new(Config::load(&paths)?);
        let chats =
            Chats::start(paths.clone(), Arc::clone(&config), Arc::clone(&sessions), events.clone());
        let app = Arc::new(Self {
            config,
            devices: Devices::load(&paths)?,
            jobs: Jobs::new(events.clone()),
            logins: Logins::default(),
            switching: tokio::sync::Mutex::default(),
            copying: tokio::sync::Mutex::default(),
            latest: Latest::default(),
            assistants: Versions::default(),
            upkeep: Arc::default(),
            busy: Busy::default(),
            mcp: Checks::default(),
            usage: UsageIndex::new(paths.state()),
            history: history::State::default(),
            library: library::Store::new(&paths),
            updates: Updates::new(&paths),
            ports: Ports::default(),
            live: Board::default(),
            push: Push::load(&paths)?,
            phones: Arc::default(),
            dictation: Dictation::load(&paths)?,
            pulls: github::Store::default(),
            issues: github::issues::Store::default(),
            queue: Lines::load(&paths, events.clone())?,
            routines: Routines::load(&paths, events.clone())?,
            prompts: Prompts::load(&paths, events.clone())?,
            build_id: build_id()?,
            listening: Mutex::default(),
            cpu: Cpu::start(),
            linger: Mutex::new(service::linger().await),
            started: Instant::now(),
            started_at_ms: now_ms(),
            usage_read_at_ms: AtomicI64::new(0),
            projects: Mutex::default(),
            paths,
            events,
            sessions,
            chats,
            service,
        });
        tokio::spawn(Self::watch_usage(Arc::downgrade(&app)));
        tokio::spawn(Self::watch_projects(Arc::downgrade(&app)));
        tokio::spawn(upkeep::watch(Arc::downgrade(&app)));
        tokio::spawn(queue::watch(Arc::downgrade(&app)));
        tokio::spawn(points::watch(Arc::downgrade(&app)));
        tokio::spawn(team::watch(Arc::downgrade(&app)));
        tokio::spawn(routines::watch(Arc::downgrade(&app)));
        tokio::spawn(phones::watch(Arc::downgrade(&app)));
        push::start(&app);
        Ok(app)
    }

    pub async fn health(&self) -> Health {
        let tmux = self.sessions.tmux();
        let running = match tmux {
            Some(tmux) => tmux.identity().await.is_some(),
            None => false,
        };
        Health {
            version: VERSION.to_owned(),
            build_id: self.build_id.clone(),
            api: API_VERSION.to_owned(),
            capabilities: CAPABILITIES.map(str::to_owned).into(),
            started_at_ms: self.started_at_ms,
            uptime_s: self.started.elapsed().as_secs(),
            host: system::host(),
            cpu_percent: self.cpu.percent(),
            load_average: system::load_average(),
            memory: system::memory(),
            disk: system::disk(&self.paths.home),
            tmux: TmuxInfo {
                version: tmux.map(|tmux| tmux.version_text.clone()),
                bundled: tmux.is_some_and(|tmux| tmux.bundled),
                running,
            },
            service: ServiceInfo { mode: self.service.mode, linger: self.linger().await },
            listening: self.listening.lock().unwrap_or_else(PoisonError::into_inner).clone(),
        }
    }

    /// Relu tant que la réponse n'est pas oui : un administrateur a pu l'accorder entre-temps.
    async fn linger(&self) -> Option<bool> {
        let known = *self.linger.lock().unwrap_or_else(PoisonError::into_inner);
        if known == Some(true) || self.service.mode != ServiceMode::Systemd {
            return known;
        }
        let now = service::linger().await;
        *self.linger.lock().unwrap_or_else(PoisonError::into_inner) = now;
        now
    }

    pub async fn needs(&self) -> Needs {
        needs::read(self.service.mode, self.linger().await).await
    }

    pub fn accounts(&self) -> Vec<AccountRef> {
        accounts::known(&self.config, &self.paths.home)
    }

    pub fn account(&self, id: &str) -> ApiResult<AccountRef> {
        accounts::resolve(&self.config, &self.paths.home, id)
    }

    /// Compte d'une session : le sien, sinon celui d'origine de l'outil.
    pub fn session_account(
        &self,
        kind: SessionKind,
        id: Option<&str>,
    ) -> ApiResult<Option<AccountRef>> {
        let tool = match kind {
            SessionKind::Shell | SessionKind::Assistant => return Ok(None),
            SessionKind::Claude => ToolId::Claude,
            SessionKind::Codex => ToolId::Codex,
        };
        let Some(id) = id else {
            let mut accounts = self.accounts().into_iter();
            return Ok(accounts.find(|account| account.tool == tool && account.default));
        };
        let account = self.account(id)?;
        if account.tool != tool {
            return Err(ApiError::invalid("wrong_account", "this account belongs to another tool"));
        }
        Ok(Some(account))
    }

    /// Ouvre une session, dans une copie de travail neuve si elle est demandée. Rend alors aussi la
    /// copie.
    pub async fn open_session(
        &self,
        mut request: CreateSession,
        lead: Option<String>,
    ) -> ApiResult<(Session, Option<git::copies::Copy>)> {
        upkeep::ready(self, request.kind, request.assistant.as_deref())?;
        let account = self.session_account(request.kind, request.account_id.as_deref())?;
        let Some(wanted) = request.copy.take() else {
            return Ok((self.sessions.create(&request, account, lead).await?, None));
        };
        let folder = self.sessions.folder(request.cwd.as_deref())?;
        let _guard = self.copying.lock().await;
        let copy = git::copies::add(&folder, wanted.name.as_deref(), &self.paths.home).await?;
        request.cwd = Some(copy.folder.to_string_lossy().into_owned());
        // Le nom choisi dit déjà ce que la session fait.
        request.name = request.name.or(wanted.name);
        match self.sessions.create(&request, account, lead).await {
            Ok(session) => {
                self.events.changed(Topic::Projects, None);
                Ok((session, Some(copy)))
            }
            Err(error) => {
                copy.undo().await;
                Err(error)
            }
        }
    }

    /// Retire la copie d'un projet qui contient `copy`, si personne n'y travaille. Rend sa branche si
    /// elle est gardée.
    pub async fn remove_copy(&self, project: &Path, copy: &Path) -> ApiResult<Option<String>> {
        let _guard = self.copying.lock().await;
        // Effacée à la main, elle n'a plus que son chemin.
        let folder = copy.canonicalize().unwrap_or_else(|_| copy.to_path_buf());
        let top = git::top(&folder).filter(|_| folder.is_dir());
        let folder = top.map(Path::to_path_buf).unwrap_or(folder);
        if self.sessions.inside(&folder) {
            return Err(ApiError::conflict("copy_in_use", "a session is open in this copy"));
        }
        let kept = git::copies::remove(project, &folder).await?;
        self.events.changed(Topic::Projects, None);
        Ok(kept)
    }

    /// Enregistre les fichiers relus d'un projet ou d'une de ses copies.
    pub async fn commit(&self, folder: &Path, wanted: &CommitChanges) -> ApiResult<Commit> {
        let _guard = self.copying.lock().await;
        let commit = git::review::commit(folder, wanted, &self.paths.home).await?;
        self.events.changed(Topic::Projects, None);
        Ok(commit)
    }

    /// Remet les fichiers d'une session dans l'état d'un point.
    pub async fn restore_point(&self, session: &str, point: &str) -> ApiResult<Restored> {
        // Ni copie ni commit pendant que les fichiers changent.
        let _guard = self.copying.lock().await;
        let restored = self.chats.points().restore(session, point).await?;
        self.events.changed(Topic::Projects, None);
        Ok(restored)
    }

    /// Dossier d'un projet, ou celui de ses worktrees qui contient `folder`.
    pub async fn project_folder(&self, id: &str, folder: Option<&str>) -> ApiResult<PathBuf> {
        let project = self.project_path(id).await?;
        let Some(folder) = folder.map(Path::new) else { return Ok(project) };
        let folder = folder.canonicalize().ok();
        let top = folder.and_then(|folder| Some(git::top(&folder)?.to_path_buf()));
        let known = |top: &PathBuf| {
            let main = git::in_main_worktree(top).unwrap_or_else(|| top.clone());
            project.canonicalize().is_ok_and(|path| path == main)
        };
        top.filter(known).ok_or_else(|| {
            ApiError::not_found("copy_not_found", "this is not a copy of the project")
        })
    }

    /// Continue la conversation d'une session avec un autre compte du même outil. Si quoi que ce soit
    /// échoue, la session retrouve son compte et sa conversation.
    pub async fn switch_account(&self, id: &str, account: &str) -> ApiResult<Session> {
        // Un seul passage à la fois : un second appel verrait la session entre deux comptes.
        let _guard = self.switching.lock().await;
        let session = self.sessions.get(id)?;
        let to = self.session_account(session.kind, Some(account))?.ok_or_else(|| {
            ApiError::invalid("wrong_account", "this session does not use an account")
        })?;
        let seat = self.sessions.seat(id)?;
        let from = match seat.config_dir {
            // Le compte a pu être oublié depuis : son dossier suffit.
            Some(config_dir) => AccountRef { config_dir, ..to.clone() },
            None => self.session_account(session.kind, None)?.unwrap_or_else(|| to.clone()),
        };
        if from.config_dir == to.config_dir {
            return Err(ApiError::conflict(
                "same_account",
                "the session already uses this account",
            ));
        }
        if self.logins.logged_out(&to, &self.paths.home).await {
            return Err(ApiError::conflict("account_logged_out", "this account is not logged in"));
        }

        if seat.running {
            self.sessions.leave(id).await?;
        }
        let moved = self.move_conversation(&from, to, id, seat.conversation_id).await;
        if moved.is_err() && seat.running {
            // L'erreur du passage est celle à montrer, pas celle d'un retour lui aussi manqué.
            let _ = self.reopen(id).await;
        }
        moved
    }

    async fn move_conversation(
        &self,
        from: &AccountRef,
        to: AccountRef,
        session: &str,
        conversation: Option<String>,
    ) -> ApiResult<Session> {
        let Some(conversation) = conversation else {
            return self.sessions.reopen(session, Some(to)).await;
        };
        if to.tool == ToolId::Codex {
            codex::unload(&to.config_dir, &conversation).await.map_err(|error| {
                ApiError::internal(
                    "Codex still holds this conversation under the other account",
                    error,
                )
            })?;
        }
        // Ce que l'ancien compte a consommé est arrêté ici.
        self.usage.refresh(&self.accounts()).await;
        let journals = self.usage.journals(from, &conversation);
        let gone = self.usage.leaving(from, &to, &conversation);
        let (tool, source, target) = (from.tool, from.config_dir.clone(), to.config_dir.clone());
        let copied = tokio::task::spawn_blocking(move || {
            handover::copy(tool, &conversation, &source, &target, &journals)
        });
        match copied.await {
            Ok(Ok(())) => {}
            Ok(Err(handover::Failure::Diverged)) => {
                return Err(ApiError::conflict(
                    "conversation_diverged",
                    "this conversation went on separately under the other account",
                ));
            }
            Ok(Err(handover::Failure::Io(error))) => {
                return Err(ApiError::internal("the conversation could not be copied", error));
            }
            Err(error) => {
                return Err(ApiError::internal("the conversation could not be copied", error));
            }
        }
        let session = self.sessions.reopen(session, Some(to)).await?;
        if let Err(error) = self.usage.moved(gone) {
            tracing::warn!(%error, "account change not recorded, usage will be attributed to one account");
        }
        self.usage_read_at_ms.store(0, Ordering::Relaxed);
        Ok(session)
    }

    pub async fn reopen(&self, id: &str) -> ApiResult<Session> {
        let session = self.sessions.get(id)?;
        let account = self.session_account(session.kind, session.account_id.as_deref())?;
        self.sessions.reopen(id, account).await
    }

    /// Demande à chaque CLI l'état de ses serveurs MCP. La réponse arrive par un événement.
    pub fn check_mcp(self: &Arc<Self>, force: bool) {
        if !self.mcp.begin(force) {
            return;
        }
        let app = self.clone();
        tokio::spawn(async move {
            loop {
                let servers = health::check(&app.accounts(), &app.paths.home).await;
                let again = app.mcp.finish(servers);
                app.events.changed(Topic::Mcp, None);
                if !again {
                    return;
                }
            }
        });
    }

    pub fn roots(&self) -> Vec<PathBuf> {
        self.config.get().roots.unwrap_or_else(|| git::default_roots(&self.paths.home))
    }

    pub async fn discover(&self) -> Vec<Project> {
        let found = git::discover(&self.roots()).await;
        let paths = found.iter().map(|project| (project.id.clone(), PathBuf::from(&project.path)));
        *self.projects.lock().unwrap_or_else(PoisonError::into_inner) = paths.collect();
        found
    }

    /// Chemin d'un projet, d'après son identifiant. Jamais un chemin fourni par le client.
    pub async fn project_path(&self, id: &str) -> ApiResult<PathBuf> {
        let known = || {
            let projects = self.projects.lock().unwrap_or_else(PoisonError::into_inner);
            projects.get(id).filter(|path| path_id(path) == id && path.is_dir()).cloned()
        };
        if let Some(path) = known() {
            return Ok(path);
        }
        self.discover().await;
        known().ok_or_else(|| ApiError::not_found("project_not_found", "unknown project"))
    }

    /// Dossiers des projets connus ; parcourt les racines si ce n'est pas encore fait.
    pub async fn known_projects(&self) -> Vec<PathBuf> {
        let known: Vec<PathBuf> = {
            let projects = self.projects.lock().unwrap_or_else(PoisonError::into_inner);
            projects.values().cloned().collect()
        };
        if known.is_empty() {
            return self.discover().await.into_iter().map(|project| project.path.into()).collect();
        }
        known
    }

    pub async fn config_sources(&self) -> aiconfig::Sources {
        let mut projects = self.known_projects().await;
        projects.sort();
        aiconfig::Sources { home: self.paths.home.clone(), accounts: self.accounts(), projects }
    }

    /// Relit les journaux si la dernière lecture date.
    pub async fn refresh_usage(&self) {
        let last = self.usage_read_at_ms.load(Ordering::Relaxed);
        if now_ms() - last < USAGE_MAX_AGE_MS {
            return;
        }
        self.usage_read_at_ms.store(now_ms(), Ordering::Relaxed);
        if self.usage.refresh(&self.accounts()).await {
            self.events.changed(Topic::Usage, None);
        }
    }

    async fn watch_usage(app: std::sync::Weak<Self>) {
        loop {
            let Some(running) = app.upgrade() else { return };
            running.refresh_usage().await;
            let sessions = Arc::clone(&running.sessions);
            drop(running);
            let reached = sessions.limit_reached.notified();
            if tokio::time::timeout(Duration::from_secs(60), reached).await.is_ok() {
                // L'outil vient d'écrire ses limites, ou finit de le faire : elles sont relues sans
                // attendre, pour dire quand le compte revient.
                tokio::time::sleep(Duration::from_secs(1)).await;
                if let Some(app) = app.upgrade() {
                    app.usage_read_at_ms.store(0, Ordering::Relaxed);
                }
            }
        }
    }

    /// Signale les changements Git, tant qu'un client écoute.
    async fn watch_projects(app: std::sync::Weak<Self>) {
        let mut previous = None;
        loop {
            tokio::time::sleep(Duration::from_secs(20)).await;
            let Some(app) = app.upgrade() else { return };
            if !app.events.has_listeners() {
                previous = None;
                continue;
            }
            let projects = app.discover().await;
            let mut hasher = std::hash::DefaultHasher::new();
            serde_json::to_string(&projects).unwrap_or_default().hash(&mut hasher);
            let current = Some(hasher.finish());
            if previous.is_some() && previous != current {
                app.events.changed(Topic::Projects, None);
            }
            previous = current;
        }
    }
}
