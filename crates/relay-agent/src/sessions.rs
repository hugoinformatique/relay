//! Sessions de terminal : ce que Relay en retient, et leur cycle de vie.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use relay_protocol::queue::QueueHold;
use relay_protocol::sessions::{CreateSession, Session, SessionAgent, SessionKind, SessionState};
use relay_protocol::system::Topic;
use relay_protocol::tools::ToolId;
use serde::{Deserialize, Serialize};
use tokio::sync::mpsc;

use crate::accounts::AccountRef;
use crate::assistants;
use crate::auth::clean_name;
use crate::chat::claude::transcript;
use crate::chat::codex::bridge::{self, Linked};
use crate::error::{ApiError, ApiResult};
use crate::events::Events;
use crate::paths::Paths;
use crate::service::Service;
use crate::tmux::filter::Tracked;
use crate::tmux::hub::{Ended, Hub, Notice, Start};
use crate::tmux::server::{NewSession, Tmux};
use crate::upkeep::Target;
use crate::usage::{SESSION_VARIABLE, SessionLink, forget_link, linked_conversation};
use crate::util::{expand_home, now_ms, random_hex, read_json, uuid, write_json};
use crate::{git, github, images, launch, needs, process, team, tools};

const PREFIX: &str = "r-";
const DEFAULT_SIZE: (u16, u16) = (120, 32);
/// Temps laissé à un outil pour se fermer.
const LEAVING: Duration = Duration::from_secs(5);

/// Où en est la conversation d'une session.
#[derive(Debug, Clone)]
pub struct Seat {
    pub running: bool,
    pub config_dir: Option<PathBuf>,
    pub conversation_id: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct Record {
    id: String,
    name: String,
    /// Nom choisi par l'utilisateur : le titre annoncé par l'outil ne le remplace pas.
    #[serde(default)]
    named: bool,
    kind: SessionKind,
    /// Outil du catalogue, pour le genre `assistant`.
    #[serde(default)]
    assistant: Option<String>,
    cwd: PathBuf,
    /// Même dossier dans le dépôt principal, si `cwd` est dans une copie de travail. Noté à
    /// l'ouverture : la copie peut disparaître avant la session.
    #[serde(default)]
    project: Option<PathBuf>,
    /// Session qui dirige celle-ci.
    #[serde(default)]
    lead: Option<String>,
    /// Cette session dirige une équipe.
    #[serde(default)]
    team: bool,
    /// Celle qui la dirige attend d'apprendre qu'elle a fini.
    #[serde(default)]
    owes: bool,
    account_id: Option<String>,
    /// Dossier du compte, gardé pour rouvrir la session même si le compte a été oublié.
    config_dir: Option<PathBuf>,
    conversation_id: Option<String>,
    created_at_ms: i64,
    /// Dernière réouverture. Rien de ce que l'outil faisait tourner avant n'y a survécu.
    #[serde(default)]
    reopened_at_ms: i64,
    cols: u16,
    rows: u16,
    #[serde(default)]
    tracked: Tracked,
    /// Lancée avec nos hooks : questions et autorisations passent par le chat.
    #[serde(default)]
    hooks: bool,
    /// L'outil a annoncé son démarrage.
    #[serde(default)]
    started: bool,
    /// L'outil a rendu le terminal au shell : sa conversation se lit, mais ne reçoit plus rien.
    #[serde(default)]
    quit: bool,
}

#[derive(Debug, Default, Serialize, Deserialize)]
struct Saved {
    /// Serveur tmux dans lequel ces sessions vivaient.
    server: Option<String>,
    sessions: Vec<Record>,
}

#[derive(Debug)]
struct Entry {
    record: Record,
    /// Absent pour une session interrompue.
    hub: Option<Arc<Hub>>,
    /// Une demande attend une réponse.
    waiting: bool,
    /// L'outil travaille, d'après lui-même.
    working: Option<bool>,
    /// La dernière demande a été refusée : limite du compte atteinte.
    limited: bool,
    /// Sous-agents montrés sous la session.
    agents: Vec<SessionAgent>,
    /// Demandes à la suite, et ce qui les retient.
    queue: (u32, Option<QueueHold>),
    /// Processus de départ du terminal, le même tant que la session vit.
    root: Option<u32>,
}

impl Entry {
    fn new(record: Record, hub: Option<Arc<Hub>>) -> Self {
        Self {
            record,
            hub,
            waiting: false,
            working: None,
            limited: false,
            agents: Vec::new(),
            queue: (0, None),
            root: None,
        }
    }
}

/// Un outil en marche, le temps de regarder où il en est.
struct Running {
    id: String,
    kind: SessionKind,
    config_dir: Option<PathBuf>,
    quit: bool,
    root: Option<u32>,
}

impl Running {
    /// Conversation affichée (`None` : rien de nouveau) et outil parti ou non.
    fn look(self, state_dir: &Path) -> (String, Option<Option<String>>, bool) {
        let left = self.root.and_then(process::tool_left).unwrap_or(self.quit);
        if self.kind == SessionKind::Assistant {
            return (self.id, None, left);
        }
        if self.kind == SessionKind::Claude {
            let conversation = linked_conversation(state_dir, &self.id);
            return (self.id, conversation.map(Some), left);
        }
        let dir = self.config_dir.as_deref();
        match bridge::linked(state_dir, &self.id) {
            Some(Linked::Open(conversation)) => (self.id, Some(Some(conversation)), left),
            // Sans journal, la conversation n'avait aucun message : rien à montrer.
            Some(Linked::Closed(last)) => {
                let kept = last.filter(|last| dir.is_some_and(|dir| bridge::resumable(dir, last)));
                (self.id, Some(kept), true)
            }
            // Sans relais, il reste les fichiers ouverts.
            None => {
                let open = self.root.zip(dir).and_then(|(root, dir)| {
                    process::codex_conversation(root, &dir.join("sessions"))
                });
                (self.id, open.map(Some), left)
            }
        }
    }
}

/// Ce que le chat a besoin de savoir d'une session.
#[derive(Debug, Clone)]
pub struct Watched {
    pub kind: SessionKind,
    pub cwd: PathBuf,
    pub config_dir: Option<PathBuf>,
    pub conversation_id: Option<String>,
    pub hooks: bool,
    pub started: bool,
    pub quit: bool,
    pub reopened_at_ms: i64,
    pub hub: Option<Arc<Hub>>,
}

#[derive(Debug, Default)]
struct State {
    server: Option<String>,
    entries: BTreeMap<String, Entry>,
}

#[derive(Debug)]
pub struct Sessions {
    paths: Paths,
    tmux: Option<Tmux>,
    service: Service,
    state: Mutex<State>,
    /// Un seul démarrage du serveur tmux à la fois.
    starting: tokio::sync::Mutex<()>,
    /// Une session vient d'être arrêtée par la limite de son compte.
    pub limit_reached: tokio::sync::Notify,
    notices: mpsc::UnboundedSender<(String, Notice)>,
    events: Events,
}

impl Sessions {
    /// Retrouve les sessions encore vivantes et marque les autres.
    pub async fn start(
        paths: Paths,
        tmux: Option<Tmux>,
        service: Service,
        events: Events,
    ) -> std::io::Result<Arc<Self>> {
        let saved: Saved = read_json(&paths.state().join("sessions.json"))?.unwrap_or_default();
        let (notices, inbox) = mpsc::unbounded_channel();
        let sessions = Arc::new(Self {
            paths,
            tmux,
            service,
            state: Mutex::default(),
            starting: tokio::sync::Mutex::default(),
            limit_reached: tokio::sync::Notify::new(),
            notices,
            events,
        });
        sessions.restore(saved).await;
        tokio::spawn(Self::follow(Arc::downgrade(&sessions), inbox));
        tokio::spawn(Self::maintain(Arc::downgrade(&sessions)));
        Ok(sessions)
    }

    async fn restore(&self, saved: Saved) {
        let Some(tmux) = &self.tmux else {
            self.lock().entries.extend(saved.sessions.into_iter().map(interrupted));
            return;
        };
        let server = tmux.identity().await;
        let mut live = tmux.sessions().await.unwrap_or_default();
        live.retain(|session| session.name.starts_with(PREFIX));
        let same_server = server.is_some() && server == saved.server;
        let mut state = self.lock();
        for mut record in saved.sessions {
            // Session d'un agent qui ne le notait pas encore.
            record.project = record.project.or_else(|| git::in_main_worktree(&record.cwd));
            if let Some(index) = live.iter().position(|session| session.name == record.id) {
                let found = live.swap_remove(index);
                (record.cols, record.rows) = (found.cols, found.rows);
                let hub = self.connect(tmux, &record);
                state.entries.insert(record.id.clone(), Entry::new(record, hub));
            } else if !same_server {
                let (id, entry) = interrupted(record);
                state.entries.insert(id, entry);
            }
            // Même serveur mais session absente : elle s'est terminée pendant l'arrêt de l'agent.
        }
        // Le fichier d'état a pu être perdu : une session vivante n'est jamais abandonnée.
        for found in live {
            let record = Record {
                name: found.name.clone(),
                named: false,
                id: found.name,
                kind: SessionKind::Shell,
                assistant: None,
                cwd: self.paths.home.clone(),
                project: None,
                lead: None,
                team: false,
                owes: false,
                account_id: None,
                config_dir: None,
                conversation_id: None,
                created_at_ms: now_ms(),
                reopened_at_ms: 0,
                cols: found.cols,
                rows: found.rows,
                tracked: Tracked::default(),
                hooks: false,
                started: false,
                quit: false,
            };
            let hub = self.connect(tmux, &record);
            state.entries.insert(record.id.clone(), Entry::new(record, hub));
        }
        state.server = server;
        self.save(&state);
    }

    fn connect(&self, tmux: &Tmux, record: &Record) -> Option<Arc<Hub>> {
        let start = Start {
            name: record.id.clone(),
            epoch: random_hex(8).ok()?,
            cols: record.cols,
            rows: record.rows,
            tracked: record.tracked.clone(),
        };
        Some(Hub::start(tmux.clone(), start, self.notices.clone()))
    }

    async fn follow(
        sessions: std::sync::Weak<Self>,
        mut inbox: mpsc::UnboundedReceiver<(String, Notice)>,
    ) {
        while let Some((id, notice)) = inbox.recv().await {
            let Some(sessions) = sessions.upgrade() else { return };
            let mut state = sessions.lock();
            let Some(entry) = state.entries.get_mut(&id) else { continue };
            // Une session rouverte porte le même nom : l'avis de l'ancien terminal ne la concerne pas.
            let current = entry.hub.as_ref().is_some_and(|hub| hub.ended().is_some());
            match notice {
                Notice::Ended(_) if !current => continue,
                Notice::Ended(Ended::Closed) => {
                    state.entries.remove(&id);
                    forget_link(&sessions.paths.state(), &id);
                    bridge::forget(&sessions.paths.state(), &id);
                    images::forget(&sessions.paths, &id);
                }
                Notice::Ended(Ended::Interrupted) => entry.hub = None,
                Notice::Resized => {
                    if let Some(hub) = &entry.hub {
                        (entry.record.cols, entry.record.rows) = hub.size();
                    }
                }
                Notice::Program => {}
            }
            if notice != Notice::Program {
                sessions.save(&state);
            }
            drop(state);
            sessions.events.changed(Topic::Sessions, Some(id));
        }
    }

    /// Enregistre régulièrement ce qui change souvent, et suit les conversations.
    async fn maintain(sessions: std::sync::Weak<Self>) {
        for beat in 1_u32.. {
            // Le chat attend la conversation d'un Codex qui vient de démarrer.
            tokio::time::sleep(Duration::from_secs(1)).await;
            let Some(sessions) = sessions.upgrade() else { return };
            sessions.refresh_conversations().await;
            if beat.is_multiple_of(5) {
                sessions.checkpoint();
            }
        }
    }

    fn lock(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn save(&self, state: &State) {
        let saved = Saved {
            server: state.server.clone(),
            sessions: state.entries.values().map(|entry| entry.record.clone()).collect(),
        };
        if let Err(error) = write_json(&self.paths.state().join("sessions.json"), &saved) {
            tracing::error!(%error, "sessions not saved");
        }
    }

    /// Enregistre l'état des terminaux s'il a changé. Appelé aussi à l'arrêt de l'agent.
    pub fn checkpoint(&self) {
        let mut state = self.lock();
        let mut changed = false;
        for entry in state.entries.values_mut() {
            if let Some(tracked) = entry.hub.as_ref().map(|hub| hub.tracked())
                && tracked != entry.record.tracked
            {
                entry.record.tracked = tracked;
                changed = true;
            }
        }
        if changed {
            self.save(&state);
        }
    }

    /// Sessions d'outil en marche, avec le processus de départ de leur terminal s'il est connu.
    fn tools(&self) -> Vec<Running> {
        let state = self.lock();
        let running = state.entries.values().filter(|entry| entry.hub.is_some());
        running
            .filter(|entry| entry.record.kind != SessionKind::Shell)
            .map(|Entry { record, root, .. }| Running {
                id: record.id.clone(),
                kind: record.kind,
                config_dir: record.config_dir.clone(),
                quit: record.quit,
                root: *root,
            })
            .collect()
    }

    async fn find_roots(&self) {
        let Some(tmux) = &self.tmux else { return };
        let processes = tmux.processes().await;
        let mut state = self.lock();
        for (name, pid) in processes {
            if let Some(entry) = state.entries.get_mut(&name) {
                entry.root = Some(pid);
            }
        }
    }

    async fn root(&self, id: &str) -> Option<u32> {
        let known = || {
            let root = self.lock().entries.get(id)?.root?;
            Path::new(&format!("/proc/{root}")).exists().then_some(root)
        };
        if let Some(root) = known() {
            return Some(root);
        }
        self.find_roots().await;
        known()
    }

    /// Vrai si l'outil tient encore ce terminal. Dans le doute, non : ce qu'on y saisirait serait
    /// exécuté par le shell.
    pub async fn holds_terminal(&self, id: &str) -> bool {
        self.root(id).await.and_then(process::tool_left) == Some(false)
    }

    async fn refresh_conversations(&self) {
        let mut tools = self.tools();
        if tools.iter().any(|tool| tool.root.is_none()) {
            self.find_roots().await;
            tools = self.tools();
        }
        if tools.is_empty() {
            return;
        }
        let state_dir = self.paths.state();
        let search = tokio::task::spawn_blocking(move || {
            tools.into_iter().map(|tool| tool.look(&state_dir)).collect::<Vec<_>>()
        });
        for (id, conversation, quit) in search.await.unwrap_or_default() {
            let mut state = self.lock();
            let Some(entry) = state.entries.get_mut(&id) else { continue };
            let conversation = conversation.unwrap_or_else(|| entry.record.conversation_id.clone());
            if entry.record.conversation_id == conversation && entry.record.quit == quit {
                continue;
            }
            entry.record.conversation_id = conversation;
            entry.record.quit = quit;
            entry.waiting &= !quit;
            self.save(&state);
            drop(state);
            self.events.changed(Topic::Sessions, Some(id.clone()));
            // Le fil change d'état sans que la conversation ait bougé.
            self.events.changed(Topic::Chat, Some(id));
        }
    }

    pub fn list(&self) -> Vec<Session> {
        let state = self.lock();
        let mut sessions: Vec<Session> = state.entries.values().map(describe).collect();
        sessions.sort_by(|left, right| {
            left.created_at_ms.cmp(&right.created_at_ms).then_with(|| left.id.cmp(&right.id))
        });
        sessions
    }

    pub fn get(&self, id: &str) -> ApiResult<Session> {
        self.lock().entries.get(id).map(describe).ok_or_else(unknown)
    }

    pub fn watched(&self, id: &str) -> Option<Watched> {
        let state = self.lock();
        let Entry { record, hub, .. } = state.entries.get(id)?;
        Some(Watched {
            kind: record.kind,
            cwd: record.cwd.clone(),
            config_dir: record.config_dir.clone(),
            conversation_id: record.conversation_id.clone(),
            hooks: record.hooks,
            started: record.started,
            quit: record.quit,
            reopened_at_ms: record.reopened_at_ms,
            hub: hub.clone(),
        })
    }

    pub fn mark_started(&self, id: &str) {
        let mut state = self.lock();
        if let Some(entry) = state.entries.get_mut(id)
            && !entry.record.started
        {
            entry.record.started = true;
            self.save(&state);
        }
    }

    pub fn set_waiting(&self, id: &str, waiting: bool) {
        let mut state = self.lock();
        let Some(entry) = state.entries.get_mut(id).filter(|entry| entry.waiting != waiting) else {
            return;
        };
        entry.waiting = waiting;
        drop(state);
        self.events.changed(Topic::Sessions, Some(id.to_owned()));
    }

    pub fn set_queue(&self, id: &str, count: u32, hold: Option<QueueHold>) {
        let mut state = self.lock();
        let changed = |entry: &&mut Entry| entry.queue != (count, hold);
        let Some(entry) = state.entries.get_mut(id).filter(changed) else { return };
        entry.queue = (count, hold);
        drop(state);
        self.events.changed(Topic::Sessions, Some(id.to_owned()));
    }

    /// Ce que l'outil fait en ce moment, sous-agents compris.
    pub fn set_work(
        &self,
        id: &str,
        working: Option<bool>,
        limited: bool,
        agents: Vec<SessionAgent>,
    ) {
        let mut state = self.lock();
        let changed = |entry: &&mut Entry| {
            entry.working != working || entry.limited != limited || entry.agents != agents
        };
        let Some(entry) = state.entries.get_mut(id).filter(changed) else { return };
        let reached = limited && !entry.limited;
        (entry.working, entry.limited, entry.agents) = (working, limited, agents);
        drop(state);
        if reached {
            self.limit_reached.notify_one();
        }
        self.events.changed(Topic::Sessions, Some(id.to_owned()));
    }

    /// Vrai si une session, même interrompue, est ouverte dans ce dossier.
    pub fn inside(&self, folder: &Path) -> bool {
        self.lock().entries.values().any(|entry| entry.record.cwd.starts_with(folder))
    }

    /// Celle qui dirige `id` attend, ou n'attend plus, d'apprendre qu'elle a fini.
    pub fn set_owes(&self, id: &str, owes: bool) {
        let mut state = self.lock();
        let Some(entry) = state.entries.get_mut(id).filter(|entry| entry.record.owes != owes)
        else {
            return;
        };
        entry.record.owes = owes;
        self.save(&state);
    }

    /// Sessions d'une équipe dont on attend la fin. Vrai : leur outil a quitté le terminal.
    pub fn owing(&self) -> Vec<(Session, bool)> {
        let state = self.lock();
        let owing = state.entries.values().filter(|entry| entry.record.owes);
        owing.map(|entry| (describe(entry), entry.record.quit)).collect()
    }

    pub fn hub(&self, id: &str) -> ApiResult<Arc<Hub>> {
        let state = self.lock();
        let entry = state.entries.get(id).ok_or_else(unknown)?;
        entry.hub.clone().ok_or_else(|| {
            ApiError::conflict("session_interrupted", "the session must be reopened first")
        })
    }

    /// Terminaux dont la conversation est connue, pour leur attribuer une consommation.
    pub fn links(&self) -> Vec<SessionLink> {
        let state = self.lock();
        let link = |entry: &Entry| {
            Some(SessionLink {
                session_id: entry.record.id.clone(),
                conversation_id: entry.record.conversation_id.clone()?,
                account_id: entry.record.account_id.clone()?,
            })
        };
        state.entries.values().filter_map(link).collect()
    }

    /// « Claude Code », puis « Claude Code 2 » dans le même projet, copies comprises.
    fn free_name(&self, base: &str, folder: &Path) -> String {
        let state = self.lock();
        let taken = |name: &str| {
            let mut records = state.entries.values().map(|entry| &entry.record);
            records.any(|record| {
                record.project.as_ref().unwrap_or(&record.cwd) == folder && record.name == name
            })
        };
        let numbered = (2..).map(|number| format!("{base} {number}"));
        let mut names = std::iter::once(base.to_owned()).chain(numbered);
        names.find(|name| !taken(name)).unwrap_or_else(|| base.to_owned())
    }

    pub async fn create(
        &self,
        request: &CreateSession,
        account: Option<AccountRef>,
        lead: Option<String>,
    ) -> ApiResult<Session> {
        if request.team && !matches!(request.kind, SessionKind::Claude | SessionKind::Codex) {
            return Err(ApiError::invalid("team_unavailable", "this tool cannot lead a team"));
        }
        let cwd = self.folder(request.cwd.as_deref())?;
        let project = git::in_main_worktree(&cwd);
        let assistant = match (request.kind, request.assistant.as_deref()) {
            (SessionKind::Assistant, id) => Some(catalogued(id)?.id.clone()),
            _ => None,
        };
        let known = known_name(request.kind, assistant.as_deref());
        let name = request.name.as_deref().map(clean_name).filter(|name| !name.is_empty());
        let conversation = match request.kind {
            SessionKind::Claude => Some(uuid().map_err(random_failed)?),
            _ => None,
        };
        let id = format!("{PREFIX}{}", random_hex(4).map_err(random_failed)?);
        let record = Record {
            id,
            named: name.is_some(),
            name: name.unwrap_or_else(|| self.free_name(known, project.as_ref().unwrap_or(&cwd))),
            kind: request.kind,
            assistant,
            cwd,
            project,
            lead,
            team: request.team,
            owes: false,
            account_id: account.as_ref().map(|account| account.id.clone()),
            config_dir: account.as_ref().map(|account| account.config_dir.clone()),
            conversation_id: conversation,
            created_at_ms: now_ms(),
            reopened_at_ms: 0,
            cols: request.cols.unwrap_or(DEFAULT_SIZE.0).clamp(2, 1000),
            rows: request.rows.unwrap_or(DEFAULT_SIZE.1).clamp(1, 500),
            tracked: Tracked::default(),
            hooks: request.kind == SessionKind::Claude,
            started: false,
            quit: false,
        };
        let command = self.command(&record, false)?;
        self.open(record, account.as_ref(), &command).await
    }

    /// Nouvelle session qui reprend une conversation passée, dans son dossier et avec son compte.
    /// L'identifiant doit venir des journaux, jamais tel quel d'un client.
    pub async fn resume(
        &self,
        kind: SessionKind,
        account: AccountRef,
        conversation: String,
        cwd: PathBuf,
    ) -> ApiResult<Session> {
        let project = git::in_main_worktree(&cwd);
        let record = Record {
            id: format!("{PREFIX}{}", random_hex(4).map_err(random_failed)?),
            named: false,
            name: self.free_name(known_name(kind, None), project.as_ref().unwrap_or(&cwd)),
            kind,
            assistant: None,
            cwd,
            project,
            lead: None,
            team: false,
            owes: false,
            account_id: Some(account.id.clone()),
            config_dir: Some(account.config_dir.clone()),
            conversation_id: Some(conversation),
            created_at_ms: now_ms(),
            reopened_at_ms: now_ms(),
            cols: DEFAULT_SIZE.0,
            rows: DEFAULT_SIZE.1,
            tracked: Tracked::default(),
            hooks: kind == SessionKind::Claude,
            started: false,
            quit: false,
        };
        let command = self.command(&record, true)?;
        self.open(record, Some(&account), &command).await
    }

    /// Session ouverte sur une conversation, et si son outil y est encore.
    pub fn on_conversation(
        &self,
        kind: SessionKind,
        conversation: &str,
    ) -> Option<(Session, bool)> {
        let state = self.lock();
        let on = |entry: &&Entry| {
            entry.record.kind == kind
                && entry.record.conversation_id.as_deref() == Some(conversation)
        };
        let alive = |entry: &Entry| (describe(entry), entry.hub.is_some() && !entry.record.quit);
        // Celle où l'outil tourne passe devant une session interrompue.
        let entries = state.entries.values().filter(on).map(alive);
        entries.max_by_key(|(session, alive)| (*alive, session.created_at_ms))
    }

    /// Terminal ouvert sur la commande de connexion d'un compte.
    pub async fn login(&self, account: &AccountRef) -> ApiResult<Session> {
        let program = self.program(account.tool)?;
        let args: &[&str] = match account.tool {
            ToolId::Claude => &["auth", "login"],
            ToolId::Codex => &["login", "--device-auth"],
        };
        let args: Vec<String> = args.iter().map(|arg| (*arg).to_owned()).collect();
        self.start_program(tools::name(account.tool), Some(account), &program, &args).await
    }

    /// Terminal ouvert sur la connexion à GitHub.
    pub async fn github_login(&self, gh: &Path) -> ApiResult<Session> {
        self.start_program("GitHub", None, gh, &github::login_args()).await
    }

    /// Terminal ouvert sur une commande écrite par Relay, montrée avant d'être lancée.
    pub async fn run(&self, command: &str) -> ApiResult<Session> {
        self.run_shell(&needs::arguments(command)).await
    }

    /// Terminal ouvert sur `/bin/sh`, avec ces arguments.
    pub async fn run_shell(&self, arguments: &[String]) -> ApiResult<Session> {
        let name = known_name(SessionKind::Shell, None);
        self.start_program(name, None, Path::new("/bin/sh"), arguments).await
    }

    async fn start_program(
        &self,
        name: &str,
        account: Option<&AccountRef>,
        program: &Path,
        args: &[String],
    ) -> ApiResult<Session> {
        let record = Record {
            id: format!("{PREFIX}{}", random_hex(4).map_err(random_failed)?),
            name: name.to_owned(),
            named: false,
            // Simple terminal : il n'y a pas de conversation à rouvrir.
            kind: SessionKind::Shell,
            assistant: None,
            cwd: self.paths.home.clone(),
            project: None,
            lead: None,
            team: false,
            owes: false,
            account_id: account.map(|account| account.id.clone()),
            config_dir: account.map(|account| account.config_dir.clone()),
            conversation_id: None,
            created_at_ms: now_ms(),
            reopened_at_ms: 0,
            cols: DEFAULT_SIZE.0,
            rows: DEFAULT_SIZE.1,
            tracked: Tracked::default(),
            hooks: false,
            started: false,
            quit: false,
        };
        let command = launch::program(&launch::login_shell(), program, args);
        self.open(record, account, &command).await
    }

    /// Compte et conversation d'une session prête à changer de compte : son outil attend.
    pub fn seat(&self, id: &str) -> ApiResult<Seat> {
        let state = self.lock();
        let entry = state.entries.get(id).ok_or_else(unknown)?;
        if entry.hub.is_some() && (entry.waiting || entry.working == Some(true)) {
            return Err(ApiError::conflict("session_busy", "the tool is still working"));
        }
        let record = &entry.record;
        Ok(Seat {
            running: entry.hub.is_some(),
            config_dir: record.config_dir.clone(),
            conversation_id: record.conversation_id.clone(),
        })
    }

    /// Ferme l'outil et attend qu'il soit parti : il ne doit plus rien écrire.
    pub async fn leave(&self, id: &str) -> ApiResult<()> {
        let root = self.root(id).await;
        // L'outil est parti, et autre chose tourne dans le shell qu'il a laissé.
        if root
            .is_some_and(|root| process::tool_left(root) == Some(true) && !process::is_alone(root))
        {
            return Err(ApiError::conflict("session_running", "the session is still running"));
        }
        let programs = root.map(process::attached).unwrap_or_default();
        self.pause(id).await?;
        let gone = async {
            while programs.iter().any(|pid| Path::new(&format!("/proc/{pid}")).exists()) {
                tokio::time::sleep(Duration::from_millis(50)).await;
            }
        };
        let _ = tokio::time::timeout(LEAVING, gone).await;
        Ok(())
    }

    /// Rouvre une session, avec le compte donné : le sien, ou celui où sa conversation est passée.
    pub async fn reopen(&self, id: &str, account: Option<AccountRef>) -> ApiResult<Session> {
        let (mut record, running) = {
            let state = self.lock();
            let entry = state.entries.get(id).ok_or_else(unknown)?;
            (entry.record.clone(), entry.hub.is_some())
        };
        if !record.cwd.is_dir() {
            return Err(ApiError::conflict(
                "folder_missing",
                "the session folder no longer exists",
            ));
        }
        if running {
            self.leave_shell(id).await?;
        }
        if let Some(account) = &account {
            record.account_id = Some(account.id.clone());
            record.config_dir = Some(account.config_dir.clone());
        }
        record.tracked = Tracked::default();
        record.quit = false;
        record.reopened_at_ms = now_ms();
        (record.hooks, record.started) = (record.kind == SessionKind::Claude, false);
        if record.kind == SessionKind::Codex {
            bridge::forget(&self.paths.state(), &record.id);
            // Une conversation sans message n'a pas de journal : une nouvelle la remplace.
            let dir = record.config_dir.as_ref();
            record.conversation_id = record
                .conversation_id
                .filter(|id| dir.is_some_and(|dir| bridge::resumable(dir, id)));
        }
        let command = self.command(&record, true)?;
        self.open(record, account.as_ref(), &command).await
    }

    /// Ferme le shell resté après un outil terminé, s'il ne fait rien.
    async fn leave_shell(&self, id: &str) -> ApiResult<()> {
        let running = || ApiError::conflict("session_running", "the session is still running");
        let root = self.root(id).await.ok_or_else(running)?;
        if process::tool_left(root) != Some(true) || !process::is_alone(root) {
            return Err(running());
        }
        self.pause(id).await
    }

    fn program(&self, tool: ToolId) -> ApiResult<PathBuf> {
        let found = tools::find(tool, &self.paths.home);
        found.map(|found| found.path).ok_or_else(|| missing(tools::name(tool)))
    }

    fn command(&self, record: &Record, reopening: bool) -> ApiResult<Vec<String>> {
        let shell = launch::login_shell();
        let conversation = record.conversation_id.clone();
        match record.kind {
            SessionKind::Shell => Ok(launch::shell(&shell)),
            SessionKind::Claude => {
                let program = self.program(ToolId::Claude)?;
                let mut args = Vec::new();
                if record.team {
                    let tools = team::server(&self.paths, &record.id).for_claude();
                    // `--mcp-config` prend tout ce qui le suit jusqu'à l'option suivante.
                    args.extend(["--mcp-config".to_owned(), tools]);
                }
                args.extend(["--settings".to_owned(), self.claude_settings(record.team)]);
                if let Some(id) = conversation {
                    // Une conversation sans message n'a pas de journal, et ne peut pas être reprise.
                    let resumable = reopening
                        && record
                            .config_dir
                            .as_ref()
                            .is_some_and(|dir| transcript(dir, &id).is_some());
                    args.extend([
                        if resumable { "--resume" } else { "--session-id" }.to_owned(),
                        id,
                    ]);
                }
                Ok(launch::tool(&shell, &self.paths.binary(), &program, &args))
            }
            SessionKind::Codex => {
                let program = self.program(ToolId::Codex)?;
                let mut args = Vec::new();
                if record.team {
                    args.extend(team::server(&self.paths, &record.id).for_codex());
                }
                if let Some(id) = conversation.filter(|_| reopening) {
                    args.extend(["resume".to_owned(), id]);
                }
                Ok(self.codex_command(&shell, &record.id, &program, args))
            }
            SessionKind::Assistant => {
                let entry = catalogued(record.assistant.as_deref())?;
                let found = entry.find(&self.paths.home).ok_or_else(|| missing(&entry.name))?;
                Ok(launch::program(&shell, &found.path, &[]))
            }
        }
    }

    /// Codex derrière le relais qui note sa conversation ; seul si l'agent n'est pas installé.
    fn codex_command(
        &self,
        shell: &Path,
        session: &str,
        program: &Path,
        args: Vec<String>,
    ) -> Vec<String> {
        let binary = self.paths.binary();
        if !binary.is_file() {
            return launch::tool(shell, &binary, program, &args);
        }
        let text = |path: &Path| path.to_string_lossy().into_owned();
        let state = text(&self.paths.state());
        let mut bridged: Vec<String> =
            [bridge::COMMAND, "--state", &state, "--session", session].map(str::to_owned).into();
        bridged.extend(["--".to_owned(), text(program)]);
        bridged.extend(args);
        launch::tool(shell, &binary, &binary, &bridged)
    }

    /// Ligne d'état et hooks ajoutés pour cette seule session, sans toucher aux réglages de
    /// l'utilisateur : ses propres hooks continuent de s'exécuter.
    fn claude_settings(&self, team: bool) -> String {
        let binary = self.paths.binary().to_string_lossy().replace('\'', r"'\''");
        let statusline = format!("'{binary}' statusline");
        // Un hook qui échoue avec le code 2 bloque l'outil : un agent d'une autre version ne doit
        // jamais pouvoir le faire.
        let command = format!("'{binary}' hook 2>/dev/null || true");
        let hook = |timeout: u32| {
            serde_json::json!([{ "hooks": [
                { "type": "command", "command": command, "timeout": timeout }
            ] }])
        };
        let quick = ["SessionStart", "UserPromptSubmit", "MessageDisplay", "Stop", "StopFailure"];
        let mut hooks: serde_json::Map<String, serde_json::Value> =
            quick.map(|event| (event.to_owned(), hook(5))).into_iter().collect();
        // Une demande peut attendre toute une nuit.
        hooks.insert(crate::chat::hook::PERMISSION.to_owned(), hook(86_400));
        let mut settings = serde_json::json!({
            "statusLine": { "type": "command", "command": statusline },
            "hooks": hooks,
        });
        if team {
            // S'ajoute aux autorisations de l'utilisateur, et ne couvre que les outils d'équipe.
            settings["permissions"] = serde_json::json!({ "allow": [team::PERMISSION] });
        }
        settings.to_string()
    }

    pub fn folder(&self, requested: Option<&str>) -> ApiResult<PathBuf> {
        let path = requested
            .map_or_else(|| self.paths.home.clone(), |path| expand_home(path, &self.paths.home));
        let path = path.canonicalize().ok().filter(|path| path.is_dir());
        path.ok_or_else(|| ApiError::invalid("folder_not_found", "the folder does not exist"))
    }

    async fn open(
        &self,
        record: Record,
        account: Option<&AccountRef>,
        command: &[String],
    ) -> ApiResult<Session> {
        let tmux = self.server().await?;
        let mut env = vec![(SESSION_VARIABLE.to_owned(), record.id.clone())];
        env.extend(account.and_then(AccountRef::environment));
        if std::env::var_os("LANG").is_none() && std::env::var_os("LC_ALL").is_none() {
            env.push(("LANG".to_owned(), "C.UTF-8".to_owned()));
        }
        let session = NewSession {
            name: &record.id,
            cwd: &record.cwd,
            cols: record.cols,
            rows: record.rows,
            env: &env,
            command,
        };
        tmux.create(&session)
            .await
            .map_err(|error| ApiError::internal("tmux refused the session", error))?;
        let hub = self.connect(tmux, &record);
        let id = record.id.clone();
        let entry = Entry::new(record, hub);
        let session = describe(&entry);
        let hub = entry.hub.clone();
        let mut state = self.lock();
        state.entries.insert(id.clone(), entry);
        self.save(&state);
        drop(state);
        // Un programme très bref a pu finir avant cet enregistrement : son avis est renvoyé.
        if let Some(ended) = hub.and_then(|hub| hub.ended()) {
            let _ = self.notices.send((id.clone(), Notice::Ended(ended)));
        }
        self.events.changed(Topic::Sessions, Some(id));
        Ok(session)
    }

    /// Serveur tmux prêt à l'emploi, démarré au besoin.
    async fn server(&self) -> ApiResult<&Tmux> {
        let tmux = self.tmux.as_ref().ok_or_else(|| {
            ApiError::conflict("tmux_missing", "tmux 3.2 or newer is required on this server")
        })?;
        let _guard = self.starting.lock().await;
        let mut identity = tmux.identity().await;
        let mut problem = "no answer".to_owned();
        if identity.is_none() {
            let failed = |error: std::io::Error| ApiError::internal("tmux did not start", error);
            tmux.write_config().map_err(failed)?;
            let mut leaving = None;
            for attempt in 0..50 {
                // Un serveur qui finit de s'arrêter peut recevoir la demande, puis disparaître avec
                // elle : elle est répétée chaque seconde.
                if attempt % 10 == 0 {
                    let stuck = tmux.stuck().await;
                    if let Some(pid) = stuck.filter(|_| stuck == leaving) {
                        tracing::warn!(pid, "tmux never finished stopping, it is killed");
                        crate::service::kill(pid);
                    }
                    leaving = stuck;
                    if let Err(error) = self.service.start_tmux(tmux).await {
                        problem = error;
                    }
                }
                identity = tmux.identity().await;
                if identity.is_some() {
                    break;
                }
                tokio::time::sleep(Duration::from_millis(100)).await;
            }
        }
        if identity.is_none() {
            return Err(ApiError::internal("tmux did not start", problem));
        }
        self.lock().server = identity;
        Ok(tmux)
    }

    pub fn rename(&self, id: &str, name: &str) -> ApiResult<Session> {
        let name = clean_name(name);
        if name.is_empty() {
            return Err(ApiError::invalid("invalid_name", "name is empty"));
        }
        let mut state = self.lock();
        let entry = state.entries.get_mut(id).ok_or_else(unknown)?;
        entry.record.name = name;
        entry.record.named = true;
        let session = describe(entry);
        self.save(&state);
        drop(state);
        self.events.changed(Topic::Sessions, Some(id.to_owned()));
        Ok(session)
    }

    pub async fn close(&self, id: &str) -> ApiResult<()> {
        let running = self.lock().entries.get(id).ok_or_else(unknown)?.hub.is_some();
        if let Some(tmux) = self.tmux.as_ref().filter(|_| running)
            && let Err(error) = tmux.kill(id).await
            && !tmux.lacks(id).await
        {
            return Err(ApiError::internal("the session could not be closed", error));
        }
        let mut state = self.lock();
        state.entries.remove(id);
        self.save(&state);
        drop(state);
        forget_link(&self.paths.state(), id);
        bridge::forget(&self.paths.state(), id);
        images::forget(&self.paths, id);
        self.events.changed(Topic::Sessions, Some(id.to_owned()));
        Ok(())
    }

    /// Sessions dont l'outil tourne encore.
    pub fn using(&self, target: Target) -> Vec<String> {
        let state = self.lock();
        let using = state.entries.values().filter(|entry| {
            let record = &entry.record;
            entry.hub.is_some()
                && target.runs(record.kind, record.assistant.as_deref())
                && !entry.root.and_then(process::tool_left).unwrap_or(record.quit)
        });
        using.map(|entry| entry.record.id.clone()).collect()
    }

    /// Arrête le terminal d'une session, qui reste dans la liste et peut être rouverte.
    pub async fn pause(&self, id: &str) -> ApiResult<()> {
        let tmux = self.tmux.as_ref().ok_or_else(unknown)?;
        // Retiré avant : la fin de ce terminal ne doit pas effacer la session.
        let hub = self.lock().entries.get_mut(id).ok_or_else(unknown)?.hub.take();
        if let Err(error) = tmux.kill(id).await
            && !tmux.lacks(id).await
        {
            if let Some(entry) = self.lock().entries.get_mut(id) {
                entry.hub = hub;
            }
            return Err(ApiError::internal("the session could not be closed", error));
        }
        self.events.changed(Topic::Sessions, Some(id.to_owned()));
        Ok(())
    }

    /// Terminal ouvert sur la connexion d'un serveur MCP. La CLI affiche une adresse, puis attend
    /// celle où le navigateur a été renvoyé : aucun port du serveur n'a besoin d'être ouvert.
    pub async fn mcp_login(&self, account: &AccountRef, name: &str) -> ApiResult<Session> {
        let program = self.program(account.tool)?;
        let args = ["mcp", "login", "--no-browser", "--", name].map(str::to_owned);
        self.start_program(tools::name(account.tool), Some(account), &program, &args).await
    }

    /// Terminaux en marche, pour vérifier qu'une mise à jour n'en a perdu aucun.
    pub fn running(&self) -> Vec<String> {
        let state = self.lock();
        let running = state.entries.iter().filter(|(_, entry)| entry.hub.is_some());
        running.map(|(id, _)| id.clone()).collect()
    }

    pub fn tmux(&self) -> Option<&Tmux> {
        self.tmux.as_ref()
    }
}

fn interrupted(record: Record) -> (String, Entry) {
    (record.id.clone(), Entry::new(record, None))
}

fn unknown() -> ApiError {
    ApiError::not_found("session_not_found", "unknown session")
}

fn random_failed(error: std::io::Error) -> ApiError {
    ApiError::internal("no random numbers available", error)
}

fn missing(name: &str) -> ApiError {
    ApiError::conflict("tool_not_installed", format!("{name} is not installed"))
}

fn catalogued(id: Option<&str>) -> ApiResult<&'static assistants::Entry> {
    id.and_then(assistants::entry)
        .ok_or_else(|| ApiError::not_found("unknown_assistant", "this tool is not in the catalog"))
}

fn known_name(kind: SessionKind, assistant: Option<&str>) -> &'static str {
    match kind {
        // Un outil retiré du catalogue garde son terminal.
        SessionKind::Assistant => {
            assistant.and_then(assistants::entry).map_or("Terminal", |entry| entry.name.as_str())
        }
        SessionKind::Shell => "Terminal",
        SessionKind::Claude => tools::name(ToolId::Claude),
        SessionKind::Codex => tools::name(ToolId::Codex),
    }
}

/// Un titre n'aide que s'il décrit la tâche. Au départ, tmux y met le nom de la machine, l'outil y
/// met le sien ou celui du dossier. Un shell y répète son dossier.
fn task(record: &Record, title: String) -> Option<String> {
    let folder = record.cwd.file_name().unwrap_or_default().to_string_lossy();
    let known =
        [known_name(record.kind, record.assistant.as_deref()), &folder, &crate::system::hostname()]
            .iter()
            .any(|name| title.eq_ignore_ascii_case(name));
    (record.kind != SessionKind::Shell && !known).then_some(title)
}

fn describe(entry: &Entry) -> Session {
    let Entry { record, hub, waiting, working, limited, agents, queue, .. } = entry;
    let hub = hub.as_ref();
    // Sans outil au premier plan, plus rien ne travaille.
    let alive = hub.is_some() && !record.quit;
    let (cols, rows) = hub.map_or((record.cols, record.rows), |hub| hub.size());
    Session {
        id: record.id.clone(),
        name: record.name.clone(),
        kind: record.kind,
        assistant: record.assistant.clone(),
        state: if hub.is_some() { SessionState::Running } else { SessionState::Interrupted },
        cwd: record.cwd.to_string_lossy().into_owned(),
        project_path: record.project.as_ref().map(|path| path.to_string_lossy().into_owned()),
        lead: record.lead.clone(),
        team: record.team,
        account_id: record.account_id.clone(),
        conversation_id: record.conversation_id.clone(),
        foreground: hub.and_then(|hub| hub.foreground()),
        title: hub.filter(|_| !record.named).and_then(|hub| task(record, hub.title()?)),
        waiting: *waiting,
        working: working.filter(|_| alive),
        limited: *limited,
        agents: if alive { agents.clone() } else { Vec::new() },
        queued: queue.0,
        queue_hold: queue.1,
        cols,
        rows,
        viewers: hub.map_or(0, |hub| hub.viewers()),
        created_at_ms: record.created_at_ms,
        last_activity_ms: hub.and_then(|hub| hub.last_activity_ms()),
    }
}
