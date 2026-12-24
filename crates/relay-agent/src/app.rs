//! État partagé par toutes les routes, et tâches de fond.

use std::collections::HashMap;
use std::hash::{Hash, Hasher};
use std::path::PathBuf;
use std::sync::atomic::{AtomicI64, Ordering};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

use relay_protocol::API_VERSION;
use relay_protocol::projects::Project;
use relay_protocol::sessions::{Session, SessionKind};
use relay_protocol::system::{Health, Needs, ServiceInfo, ServiceMode, TmuxInfo, Topic};
use relay_protocol::tools::ToolId;
use tokio::sync::Notify;

use crate::accounts::{self, AccountRef, Logins};
use crate::aiconfig::health::{self, Checks};
use crate::assistants::Versions;
use crate::auth::Devices;
use crate::chat::Chats;
use crate::config::Config;
use crate::error::{ApiError, ApiResult};
use crate::events::Events;
use crate::jobs::Jobs;
use crate::paths::Paths;
use crate::service::{self, Service};
use crate::sessions::Sessions;
use crate::system::{self, Cpu};
use crate::tmux::server::Tmux;
use crate::tools::Latest;
use crate::update::Updates;
use crate::upkeep::{self, Busy};
use crate::usage::UsageIndex;
use crate::util::{now_ms, path_id, sha256_hex};
use crate::{aiconfig, git, library, needs};

pub const VERSION: &str = env!("CARGO_PKG_VERSION");
const CAPABILITIES: [&str; 20] = [
    "sessions",
    "sessions.reopen",
    "sessions.chat",
    "sessions.trust",
    "projects",
    "projects.graph",
    "projects.create",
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
    "agent.update",
];
const USAGE_MAX_AGE_MS: i64 = 10_000;

pub struct App {
    pub paths: Paths,
    pub config: Arc<Config>,
    pub devices: Devices,
    pub events: Events,
    pub sessions: Arc<Sessions>,
    pub chats: Chats,
    pub jobs: Jobs,
    pub logins: Logins,
    pub latest: Latest,
    pub assistants: Versions,
    /// Réveille la mise à jour automatique des outils.
    pub upkeep: Arc<Notify>,
    pub busy: Busy,
    pub mcp: Checks,
    pub usage: UsageIndex,
    pub library: library::Store,
    pub updates: Updates,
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
            latest: Latest::default(),
            assistants: Versions::default(),
            upkeep: Arc::default(),
            busy: Busy::default(),
            mcp: Checks::default(),
            usage: UsageIndex::new(paths.state()),
            library: library::Store::new(&paths),
            updates: Updates::new(&paths),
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
            match app.upgrade() {
                Some(app) => app.refresh_usage().await,
                None => return,
            }
            tokio::time::sleep(Duration::from_secs(60)).await;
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
