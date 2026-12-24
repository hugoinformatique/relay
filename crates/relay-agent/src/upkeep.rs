//! Installation et mise à jour des outils : à la demande, ou seules quand rien ne s'en sert.

use std::collections::{HashMap, HashSet};
use std::path::Path;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError, Weak};
use std::time::{Duration, Instant};

use relay_protocol::sessions::SessionKind;
use relay_protocol::system::{Job, Topic};
use relay_protocol::tools::ToolId;

use crate::app::App;
use crate::assistants::Entry;
use crate::error::{ApiError, ApiResult};
use crate::tools::{self, Found, Plan};
use crate::{assistants, needs, process};

const FIRST_PASS: Duration = Duration::from_secs(2 * 60);
const INTERVAL: Duration = Duration::from_secs(30 * 60);
/// Une mise à jour qui échoue, ou qui n'apporte rien, n'est pas retentée avant le lendemain.
const RETRY: Duration = Duration::from_secs(24 * 60 * 60);

#[derive(Debug, Clone, Copy)]
pub enum Target {
    Tool(ToolId),
    Assistant(&'static Entry),
}

impl Target {
    fn id(self) -> &'static str {
        match self {
            Self::Tool(tool) => tools::program(tool),
            Self::Assistant(entry) => &entry.id,
        }
    }

    fn name(self) -> &'static str {
        match self {
            Self::Tool(tool) => tools::name(tool),
            Self::Assistant(entry) => &entry.name,
        }
    }

    fn program(self) -> &'static str {
        match self {
            Self::Tool(tool) => tools::program(tool),
            Self::Assistant(entry) => &entry.program,
        }
    }

    fn find(self, home: &Path) -> Option<Found> {
        match self {
            Self::Tool(tool) => tools::find(tool, home),
            Self::Assistant(entry) => entry.find(home),
        }
    }

    fn install_plan(self) -> Plan {
        match self {
            Self::Tool(tool) => tools::install_plan(tool),
            Self::Assistant(entry) => entry.install_plan(),
        }
    }

    fn update_plan(self, found: &Found, home: &Path) -> Option<Plan> {
        match self {
            Self::Tool(tool) => Some(tools::update_plan(tool, found)),
            Self::Assistant(entry) => entry.update_plan(found, home),
        }
    }

    /// Une session de ce genre fait-elle tourner cet outil ?
    #[must_use]
    pub fn runs(self, kind: SessionKind, assistant: Option<&str>) -> bool {
        match self {
            Self::Tool(ToolId::Claude) => kind == SessionKind::Claude,
            Self::Tool(ToolId::Codex) => kind == SessionKind::Codex,
            Self::Assistant(entry) => {
                kind == SessionKind::Assistant && assistant == Some(entry.id.as_str())
            }
        }
    }
}

/// Outils en cours d'installation ou de mise à jour. Aucune session ne s'ouvre dessus pendant ce
/// temps : ses fichiers peuvent être à moitié remplacés.
#[derive(Debug, Default)]
pub struct Busy(Mutex<HashSet<&'static str>>);

impl Busy {
    fn lock(&self) -> MutexGuard<'_, HashSet<&'static str>> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

/// Réserve un outil jusqu'à sa destruction, sessions rouvertes comprises.
struct Hold {
    app: Arc<App>,
    id: &'static str,
}

impl Hold {
    fn take(app: &Arc<App>, target: Target) -> ApiResult<Self> {
        let id = target.id();
        if !app.busy.lock().insert(id) {
            return Err(updating());
        }
        Ok(Self { app: app.clone(), id })
    }
}

impl Drop for Hold {
    fn drop(&mut self) {
        self.app.busy.lock().remove(self.id);
    }
}

fn updating() -> ApiError {
    ApiError::conflict("tool_updating", "this tool is being installed or updated")
}

/// Refuse d'ouvrir une session sur un outil en cours de remplacement.
pub fn ready(app: &App, kind: SessionKind, assistant: Option<&str>) -> ApiResult<()> {
    let busy = app.busy.lock();
    let taken = |target: &Target| target.runs(kind, assistant) && busy.contains(target.id());
    if targets().iter().any(taken) { Err(updating()) } else { Ok(()) }
}

/// Lance `plan`, puis rouvre les sessions de `reopen`, que l'opération ait réussi ou non.
fn start(
    hold: Hold,
    kind: &str,
    target: Target,
    plan: Plan,
    before: Option<String>,
    reopen: Vec<String>,
) -> ApiResult<Job> {
    if plan.shown.contains("curl ") && !needs::installed("curl") {
        return Err(ApiError::conflict("curl_missing", "curl is not installed on this server"));
    }
    let app = hold.app.clone();
    let failed = |error| ApiError::internal("the command could not start", error);
    let command = tools::command(&plan, &app.paths.home).map_err(failed)?;
    let verify = move |_| async move {
        let after = &hold.app;
        let verdict = tools::judge(target.name(), target.find(&after.paths.home), before).await;
        after.assistants.forget();
        after.events.changed(Topic::Tools, None);
        after.events.changed(Topic::Accounts, None);
        for id in reopen {
            if let Err(error) = after.reopen(&id).await {
                tracing::warn!(%id, ?error, "session not reopened after an update");
            }
        }
        verdict
    };
    app.jobs.start(kind, target.id(), plan.shown, command, verify).map_err(failed)
}

pub fn install(app: &Arc<App>, target: Target) -> ApiResult<Job> {
    if let Some(job) = app.jobs.running(target.id()) {
        return Ok(job);
    }
    if target.find(&app.paths.home).is_some_and(|found| found.writable) {
        return Err(ApiError::conflict("already_installed", "this tool is already installed"));
    }
    start(Hold::take(app, target)?, "tool_install", target, target.install_plan(), None, Vec::new())
}

/// Met un outil à jour. Des sessions s'en servent : refusé, sauf si `close` demande de les fermer
/// pendant l'opération. Elles reprennent ensuite leur conversation avec la nouvelle version.
pub async fn update(app: &Arc<App>, target: Target, close: bool) -> ApiResult<Job> {
    if let Some(job) = app.jobs.running(target.id()) {
        return Ok(job);
    }
    let home = &app.paths.home;
    let found = target
        .find(home)
        .ok_or_else(|| ApiError::conflict("tool_not_installed", "this tool is not installed"))?;
    let plan = target.update_plan(&found, home).ok_or_else(|| {
        ApiError::conflict("update_elsewhere", "this copy was not installed by Relay")
    })?;
    let free = || {
        let open = app.sessions.using(target);
        if !open.is_empty() && !close {
            return Err(ApiError::conflict("sessions_open", "sessions are still using this tool"));
        }
        Ok(open)
    };
    free()?;
    let hold = Hold::take(app, target)?;
    let before = tools::version(&found.path).await;
    // Relu une fois l'outil réservé : une session a pu s'ouvrir entre-temps.
    let open = free()?;
    for id in &open {
        // Un compte retiré de Relay empêcherait la réouverture : le dire avant de fermer.
        let session = app.sessions.get(id)?;
        app.session_account(session.kind, session.account_id.as_deref())?;
    }
    // À part : un client qui coupe ne doit pas laisser des sessions fermées.
    tokio::spawn(replace(hold, target, plan, before, open))
        .await
        .map_err(|error| ApiError::internal("the update stopped", error))?
}

/// Ferme les sessions `open`, lance la mise à jour, puis les rouvre.
async fn replace(
    hold: Hold,
    target: Target,
    plan: Plan,
    before: Option<String>,
    open: Vec<String>,
) -> ApiResult<Job> {
    let app = hold.app.clone();
    let mut closed = Vec::new();
    let mut result = Ok(());
    for id in open {
        result = app.sessions.pause(&id).await;
        if result.is_err() {
            break;
        }
        closed.push(id);
    }
    let started = match result {
        Ok(()) => start(hold, "tool_update", target, plan, before, closed.clone()),
        Err(error) => Err(error),
    };
    if started.is_err() {
        for id in closed {
            app.reopen(&id).await.ok();
        }
    }
    started
}

/// Met à jour les outils dont rien ne se sert, tant que le réglage le demande.
pub async fn watch(app: Weak<App>) {
    let mut tried: HashMap<String, Instant> = HashMap::new();
    let mut pause = FIRST_PASS;
    loop {
        let Some(wake) = app.upgrade().map(|app| app.upkeep.clone()) else { return };
        // Activer le réglage lance une vérification sans attendre la suivante.
        let _ = tokio::time::timeout(pause, wake.notified()).await;
        pause = INTERVAL;
        let Some(app) = app.upgrade() else { return };
        tried.retain(|_, at| at.elapsed() < RETRY);
        for target in targets() {
            if !app.config.get().auto_update {
                break;
            }
            let Some(attempt) = due(&app, target).await.filter(|key| !tried.contains_key(key))
            else {
                continue;
            };
            // Vérifié au dernier moment, y compris hors de Relay.
            if !app.sessions.using(target).is_empty() || process::in_use(target.program()) {
                continue;
            }
            tried.insert(attempt, Instant::now());
            match update(&app, target, false).await {
                Ok(job) => finished(&app, &job.id).await,
                Err(error) => tracing::warn!(tool = target.id(), ?error, "automatic update"),
            }
        }
    }
}

fn targets() -> Vec<Target> {
    let tools = [ToolId::Claude, ToolId::Codex].map(Target::Tool);
    tools.into_iter().chain(assistants::catalog().iter().map(Target::Assistant)).collect()
}

/// Ce qu'il y a à tenter pour cet outil, ou `None` s'il est absent ou à jour.
async fn due(app: &Arc<App>, target: Target) -> Option<String> {
    let home = &app.paths.home;
    let latest = match target {
        Target::Tool(tool) => {
            let tool = tools::describe(tool, home, Some(&app.latest)).await;
            tool.latest_version.filter(|_| tool.update_available == Some(true))?
        }
        Target::Assistant(entry) => {
            let found = entry.find(home)?;
            entry.update_plan(&found, home)?;
            match entry.package() {
                Some(package) => {
                    let latest = app.latest.published(package, "latest").await?;
                    let current = tools::version(&found.path).await?;
                    tools::is_newer(&latest, &current).then_some(latest)?
                }
                // Sa propre commande cherche elle-même s'il y a du nouveau. Rejouer une
                // installation complète chaque jour, en revanche, serait du gâchis.
                None => entry.updates_itself().then(String::new)?,
            }
        }
    };
    Some(format!("{} {latest}", target.id()))
}

async fn finished(app: &App, id: &str) {
    while app.jobs.get(id).is_some_and(|job| job.finished_at_ms.is_none()) {
        tokio::time::sleep(Duration::from_secs(1)).await;
    }
}
