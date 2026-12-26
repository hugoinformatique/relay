//! Tâches programmées : à l'heure dite, l'agent ouvre une session et lui confie la demande, app
//! fermée ou non.
//!
//! Un passage part au plus une fois : il est enregistré avant d'être lancé. Si l'agent s'arrête
//! entre les deux, il est noté en échec plutôt que relancé. L'heure du mur est relue à chaque
//! battement, sans longue attente : une machine qui dort ou change d'heure reste juste.

pub mod clock;

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError, Weak};
use std::time::Duration;

use jiff::tz::TimeZone;
use relay_protocol::chat::{Chat, ChatContent, ChatState, NoticeKind, ToolState};
use relay_protocol::history::DigestRoutine;
use relay_protocol::queue::{AddToQueue, QueueHold};
use relay_protocol::routines::{Rhythm, Routine, RoutineOutcome, RoutineRun, RoutineSettings};
use relay_protocol::sessions::{CreateSession, NewCopy, Session, SessionKind, SessionState};
use relay_protocol::system::Topic;
use serde::{Deserialize, Serialize};

use crate::app::App;
use crate::chat::{Position, pasteable};
use crate::error::{ApiError, ApiResult};
use crate::events::Events;
use crate::git;
use crate::paths::Paths;
use crate::util::{create_private_dir, now_ms, random_hex, read_json, write_json};

const TICK: Duration = Duration::from_secs(1);
/// Retard jusqu'auquel un passage part encore.
const GRACE_MS: i64 = 60 * 60_000;
const MAX_ROUTINES: usize = 50;
const MAX_NAME: usize = 80;
const KEPT_RUNS: usize = 20;
const SUMMARY: usize = 600;
/// Repos à observer avant de dire un passage fini : l'outil enchaîne parfois de lui-même.
const REST_MS: i64 = 5_000;
/// Un sous-agent disparu sans un mot paraît travailler pour toujours.
const HELPED_MS: i64 = 30 * 60_000;
/// Un outil au repos qui n'a toujours rien reçu ne recevra rien.
const UNHEARD_MS: i64 = 60_000;
/// Un outil qui ne démarre pas attend sans doute l'utilisateur dans le terminal.
const STARTING_MS: i64 = 2 * 60_000;

/// Ce qui est rangé pour une tâche.
#[derive(Debug, Clone, Serialize, Deserialize)]
struct Task {
    id: String,
    settings: RoutineSettings,
    next_at_ms: Option<i64>,
    created_at_ms: i64,
    /// Dossier de la copie de travail, reprise d'un passage à l'autre.
    #[serde(default)]
    copy: Option<PathBuf>,
    /// Le plus récent d'abord.
    #[serde(default)]
    runs: Vec<RoutineRun>,
}

/// Un passage qui n'est pas fini.
fn unfinished(run: &RoutineRun) -> bool {
    matches!(
        run.outcome,
        RoutineOutcome::Running | RoutineOutcome::Waiting | RoutineOutcome::Limited
    )
}

fn end(run: &mut RoutineRun, outcome: RoutineOutcome, reason: Option<&str>, now: i64) {
    (run.outcome, run.reason, run.ended_at_ms) = (outcome, reason.map(str::to_owned), Some(now));
}

fn next_run(rhythm: &Rhythm, timezone: &str, after_ms: i64) -> Option<i64> {
    clock::next_after(rhythm, &TimeZone::get(timezone).ok()?, after_ms)
}

impl Task {
    fn active(&self) -> bool {
        self.runs.iter().any(unfinished)
    }

    fn push(&mut self, run: RoutineRun) {
        self.runs.insert(0, run);
        // Un passage qui dure n'est jamais oublié, même derrière vingt passages sautés.
        while self.runs.len() > KEPT_RUNS {
            let Some(index) = self.runs.iter().rposition(|run| !unfinished(run)) else { break };
            self.runs.remove(index);
        }
    }

    /// Note le passage arrivé à échéance. Rend vrai s'il est à lancer.
    fn due(&mut self, id: &str, now: i64) -> Option<bool> {
        let at = self.next_at_ms.filter(|at| self.settings.enabled && *at <= now)?;
        let late = now - at > GRACE_MS;
        let skipped =
            if late { Some("server_off") } else { self.active().then_some("still_running") };
        let mut run = RoutineRun {
            id: id.to_owned(),
            at_ms: at,
            ended_at_ms: None,
            outcome: RoutineOutcome::Running,
            session_id: None,
            reason: None,
            summary: None,
        };
        if let Some(reason) = skipped {
            end(&mut run, RoutineOutcome::Skipped, Some(reason), now);
        }
        self.push(run);
        // Après un long arrêt, un seul passage est noté manqué ; celui de l'heure écoulée part.
        let after = if late { now - GRACE_MS - 1 } else { now };
        let settings = &mut self.settings;
        if matches!(settings.rhythm, Rhythm::Once { .. }) {
            (settings.enabled, self.next_at_ms) = (false, None);
        } else {
            self.next_at_ms = next_run(&settings.rhythm, &settings.timezone, after);
        }
        Some(skipped.is_none())
    }
}

/// Où en est la session d'un passage.
#[derive(Debug, Clone)]
struct Facts {
    interrupted: bool,
    state: ChatState,
    busy: bool,
    asked: bool,
    limited: bool,
    queued: u32,
    hold: Option<QueueHold>,
    /// Des sous-agents travaillent encore.
    helped: bool,
    /// L'outil a noté la demande.
    heard: bool,
    /// L'utilisateur a arrêté l'outil depuis la demande.
    stopped: bool,
    /// Le tour s'est fini sur une erreur.
    errored: bool,
    summary: Option<String>,
}

impl Facts {
    fn read(chat: &Chat, session: &Session) -> Self {
        let asked = chat.items.iter().rposition(|item| {
            matches!(
                item.content,
                ChatContent::User { .. } | ChatContent::Notice { kind: NoticeKind::Command, .. }
            )
        });
        // Une longue réponse peut avoir repoussé la demande hors de la page lue.
        let heard = asked.is_some() || chat.has_earlier;
        let after = &chat.items[asked.map_or(0, |index| index + 1)..];
        let notice = |wanted: NoticeKind, content: &ChatContent| matches!(content, ChatContent::Notice { kind, .. } if *kind == wanted);
        let answer = after.iter().rev().find_map(|item| match &item.content {
            ChatContent::Assistant { text, streaming: false } => summary(text),
            _ => None,
        });
        Self {
            interrupted: session.state == SessionState::Interrupted,
            state: chat.state,
            busy: chat.busy,
            asked: !chat.requests.is_empty(),
            limited: session.limited,
            queued: session.queued,
            hold: session.queue_hold,
            helped: chat.agents.iter().any(|agent| agent.state == ToolState::Running),
            heard,
            stopped: heard
                && after.iter().any(|item| notice(NoticeKind::Interrupted, &item.content)),
            errored: after.last().is_some_and(|item| notice(NoticeKind::Error, &item.content)),
            summary: answer.filter(|_| heard),
        }
    }
}

/// Début d'une réponse, coupé sur un mot.
fn summary(text: &str) -> Option<String> {
    let text = text.trim();
    if text.is_empty() {
        return None;
    }
    if text.chars().count() <= SUMMARY {
        return Some(text.to_owned());
    }
    let start: String = text.chars().take(SUMMARY).collect();
    // Une place pour les points de suspension.
    let room = start.char_indices().next_back().map_or(0, |(index, _)| index);
    let cut = start[..=room].rfind(char::is_whitespace).unwrap_or(room);
    Some(format!("{}…", start[..cut].trim_end()))
}

/// Ce que les faits disent d'un passage, et combien de temps ils doivent tenir pour qu'on le croie.
/// `age` : temps écoulé depuis le lancement.
fn judge(facts: &Facts, age: i64) -> (RoutineOutcome, Option<&'static str>, i64) {
    use RoutineOutcome::{Done, Failed, Limited, Running, Waiting};
    let failed = |reason, rest| (Failed, Some(reason), rest);
    let now = |outcome| (outcome, None, 0);
    if facts.interrupted {
        failed("session_interrupted", 0)
    } else if facts.state == ChatState::Closed {
        failed("tool_closed", REST_MS)
    } else if facts.state == ChatState::ToolTooOld {
        failed("tool_too_old", 0)
    } else if facts.asked {
        now(Waiting)
    } else if facts.limited || facts.hold == Some(QueueHold::Limit) {
        now(Limited)
    } else if facts.hold == Some(QueueHold::Failed) {
        failed("send_failed", 0)
    } else if matches!(facts.hold, Some(QueueHold::Paused | QueueHold::Question)) {
        now(Waiting)
    } else if facts.state == ChatState::Starting {
        now(if age < STARTING_MS { Running } else { Waiting })
    } else if facts.busy || facts.queued > 0 {
        now(Running)
    } else if facts.stopped {
        failed("stopped", REST_MS)
    } else if !facts.heard {
        failed("not_sent", UNHEARD_MS)
    } else if facts.errored {
        failed("tool_error", REST_MS)
    } else {
        (Done, None, if facts.helped { HELPED_MS } else { REST_MS })
    }
}

/// Verdict qui attend d'avoir tenu assez longtemps.
type Still = (RoutineOutcome, Option<&'static str>, i64);

/// Applique les faits à un passage.
fn follow(run: &mut RoutineRun, facts: &Facts, still: &mut Option<Still>, now: i64) {
    let (outcome, reason, rest) = judge(facts, now - run.at_ms);
    if facts.summary.is_some() {
        run.summary.clone_from(&facts.summary);
    }
    if !matches!(outcome, RoutineOutcome::Done | RoutineOutcome::Failed) {
        (*still, run.outcome) = (None, outcome);
        return;
    }
    let since = still.filter(|(seen, why, _)| (*seen, *why) == (outcome, reason));
    let since = since.map_or(now, |(.., since)| since);
    if now - since >= rest {
        end(run, outcome, reason, now);
        *still = None;
    } else {
        *still = Some((outcome, reason, since));
        run.outcome = RoutineOutcome::Running;
    }
}

#[derive(Debug, Default)]
struct Book {
    tasks: Vec<Task>,
    /// Passages que ce processus est en train de lancer.
    launching: HashSet<String>,
}

/// Les tâches programmées du serveur.
#[derive(Debug)]
pub struct Routines {
    paths: Paths,
    events: Events,
    book: Mutex<Book>,
}

fn file(paths: &Paths) -> PathBuf {
    paths.state().join("routines.json")
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

fn unknown() -> ApiError {
    ApiError::not_found("routine_not_found", "unknown routine")
}

fn random() -> ApiResult<String> {
    random_hex(8).map_err(|error| ApiError::internal("no random numbers", error))
}

impl Routines {
    pub fn load(paths: &Paths, events: Events) -> std::io::Result<Self> {
        let mut tasks: Vec<Task> = read_json(&file(paths))?.unwrap_or_default();
        let now = now_ms();
        for run in tasks.iter_mut().flat_map(|task| &mut task.runs) {
            // L'agent s'est arrêté pendant l'ouverture : la relancer pourrait la faire deux fois.
            if unfinished(run) && run.session_id.is_none() {
                end(run, RoutineOutcome::Failed, Some("agent_restarted"), now);
            }
        }
        let book = Mutex::new(Book { tasks, launching: HashSet::new() });
        Ok(Self { paths: paths.clone(), events, book })
    }

    fn save(&self, tasks: &[Task]) -> ApiResult<()> {
        let state = self.paths.state();
        create_private_dir(&state)
            .and_then(|()| write_json(&file(&self.paths), &tasks))
            .map_err(|error| ApiError::internal("routines not saved", error))
    }

    fn announce(&self, id: &str) {
        self.events.changed(Topic::Routines, Some(id.to_owned()));
    }

    /// La prochaine d'abord.
    #[must_use]
    pub fn list(&self, app: &App) -> Vec<Routine> {
        let tasks = lock(&self.book).tasks.clone();
        let mut routines: Vec<Routine> =
            tasks.into_iter().map(|task| describe(app, task)).collect();
        routines.sort_by_cached_key(|routine| {
            (routine.next_at_ms.unwrap_or(i64::MAX), routine.settings.name.to_lowercase())
        });
        routines
    }

    /// Les passages de ces heures-là, du premier au dernier.
    #[must_use]
    pub fn between(&self, app: &App, hours: &std::ops::Range<i64>) -> Vec<DigestRoutine> {
        let tasks = lock(&self.book).tasks.clone();
        let passed = |task: Task| {
            let routine = describe(app, task);
            let runs = routine.runs.into_iter().filter(|run| hours.contains(&run.at_ms));
            let (id, name) = (routine.id, routine.settings.name);
            let named = |run| DigestRoutine { routine_id: id.clone(), name: name.clone(), run };
            runs.map(named).collect::<Vec<_>>()
        };
        let mut runs: Vec<DigestRoutine> = tasks.into_iter().flat_map(passed).collect();
        runs.sort_by_key(|one| one.run.at_ms);
        runs
    }

    fn get(&self, app: &App, id: &str) -> ApiResult<Routine> {
        let task = lock(&self.book).tasks.iter().find(|task| task.id == id).cloned();
        task.map(|task| describe(app, task)).ok_or_else(unknown)
    }

    pub fn create(&self, app: &App, settings: RoutineSettings) -> ApiResult<Routine> {
        let now = now_ms();
        let settings = checked(app, settings, now)?;
        let id = random()?;
        let task = Task {
            id: id.clone(),
            next_at_ms: upcoming(&settings, now),
            settings,
            created_at_ms: now,
            copy: None,
            runs: Vec::new(),
        };
        {
            let mut book = lock(&self.book);
            if book.tasks.len() >= MAX_ROUTINES {
                return Err(ApiError::conflict("too_many_routines", "there are too many routines"));
            }
            let mut tasks = book.tasks.clone();
            tasks.push(task);
            self.save(&tasks)?;
            book.tasks = tasks;
        }
        self.announce(&id);
        self.get(app, &id)
    }

    pub fn update(&self, app: &App, id: &str, settings: RoutineSettings) -> ApiResult<Routine> {
        let now = now_ms();
        let settings = checked(app, settings, now)?;
        {
            let mut book = lock(&self.book);
            let mut tasks = book.tasks.clone();
            let task = tasks.iter_mut().find(|task| task.id == id).ok_or_else(unknown)?;
            let old = &task.settings;
            if old.cwd != settings.cwd {
                task.copy = None;
            }
            // Renommée juste à l'heure dite, elle part quand même.
            let timing =
                |one: &RoutineSettings| (one.rhythm.clone(), one.timezone.clone(), one.enabled);
            if timing(old) != timing(&settings) {
                task.next_at_ms = upcoming(&settings, now);
            }
            task.settings = settings;
            self.save(&tasks)?;
            book.tasks = tasks;
        }
        self.announce(id);
        self.get(app, id)
    }

    /// Les sessions qu'elle a ouvertes restent, sa copie aussi.
    pub fn remove(&self, id: &str) -> ApiResult<()> {
        {
            let mut book = lock(&self.book);
            let mut tasks = book.tasks.clone();
            let index = tasks.iter().position(|task| task.id == id).ok_or_else(unknown)?;
            tasks.remove(index);
            self.save(&tasks)?;
            book.tasks = tasks;
        }
        self.announce(id);
        Ok(())
    }

    /// Lance une tâche tout de suite, sans changer son prochain passage.
    pub fn run(&self, app: &Arc<App>, id: &str) -> ApiResult<Routine> {
        let run = random()?;
        {
            let mut book = lock(&self.book);
            let mut tasks = book.tasks.clone();
            let task = tasks.iter_mut().find(|task| task.id == id).ok_or_else(unknown)?;
            if task.active() {
                return Err(ApiError::conflict("still_running", "the previous run is not over"));
            }
            task.push(RoutineRun {
                id: run.clone(),
                at_ms: now_ms(),
                ended_at_ms: None,
                outcome: RoutineOutcome::Running,
                session_id: None,
                reason: None,
                summary: None,
            });
            self.save(&tasks)?;
            book.tasks = tasks;
            book.launching.insert(run.clone());
        }
        self.announce(id);
        tokio::spawn(launch(Arc::clone(app), id.to_owned(), run));
        self.get(app, id)
    }

    /// Change un passage, l'enregistre et prévient les apps s'il a changé.
    fn change(&self, id: &str, run: &str, with: impl FnOnce(&mut Task, usize)) {
        let mut book = lock(&self.book);
        let Some(task) = book.tasks.iter_mut().find(|task| task.id == id) else { return };
        let Some(index) = task.runs.iter().position(|one| one.id == run) else { return };
        let before = (task.runs[index].clone(), task.copy.clone());
        with(task, index);
        if (&task.runs[index], &task.copy) == (&before.0, &before.1) {
            return;
        }
        if let Err(error) = self.save(&book.tasks) {
            tracing::warn!(%error, "routine run not saved");
        }
        drop(book);
        self.announce(id);
    }

    fn fail(&self, id: &str, run: &str, code: &str) {
        tracing::warn!(code, routine = id, "routine run failed");
        self.change(id, run, |task, index| {
            end(&mut task.runs[index], RoutineOutcome::Failed, Some(code), now_ms());
        });
    }

    /// Note les passages arrivés à échéance et rend ceux à lancer.
    fn due(&self, now: i64) -> Vec<(String, String)> {
        let mut book = lock(&self.book);
        let mut tasks = book.tasks.clone();
        let (mut noted, mut wanted) = (Vec::new(), Vec::new());
        for task in &mut tasks {
            let Ok(run) = random() else { continue };
            let Some(leaves) = task.due(&run, now) else { continue };
            noted.push(task.id.clone());
            if leaves {
                wanted.push((task.id.clone(), run));
            }
        }
        if noted.is_empty() {
            return wanted;
        }
        // Un passage qui n'a pas pu être noté ne part pas : il pourrait repartir au redémarrage.
        if let Err(error) = self.save(&tasks) {
            tracing::error!(%error, "due routines wait for the disk");
            return Vec::new();
        }
        book.tasks = tasks;
        book.launching.extend(wanted.iter().map(|(_, run)| run.clone()));
        drop(book);
        for id in noted {
            self.announce(&id);
        }
        wanted
    }

    /// Passages à suivre : tâche, passage, session.
    fn following(&self) -> Vec<(String, String, String)> {
        let book = lock(&self.book);
        let runs = book.tasks.iter().flat_map(|task| {
            let open = task.runs.iter().filter(|run| unfinished(run));
            let ready = open.filter(|run| !book.launching.contains(&run.id));
            ready.filter_map(|run| Some((task.id.clone(), run.id.clone(), run.session_id.clone()?)))
        });
        runs.collect()
    }
}

fn describe(app: &App, task: Task) -> Routine {
    let project = git::in_main_worktree(Path::new(&task.settings.cwd));
    let mut runs = task.runs;
    for run in &mut runs {
        run.session_id = run.session_id.take().filter(|id| app.sessions.get(id).is_ok());
    }
    Routine {
        id: task.id,
        project_path: project.map(|path| path.to_string_lossy().into_owned()),
        next_at_ms: task.next_at_ms.filter(|_| task.settings.enabled),
        settings: task.settings,
        runs,
        created_at_ms: task.created_at_ms,
    }
}

fn upcoming(settings: &RoutineSettings, now: i64) -> Option<i64> {
    settings.enabled.then(|| next_run(&settings.rhythm, &settings.timezone, now)).flatten()
}

/// Les réglages tels qu'ils seront rangés.
fn checked(app: &App, mut settings: RoutineSettings, now: i64) -> ApiResult<RoutineSettings> {
    let name: String = settings.name.chars().filter(|one| !one.is_control()).collect();
    name.trim().clone_into(&mut settings.name);
    if settings.name.is_empty() || settings.name.chars().count() > MAX_NAME {
        return Err(ApiError::invalid("invalid_name", "the name is empty or too long"));
    }
    settings.text = pasteable(&settings.text)?;
    if !matches!(settings.kind, SessionKind::Claude | SessionKind::Codex) {
        return Err(ApiError::invalid("invalid_tool", "a routine needs Claude or Codex"));
    }
    let folder = app.sessions.folder(Some(&settings.cwd))?;
    if settings.copy {
        if git::top(&folder).is_none() {
            return Err(ApiError::conflict(
                "not_a_git_repository",
                "this folder is not in a git repository",
            ));
        }
        // Le nom donne celui de la branche.
        if !settings.name.chars().any(char::is_alphanumeric) {
            return Err(ApiError::invalid("invalid_copy_name", "this name has no letter or digit"));
        }
    }
    settings.cwd = folder.to_string_lossy().into_owned();
    app.session_account(settings.kind, settings.account_id.as_deref())?;
    if TimeZone::get(&settings.timezone).is_err() {
        return Err(ApiError::invalid("invalid_timezone", "unknown time zone"));
    }
    match &mut settings.rhythm {
        Rhythm::Once { at_ms } => {
            if settings.enabled && *at_ms <= now {
                return Err(ApiError::invalid("time_passed", "this time has passed"));
            }
        }
        Rhythm::Weekly { days, at } => {
            days.sort_unstable();
            days.dedup();
            if days.is_empty() {
                return Err(ApiError::invalid("invalid_days", "choose at least one day"));
            }
            check_time(at)?;
        }
        Rhythm::Monthly { day, at } => {
            if !(1..=31).contains(day) {
                return Err(ApiError::invalid("invalid_day", "the day goes from 1 to 31"));
            }
            check_time(at)?;
        }
    }
    Ok(settings)
}

fn check_time(at: &str) -> ApiResult<()> {
    match clock::time(at) {
        Some(_) => Ok(()),
        None => Err(ApiError::invalid("invalid_time", "the time is written HH:MM")),
    }
}

/// Vrai si `copy` est toujours une copie du dépôt qui contient `folder`.
fn same_repository(copy: &Path, folder: &Path) -> bool {
    let main = |path: &Path| {
        let top = git::top(path)?;
        Some(git::in_main_worktree(top).unwrap_or_else(|| top.to_path_buf()))
    };
    copy.is_dir() && main(copy).is_some() && main(copy) == main(folder)
}

/// Ferme la session d'un passage fini que personne n'attend ni ne regarde. Sa copie reste.
async fn close_previous(app: &App, id: &str) {
    let Ok(session) = app.sessions.get(id) else { return };
    let idle = !session.waiting
        && session.working != Some(true)
        && session.queued == 0
        && session.viewers == 0
        && session.agents.iter().all(|agent| agent.state != ToolState::Running)
        && app.queue.read(id).items.is_empty();
    if !idle {
        return;
    }
    match app.sessions.close(id).await {
        Ok(()) => app.queue.forget(id),
        Err(error) => tracing::warn!(%error, session = id, "previous routine session not closed"),
    }
}

/// Ouvre la session d'un passage déjà noté, puis lui confie la demande.
async fn launch(app: Arc<App>, id: String, run: String) {
    start(&app, &id, &run).await;
    lock(&app.routines.book).launching.remove(&run);
}

async fn start(app: &App, id: &str, run: &str) {
    let task = lock(&app.routines.book).tasks.iter().find(|task| task.id == id).cloned();
    let Some(task) = task else { return };
    let previous = task.runs.iter().find(|one| one.id != run && one.session_id.is_some());
    let finished = previous.filter(|one| !unfinished(one));
    if let Some(session) = finished.and_then(|one| one.session_id.as_deref()) {
        close_previous(app, session).await;
    }

    let settings = task.settings;
    let mut request = CreateSession {
        kind: settings.kind,
        assistant: None,
        name: Some(settings.name.clone()),
        cwd: Some(settings.cwd.clone()),
        copy: None,
        team: false,
        account_id: settings.account_id,
        cols: None,
        rows: None,
    };
    if settings.copy {
        let folder = Path::new(&settings.cwd);
        match task.copy.filter(|copy| same_repository(copy, folder)) {
            Some(copy) => request.cwd = Some(copy.to_string_lossy().into_owned()),
            None => request.copy = Some(NewCopy { name: Some(settings.name) }),
        }
    }
    let mut opened = app.open_session(request.clone(), None).await;
    // La branche de ce nom vit déjà ailleurs : celle d'une tâche supprimée, ou d'une homonyme.
    if let Some(NewCopy { name: Some(name) }) = &mut request.copy
        && opened.as_ref().is_err_and(|error| error.code == "branch_in_use")
    {
        *name = format!("{name} {}", &id[..4]);
        opened = app.open_session(request, None).await;
    }
    let (session, copy) = match opened {
        Ok(opened) => opened,
        Err(error) => return app.routines.fail(id, run, error.code),
    };
    app.routines.change(id, run, |task, index| {
        task.runs[index].session_id = Some(session.id.clone());
        if let Some(copy) = copy {
            task.copy = Some(copy.folder);
        }
    });
    let message = AddToQueue { text: settings.text, images: Vec::new(), resume: false };
    if let Err(error) = app.queue.add(app, &session.id, message) {
        app.routines.fail(id, run, error.code);
    }
}

async fn look(app: &App, id: &str, run: &str, session: &str, still: &mut Option<Still>) {
    let closed = || app.routines.fail(id, run, "session_closed");
    let Ok(chat) = app.chats.read(session, &Position::default()).await else {
        if app.sessions.get(session).is_err() {
            closed();
        }
        return;
    };
    let Ok(session) = app.sessions.get(session) else { return closed() };
    let facts = Facts::read(&chat, &session);
    app.routines.change(id, run, |task, index| {
        follow(&mut task.runs[index], &facts, still, now_ms());
    });
}

pub async fn watch(app: Weak<App>) {
    let mut resting: HashMap<String, Still> = HashMap::new();
    loop {
        tokio::time::sleep(TICK).await;
        let Some(app) = app.upgrade() else { return };
        for (id, run) in app.routines.due(now_ms()) {
            tokio::spawn(launch(Arc::clone(&app), id, run));
        }
        let following = app.routines.following();
        resting.retain(|run, _| following.iter().any(|(_, one, _)| one == run));
        for (id, run, session) in following {
            let mut still = resting.remove(&run);
            look(&app, &id, &run, &session, &mut still).await;
            if let Some(still) = still {
                resting.insert(run, still);
            }
        }
    }
}

#[cfg(test)]
mod tests;
