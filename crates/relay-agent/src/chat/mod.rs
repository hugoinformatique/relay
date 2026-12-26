//! Fil d'une session, lu dans ce que Claude Code et Codex notent eux-mêmes.
//!
//! La session reste celle du terminal. Un fil naît à la première lecture, ou avec la première
//! demande, et s'oublie quand plus personne ne le lit. Ce qu'annoncent les hooks est gardé à part.

pub(crate) mod claude;
pub mod codex;
mod folder;
mod follow;
pub mod hook;
pub mod thread;

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError, Weak};
use std::time::{Duration, Instant};

use relay_protocol::chat::{
    Chat, ChatAgent, ChatCommand, ChatContent, ChatReply, ChatRequest, ChatState, ToolState,
};
use relay_protocol::sessions::{SessionAgent, SessionKind};
use relay_protocol::system::Topic;
use relay_protocol::tools::ToolId;
use serde::Deserialize;
use serde_json::Value;
use tokio::sync::oneshot;
use utoipa::IntoParams;

use self::claude::agents::Agents;
use self::claude::requests::Asked;
use self::claude::{Journal, Live};
use self::codex::Outgoing;
use self::follow::CodexView;
use self::hook::HookCall;
use crate::config::Config;
use crate::error::{ApiError, ApiResult};
use crate::events::Events;
use crate::images;
use crate::paths::Paths;
use crate::points;
use crate::sessions::{Sessions, Watched};
use crate::tmux::server::Tmux;
use crate::util::now_ms;
use crate::{run, tools};

/// Rythme de lecture des journaux ; les changements d'un même battement partent ensemble.
const TICK: Duration = Duration::from_millis(150);
/// L'écran n'est relu qu'un battement sur trois.
const SCREEN_EVERY: u32 = 3;
const FORGOTTEN: Duration = Duration::from_secs(600);
/// Un sous-agent terminé reste un moment sous sa session, le temps de le remarquer.
const AGENT_SHOWN: Duration = Duration::from_secs(600);
/// Un fil sans lecteur s'ouvre quand un sous-agent vient d'écrire.
const AGENT_STIRRING: Duration = Duration::from_secs(60);
/// Rythme de cette recherche.
const AGENTS_EVERY: Duration = Duration::from_secs(2);
/// Rythme de lecture des écrans de démarrage.
const FOLDERS_EVERY: Duration = Duration::from_millis(500);
/// Entre le collage et Entrée : l'outil doit avoir pris le texte.
const PASTE_PAUSE: Duration = Duration::from_millis(150);
const MESSAGE_LIMIT: usize = 100_000;
/// Le journal peut s'écrire après l'annonce de la fin du tour : le texte provisoire l'attend.
const LINGER: Duration = Duration::from_secs(2);
const COMMANDS_KEPT: Duration = Duration::from_secs(300);
const TMUX_LIMIT: Duration = Duration::from_secs(10);

/// Ce que l'app connaît déjà du fil.
#[derive(Debug, Default, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct Position {
    pub epoch: Option<String>,
    pub since: Option<u64>,
    /// Donne les éléments placés avant celui-ci.
    pub before: Option<u64>,
}

#[derive(Debug)]
struct View {
    main: Journal,
    agents: Agents,
    read_at: Instant,
    /// Dernière révision annoncée à l'app.
    announced: u64,
}

#[derive(Debug)]
struct Pending {
    request: ChatRequest,
    asked: Asked,
    /// Appel du journal auquel la demande correspond.
    call: Option<String>,
    /// Le dialogue a été vu à l'écran : sa disparition veut alors dire quelque chose.
    seen: bool,
    missed: u8,
    retry: bool,
    answer: oneshot::Sender<Option<Value>>,
}

/// État d'une session Claude Code.
#[derive(Debug, Default)]
struct Watch {
    /// Terminal observé : un autre veut dire que l'outil a été relancé.
    hub: usize,
    /// Journal annoncé par les hooks, qui change après `/clear`.
    transcript: Option<PathBuf>,
    started: bool,
    busy: bool,
    /// Le dernier tour s'est arrêté sur la limite du compte.
    limited: bool,
    working_seen: bool,
    idle: u8,
    /// Depuis quand l'outil ne travaille plus.
    quiet: Option<Instant>,
    live: Vec<Live>,
    pending: Vec<Pending>,
    view: Option<View>,
    codex: Option<CodexView>,
}

/// Commandes par compte et dossier, avec l'heure de leur lecture.
type Listed = HashMap<(PathBuf, PathBuf), (Instant, Vec<ChatCommand>)>;

#[derive(Debug)]
struct Inner {
    paths: Paths,
    sessions: Arc<Sessions>,
    events: Events,
    config: Arc<Config>,
    watches: Mutex<HashMap<String, Arc<Mutex<Watch>>>>,
    /// Dossiers à approuver, par session.
    folders: Mutex<HashMap<String, ChatRequest>>,
    /// Deux messages ne doivent pas se coller dans le même champ.
    sending: tokio::sync::Mutex<()>,
    commands: Mutex<Listed>,
    points: Arc<points::Store>,
}

#[derive(Debug)]
pub struct Chats(Arc<Inner>);

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Ce que montre le bas de l'écran : un dialogue ouvert, un travail en cours.
#[derive(Debug, Clone, Copy, Default)]
struct Screen {
    dialog: bool,
    working: bool,
}

async fn tmux(tmux: &Tmux, args: &[&str]) -> Option<String> {
    let output = run::capture(tmux.command().args(args), TMUX_LIMIT).await.ok()?;
    output.success.then(|| output.text())
}

async fn screen(server: Option<&Tmux>, session: &str) -> Option<Screen> {
    let target = format!("={session}:");
    let text = tmux(server?, &["capture-pane", "-p", "-t", &target]).await?;
    let lines = text.lines().filter(|line| !line.trim().is_empty());
    // Seul le pied compte : la conversation peut citer ces mots.
    let foot = lines.rev().take(3).collect::<Vec<_>>().join("\n").to_lowercase();
    // Pieds des dialogues et des menus : y taper un message les validerait.
    const DIALOGS: [&str; 5] =
        ["esc to cancel", "esc to close", "esc to decline", "esc to exit", "enter to confirm"];
    Some(Screen {
        dialog: DIALOGS.iter().any(|words| foot.contains(words)),
        working: foot.contains("esc to interrupt"),
    })
}

/// Sous-agents à montrer sous la session : ceux qui travaillent et ceux qui viennent de finir.
fn shown(agents: &[ChatAgent]) -> Vec<SessionAgent> {
    let since = now_ms() - i64::try_from(AGENT_SHOWN.as_millis()).unwrap_or(i64::MAX);
    agents
        .iter()
        .filter(|agent| {
            agent.state == ToolState::Running || agent.ended_at_ms.is_some_and(|at| at > since)
        })
        .map(|agent| SessionAgent {
            id: agent.id.clone(),
            kind: agent.kind.clone(),
            title: agent.title.clone(),
            state: agent.state,
            started_at_ms: agent.started_at_ms,
            ended_at_ms: agent.ended_at_ms,
        })
        .collect()
}

fn unavailable() -> ApiError {
    ApiError::not_found("chat_unavailable", "this session has no conversation")
}

fn unknown() -> ApiError {
    ApiError::not_found("session_not_found", "unknown session")
}

fn interrupted() -> ApiError {
    ApiError::conflict("session_interrupted", "the session must be reopened first")
}

fn pending_request() -> ApiError {
    ApiError::conflict("request_pending", "a question is waiting for an answer")
}

fn starting() -> ApiError {
    ApiError::conflict("session_starting", "the tool has not started yet")
}

fn quit() -> ApiError {
    ApiError::conflict("tool_closed", "the tool has left the terminal")
}

fn closed() -> ApiError {
    ApiError::conflict("request_closed", "this request was already answered")
}

/// Texte prêt à être collé : un caractère de contrôle sortirait du collage et agirait sur l'outil.
pub fn pasteable(text: &str) -> ApiResult<String> {
    let text = text.replace("\r\n", "\n").replace('\r', "\n");
    let text: String =
        text.chars().filter(|c| !c.is_control() || matches!(c, '\n' | '\t')).collect();
    if text.trim().is_empty() || text.len() > MESSAGE_LIMIT {
        return Err(ApiError::invalid("invalid_message", "the message is empty or too long"));
    }
    Ok(text)
}

impl Watch {
    /// Oublie ce qui valait pour l'ancien terminal.
    fn follow(&mut self, info: &Watched) {
        let hub = info.hub.as_ref().map_or(0, |hub| Arc::as_ptr(hub) as usize);
        if self.hub != hub {
            if self.hub != 0 {
                self.release(|_| true);
                (self.transcript, self.started) = (None, false);
                self.live.clear();
            }
            (self.hub, self.busy, self.working_seen) = (hub, false, false);
            self.limited = false;
        }
    }

    /// Rend la main au terminal pour les demandes choisies : leur hook sort sans rien dire.
    fn release(&mut self, gone: impl Fn(&Pending) -> bool) {
        let (released, kept): (Vec<_>, Vec<_>) =
            std::mem::take(&mut self.pending).into_iter().partition(gone);
        self.pending = kept;
        for pending in released {
            let _ = pending.answer.send(None);
        }
    }

    fn journal_path(&self, info: &Watched) -> Option<PathBuf> {
        self.transcript.clone().or_else(|| {
            claude::transcript(info.config_dir.as_ref()?, info.conversation_id.as_ref()?)
        })
    }

    /// Lit ce qui est nouveau et met le fil à jour.
    fn refresh(&mut self, info: &Watched) {
        let path = self.journal_path(info);
        let Some(view) = &mut self.view else { return };
        if let Some(path) = &path
            && view.main.tail.path() != path
        {
            let mut thread = std::mem::take(&mut view.main.thread);
            if !view.main.tail.path().as_os_str().is_empty() {
                thread.reset();
                view.agents = Agents::default();
            }
            view.main = Journal::new(path.clone(), &info.cwd);
            view.main.thread = thread;
        }
        view.main.read(&mut self.live);
        if let Some(busy) = view.main.parser.busy.take() {
            self.busy = busy;
        }
        let running = info.hub.is_some() && !info.quit;
        if !running {
            self.busy = false;
            view.main.parser.stop_calls(None, &mut view.main.thread);
        }
        view.agents.read(view.main.tail.path(), &info.cwd);
        let agents = view.agents.list(&mut view.main, running.then_some(info.reopened_at_ms));

        let (thread, parser) = (&mut view.main.thread, &view.main.parser);
        self.quiet = (!self.busy).then(|| self.quiet.unwrap_or_else(Instant::now));
        let expected = running && self.quiet.is_none_or(|since| since.elapsed() < LINGER);
        self.live.retain(|live| {
            let text = live.text();
            // Un tour fini sans ligne au journal : le texte provisoire disparaît.
            let kept = expected && !parser.knows(&text);
            if !kept {
                thread.remove(&live.id());
            } else if !text.trim().is_empty() {
                let content = ChatContent::Assistant { text, streaming: !live.done };
                thread.put(&live.id(), Some(now_ms()), content);
            }
            kept
        });

        self.settle();
        let Some(view) = &mut self.view else { return };
        let thread = &mut view.main.thread;
        let written = !view.main.tail.path().as_os_str().is_empty();
        thread.set_state(if info.hub.is_none() {
            ChatState::Interrupted
        } else if info.quit {
            ChatState::Closed
        } else if !info.hooks {
            ChatState::ReadOnly
        } else if self.started || info.started || written {
            ChatState::Ready
        } else {
            ChatState::Starting
        });
        thread.set_busy(self.busy);
        thread.set_requests(self.pending.iter().map(|pending| pending.request.clone()).collect());
        thread.set_agents(agents);
    }

    /// Retrouve dans le journal l'appel de chaque demande, et libère celles qui ont leur résultat.
    fn settle(&mut self) {
        let Some(view) = &self.view else { return };
        let mut claimed: Vec<String> =
            self.pending.iter().filter_map(|pending| pending.call.clone()).collect();
        let mut done = Vec::new();
        for pending in &mut self.pending {
            let journal = match &pending.request.agent_id {
                Some(agent) => view.agents.0.get(agent).map(|agent| &agent.journal),
                None => Some(&view.main),
            };
            let Some(calls) = journal.map(|journal| journal.parser.calls()) else { continue };
            if pending.call.is_none() {
                let asked = &pending.asked;
                let free =
                    |call: &&claude::Call| call.name == asked.tool && !claimed.contains(&call.id);
                let same = |call: &&claude::Call| free(call) && call.input == asked.input;
                let mut open = calls.iter().filter(|call| !call.done && free(call));
                let only = open.next().filter(|_| open.next().is_none());
                let found = calls.iter().find(|call| !call.done && same(call)).or(only);
                // Représentée après un redémarrage, elle a pu être réglée entre-temps.
                let found =
                    found.or_else(|| calls.iter().rev().find(|call| pending.retry && same(call)));
                if let Some(call) = found {
                    claimed.push(call.id.clone());
                    pending.call = Some(call.id.clone());
                }
            }
            let finished =
                calls.iter().any(|call| Some(&call.id) == pending.call.as_ref() && call.done);
            if finished {
                done.push(pending.request.id.clone());
            }
        }
        self.release(|pending| done.contains(&pending.request.id));
    }

    /// Ce que l'écran apprend : une demande réglée au terminal, un travail arrêté sans un mot.
    fn look(&mut self, screen: Screen) {
        for pending in &mut self.pending {
            pending.seen |= screen.dialog;
            pending.missed = if pending.seen && !screen.dialog { pending.missed + 1 } else { 0 };
        }
        self.release(|pending| pending.missed >= 2);
        if screen.working {
            (self.working_seen, self.idle) = (true, 0);
        } else if self.busy && self.working_seen && !screen.dialog && self.pending.is_empty() {
            self.idle += 1;
            if self.idle >= 3 {
                (self.busy, self.working_seen) = (false, false);
            }
        }
    }

    fn open(&mut self, info: &Watched) -> &mut View {
        self.view.get_or_insert_with(|| View {
            main: Journal::new(PathBuf::new(), &info.cwd),
            agents: Agents::default(),
            read_at: Instant::now(),
            announced: 0,
        })
    }
}

/// Demande en attente côté hook. Abandonnée (hook tué avec la session), elle est retirée.
struct Waiting {
    inner: Arc<Inner>,
    session: String,
    answer: Option<oneshot::Receiver<Option<Value>>>,
}

impl Drop for Waiting {
    fn drop(&mut self) {
        self.answer = None;
        let watch = lock(&self.inner.watches).get(&self.session).cloned();
        let Some(watch) = watch else { return };
        let mut watch = lock(&watch);
        let before = watch.pending.len();
        watch.pending.retain(|pending| !pending.answer.is_closed());
        if watch.pending.len() != before {
            self.inner.sessions.set_waiting(&self.session, !watch.pending.is_empty());
        }
    }
}

impl Inner {
    fn watch(&self, session: &str) -> Arc<Mutex<Watch>> {
        Arc::clone(lock(&self.watches).entry(session.to_owned()).or_default())
    }

    /// La session, si elle tient une conversation.
    fn conversation(&self, session: &str) -> ApiResult<Watched> {
        let info = self.sessions.watched(session).ok_or_else(unknown)?;
        match info.kind {
            SessionKind::Claude | SessionKind::Codex => Ok(info),
            SessionKind::Shell | SessionKind::Assistant => Err(unavailable()),
        }
    }

    fn codex<T>(
        self: &Arc<Self>,
        session: &str,
        info: &Watched,
        with: impl FnOnce(&mut CodexView) -> T,
    ) -> T {
        let watch = self.watch(session);
        let mut watch = lock(&watch);
        let view = follow::open(self, session, &mut watch.codex, info);
        view.read_at = Instant::now();
        with(view)
    }

    /// Les sessions Codex en marche sont suivies même sans lecteur : une demande doit se voir.
    fn follow_codex(self: &Arc<Self>) {
        for session in self.sessions.list() {
            if session.kind != SessionKind::Codex {
                continue;
            }
            let Some(info) = self.sessions.watched(&session.id) else { continue };
            let watch = self.watch(&session.id);
            let mut watch = lock(&watch);
            if info.hub.is_some() && info.conversation_id.is_some() {
                let view = follow::open(self, &session.id, &mut watch.codex, &info);
                let (busy, limited, agents) = lock(&view.thread).work();
                self.sessions.set_work(&session.id, Some(busy), limited, shown(&agents));
            } else {
                if info.hub.is_none() {
                    self.sessions.set_waiting(&session.id, false);
                }
                let forgotten = |view: &CodexView| view.read_at.elapsed() > FORGOTTEN;
                if watch.codex.as_ref().is_some_and(forgotten) {
                    watch.codex = None;
                }
            }
        }
    }

    /// Met à jour le fil, et prévient l'app si quelque chose a changé.
    fn publish(&self, session: &str, watch: &mut Watch, info: &Watched) {
        watch.refresh(info);
        let asked = !watch.pending.is_empty() || self.folder(session).is_some();
        self.sessions.set_waiting(session, asked);
        if let Some(view) = &mut watch.view
            && view.main.thread.revision() != view.announced
        {
            view.announced = view.main.thread.revision();
            self.events.changed(Topic::Chat, Some(session.to_owned()));
        }
        let agents = watch.view.as_ref().map(|view| shown(view.main.thread.agents()));
        // Les hooks le disent même sans lecteur. Une session retrouvée n'a encore rien dit.
        let working = (watch.started || watch.view.is_some()).then_some(watch.busy);
        self.sessions.set_work(session, working, watch.limited, agents.unwrap_or_default());
    }

    /// Ouvre le fil des sessions Claude Code dont un sous-agent travaille sans que personne ne lise :
    /// il se voit dans la barre latérale, même depuis le terminal.
    async fn notice_agents(self: &Arc<Self>) {
        for session in self.sessions.list() {
            if session.kind != SessionKind::Claude {
                continue;
            }
            let Some(info) = self.sessions.watched(&session.id) else { continue };
            if info.hub.is_none() || info.quit {
                continue;
            }
            let path = {
                let watch = self.watch(&session.id);
                let watch = lock(&watch);
                watch.journal_path(&info).filter(|_| watch.view.is_none())
            };
            if path.is_some_and(|path| Agents::stirring(&path, AGENT_STIRRING)) {
                // Fermée entre-temps, la session n'a plus rien à montrer.
                let _ = self.view(&session.id, |_| Ok(())).await;
            }
        }
    }

    /// Ouvre le fil au besoin et l'amène à jour avant de le montrer.
    async fn view<T: Send + 'static>(
        &self,
        id: &str,
        show: impl FnOnce(&mut View) -> ApiResult<T> + Send + 'static,
    ) -> ApiResult<T> {
        let info = self.conversation(id)?;
        let watch = self.watch(id);
        let opening = lock(&watch).view.is_none();
        // Un agent relancé n'a rien entendu : seul l'écran dit si l'outil travaille.
        let seen = if opening { screen(self.sessions.tmux(), id).await } else { None };
        // La première lecture d'une longue conversation ne doit pas retenir les tâches réseau.
        tokio::task::spawn_blocking(move || {
            let mut watch = lock(&watch);
            watch.follow(&info);
            let working = seen.map(|seen| seen.working && info.hub.is_some());
            let before = watch.busy;
            watch.open(&info);
            watch.refresh(&info);
            if let Some(working) = working {
                // Une conversation interrompue avant la fin de son tour n'est pas au travail.
                watch.busy = before || working;
                watch.working_seen |= working;
                watch.refresh(&info);
            }
            let view = watch.open(&info);
            view.read_at = Instant::now();
            show(view)
        })
        .await
        .map_err(|error| ApiError::internal("the conversation could not be read", error))?
    }

    /// À part de `run` : la première lecture d'une longue conversation ne doit pas retarder les autres.
    async fn run_agents(inner: Weak<Self>) {
        loop {
            tokio::time::sleep(AGENTS_EVERY).await;
            let Some(inner) = inner.upgrade() else { return };
            inner.notice_agents().await;
        }
    }

    /// À part aussi : approuver un dossier attend que l'écran se redessine.
    async fn run_folders(inner: Weak<Self>) {
        loop {
            tokio::time::sleep(FOLDERS_EVERY).await;
            let Some(inner) = inner.upgrade() else { return };
            inner.watch_folders().await;
        }
    }

    async fn run(inner: Weak<Self>) {
        for beat in 0_u32.. {
            tokio::time::sleep(TICK).await;
            let Some(inner) = inner.upgrade() else { return };
            if beat.is_multiple_of(SCREEN_EVERY * 2) {
                inner.follow_codex();
            }
            let watches: Vec<_> = lock(&inner.watches)
                .iter()
                .map(|(id, watch)| (id.clone(), Arc::clone(watch)))
                .collect();
            for (id, watch) in watches {
                let Some(info) = inner.sessions.watched(&id) else {
                    lock(&watch).release(|_| true);
                    lock(&inner.watches).remove(&id);
                    continue;
                };
                if info.kind != SessionKind::Claude {
                    continue;
                }
                let looking = beat.is_multiple_of(SCREEN_EVERY) && {
                    let watch = lock(&watch);
                    info.hub.is_some() && (watch.busy || !watch.pending.is_empty())
                };
                let seen = if looking { screen(inner.sessions.tmux(), &id).await } else { None };
                let mut watch = lock(&watch);
                watch.follow(&info);
                if let Some(seen) = seen {
                    watch.look(seen);
                }
                let idle = watch.pending.is_empty()
                    && watch.view.as_ref().is_some_and(|view| {
                        let mut agents = view.main.thread.agents().iter();
                        view.read_at.elapsed() > FORGOTTEN
                            && !agents.any(|agent| agent.state == ToolState::Running)
                    });
                if idle {
                    watch.view = None;
                }
                inner.publish(&id, &mut watch, &info);
            }
        }
    }
}

impl Chats {
    #[must_use]
    pub fn start(
        paths: Paths,
        config: Arc<Config>,
        sessions: Arc<Sessions>,
        events: Events,
    ) -> Self {
        let points = Arc::new(points::Store::new(paths.clone(), Arc::clone(&sessions)));
        let inner = Arc::new(Inner {
            points,
            paths,
            sessions,
            events,
            config,
            watches: Mutex::default(),
            folders: Mutex::default(),
            sending: tokio::sync::Mutex::default(),
            commands: Mutex::default(),
        });
        tokio::spawn(Inner::run(Arc::downgrade(&inner)));
        tokio::spawn(Inner::run_agents(Arc::downgrade(&inner)));
        tokio::spawn(Inner::run_folders(Arc::downgrade(&inner)));
        Self(inner)
    }

    /// États des fichiers gardés avant chaque demande.
    #[must_use]
    pub fn points(&self) -> &Arc<points::Store> {
        &self.0.points
    }

    pub async fn read(&self, id: &str, position: &Position) -> ApiResult<Chat> {
        let position = Position { epoch: position.epoch.clone(), ..*position };
        let info = self.0.conversation(id)?;
        let mut chat = if info.kind == SessionKind::Codex {
            self.0.codex(id, &info, |view| view.page(&position, &info))
        } else {
            self.0.view(id, move |view| Ok(view.main.thread.page(&position))).await?
        };
        if let Some(asked) = self.0.folder(id) {
            chat.state = ChatState::Starting;
            chat.requests.push(asked);
        }
        Ok(chat)
    }

    pub async fn read_agent(&self, id: &str, agent: &str, at: &Position) -> ApiResult<Chat> {
        let position = Position { epoch: at.epoch.clone(), ..*at };
        let info = self.0.conversation(id)?;
        if info.kind == SessionKind::Codex {
            let follower = self.0.codex(id, &info, |view| view.follower.clone());
            let follower = follower
                .ok_or_else(|| ApiError::not_found("agent_not_found", "unknown sub-agent"))?;
            return follower.0.read_agent(agent, &position).await;
        }
        let agent = agent.to_owned();
        self.0
            .view(id, move |view| {
                let state = view.main.thread.state();
                let listed = view.main.thread.page(&Position::default()).agents;
                let running =
                    listed.iter().any(|one| one.id == agent && one.state == ToolState::Running);
                let found = view.agents.0.get_mut(&agent);
                let found = found
                    .ok_or_else(|| ApiError::not_found("agent_not_found", "unknown sub-agent"))?;
                let thread = &mut found.journal.thread;
                thread.set_state(state);
                thread.set_busy(running);
                Ok(thread.page(&position))
            })
            .await
    }

    /// `images` : identifiants d'images déjà déposées pour cette session.
    pub async fn send(&self, id: &str, text: &str, images: &[String]) -> ApiResult<()> {
        let info = self.0.conversation(id)?;
        if info.hub.is_none() {
            return Err(interrupted());
        }
        if info.quit {
            return Err(quit());
        }
        let images = images::find(&self.0.paths, id, images)?;
        let alone = !images.is_empty() && text.trim().is_empty();
        let text = if alone { String::new() } else { pasteable(text)? };
        let _turn = self.0.sending.lock().await;
        if info.kind == SessionKind::Codex {
            let (follower, asked) = self.0.codex(id, &info, |view| {
                (view.follower.clone(), !lock(&view.thread).requests().is_empty())
            });
            if asked {
                return Err(pending_request());
            }
            let follower = follower.ok_or_else(starting)?;
            self.keep_point(id, &text).await;
            return match follower.0.send(&text, &images).await? {
                Outgoing::Turn => Ok(()),
                Outgoing::Terminal => self.paste(id, &info, &text, &images).await,
            };
        }
        let watch = self.0.watch(id);
        let not_started = {
            let mut watch = lock(&watch);
            watch.follow(&info);
            if !watch.pending.is_empty() {
                return Err(pending_request());
            }
            info.hooks && !watch.started && !info.started && watch.journal_path(&info).is_none()
        };
        // Entrée approuverait le dossier à la place de l'utilisateur.
        if not_started {
            return Err(starting());
        }
        if screen(self.0.sessions.tmux(), id).await.is_some_and(|screen| screen.dialog) {
            return Err(pending_request());
        }
        self.keep_point(id, &text).await;
        self.paste(id, &info, &text, &images).await
    }

    /// L'état des fichiers juste avant que la demande parte, sans la retenir s'il tarde ou échoue.
    async fn keep_point(&self, id: &str, text: &str) {
        self.0.points.before(id, Some(text), points::BEFORE_SEND).await;
        self.0.points.sending(id, text);
    }

    /// Saisit le texte dans le terminal, comme un collage suivi d'Entrée. L'outil joint une image
    /// quand son chemin arrive seul dans un collage ; après le texte, qui peut commencer par « / ».
    async fn paste(
        &self,
        id: &str,
        info: &Watched,
        text: &str,
        images: &[String],
    ) -> ApiResult<()> {
        let failed = || ApiError::internal("the message could not be sent", "tmux");
        let server = self.0.sessions.tmux().ok_or_else(failed)?;
        if info.hub.as_ref().is_none_or(|hub| hub.ended().is_some()) {
            return Err(interrupted());
        }
        // Dans un shell, le message serait exécuté comme une commande.
        let held = async || {
            if self.0.sessions.holds_terminal(id).await { Ok(()) } else { Err(quit()) }
        };
        held().await?;
        let target = format!("={id}:");
        let buffer = format!("relay-{id}");
        for part in std::iter::once(text).chain(images.iter().map(String::as_str)) {
            if part.is_empty() {
                continue;
            }
            tmux(server, &["set-buffer", "-b", &buffer, "--", part]).await.ok_or_else(failed)?;
            let paste = ["paste-buffer", "-p", "-d", "-b", &buffer, "-t", &target];
            tmux(server, &paste).await.ok_or_else(failed)?;
            tokio::time::sleep(PASTE_PAUSE).await;
            held().await?;
        }
        tmux(server, &["send-keys", "-t", &target, "Enter"]).await.ok_or_else(failed)?;
        Ok(())
    }

    pub async fn interrupt(&self, id: &str) -> ApiResult<()> {
        let info = self.0.conversation(id)?;
        if info.quit {
            return Err(quit());
        }
        if info.hub.is_none() {
            return Err(interrupted());
        }
        if info.kind == SessionKind::Codex {
            let follower = self.0.codex(id, &info, |view| view.follower.clone());
            return follower.ok_or_else(starting)?.0.interrupt().await;
        }
        let server = self.0.sessions.tmux();
        let seen = screen(server, id).await.unwrap_or_default();
        let watch = self.0.watch(id);
        let busy = {
            let watch = lock(&watch);
            watch.busy || !watch.pending.is_empty()
        };
        // Au repos, deux Échap ouvriraient le retour en arrière.
        if let Some(server) = server.filter(|_| busy || seen.working || seen.dialog) {
            tmux(server, &["send-keys", "-t", &format!("={id}:"), "Escape"])
                .await
                .ok_or_else(|| ApiError::internal("the tool could not be stopped", "tmux"))?;
        }
        Ok(())
    }

    pub async fn reply(&self, id: &str, request: &str, reply: ChatReply) -> ApiResult<()> {
        let info = self.0.conversation(id)?;
        if self.0.folder(id).is_some_and(|asked| asked.id == request) {
            return self.0.reply_folder(id, &info, reply).await;
        }
        if info.kind == SessionKind::Codex {
            if info.quit {
                return Err(closed());
            }
            let follower = self.0.codex(id, &info, |view| view.follower.clone());
            return follower.ok_or_else(closed)?.0.reply(request, reply).await;
        }
        let watch = self.0.watch(id);
        let mut watch = lock(&watch);
        watch.follow(&info);
        watch.refresh(&info);
        let index = watch.pending.iter().position(|pending| pending.request.id == request);
        let index = index.ok_or_else(closed)?;
        let pending = &watch.pending[index];
        let decision = pending.asked.decide(&pending.request.content, reply)?;
        let sent = watch.pending.remove(index).answer.send(Some(decision));
        self.0.publish(id, &mut watch, &info);
        sent.map_err(|_| closed())
    }

    pub async fn commands(&self, id: &str) -> ApiResult<Vec<ChatCommand>> {
        let info = self.0.conversation(id)?;
        if info.kind == SessionKind::Codex {
            let follower = self.0.codex(id, &info, |view| view.follower.clone());
            return match follower {
                Some(follower) => follower.0.commands().await,
                None => Ok(Vec::new()),
            };
        }
        let Some(config_dir) = info.config_dir else { return Ok(Vec::new()) };
        let key = (config_dir.clone(), info.cwd.clone());
        if let Some((at, commands)) = lock(&self.0.commands).get(&key)
            && at.elapsed() < COMMANDS_KEPT
        {
            return Ok(commands.clone());
        }
        let Some(program) = tools::find(ToolId::Claude, &self.0.paths.home) else {
            return Ok(Vec::new());
        };
        let environment = (config_dir != self.0.paths.home.join(".claude"))
            .then(|| ("CLAUDE_CONFIG_DIR".to_owned(), config_dir.to_string_lossy().into_owned()));
        let listed = claude::commands::list(&program.path, &info.cwd, environment).await;
        let Some(commands) = listed else { return Ok(Vec::new()) };
        lock(&self.0.commands).insert(key, (Instant::now(), commands.clone()));
        Ok(commands)
    }

    /// Ce que `relay-agent hook` rapporte. Pour une demande, ne revient qu'avec la décision ; `None`
    /// laisse le terminal décider.
    pub async fn hook(&self, call: HookCall) -> Option<Value> {
        let HookCall { session, id, retry, input } = call;
        let info = self.0.conversation(&session).ok();
        let info = info.filter(|info| info.kind == SessionKind::Claude && info.hooks)?;
        let event = input["hook_event_name"].as_str()?;
        let agent = input["agent_id"].as_str().map(str::to_owned);
        // Tapée au terminal : l'outil attend la réponse de son hook avant de se mettre au travail.
        if event == "UserPromptSubmit" && agent.is_none() {
            let prompt = input["prompt"].as_str();
            if !self.0.points.heard(&session, prompt) {
                self.0.points.before(&session, prompt, points::BEFORE_HOOK).await;
            }
        }
        let watch = self.0.watch(&session);
        let waiting = {
            let mut watch = lock(&watch);
            watch.follow(&info);
            if agent.is_none()
                && let Some(path) = input["transcript_path"].as_str()
            {
                watch.transcript = Some(path.into());
            }
            if !watch.started {
                watch.started = true;
                self.0.sessions.mark_started(&session);
            }
            let main = |pending: &Pending| pending.request.agent_id.is_none();
            let waiting = match event {
                // Après un compactage, le tour continue.
                "SessionStart" if input["source"] != "compact" => {
                    watch.release(|_| true);
                    watch.live.clear();
                    (watch.busy, watch.limited) = (false, false);
                    None
                }
                "UserPromptSubmit" if agent.is_none() => {
                    watch.release(main);
                    (watch.busy, watch.limited) = (true, false);
                    None
                }
                "Stop" | "StopFailure" if agent.is_none() => {
                    watch.limited = event == "StopFailure" && input["error"] == "rate_limit";
                    // La dernière réponse doit être lue avant d'effacer le texte provisoire.
                    watch.refresh(&info);
                    watch.release(main);
                    watch.busy = false;
                    None
                }
                "MessageDisplay" if agent.is_none() => {
                    show(&mut watch, &input);
                    None
                }
                hook::PERMISSION => {
                    let asked = Asked::read(&input)?;
                    let (answer, receiver) = oneshot::channel();
                    let request = ChatRequest {
                        id: id.clone(),
                        at_ms: now_ms(),
                        agent_id: agent.clone(),
                        content: asked.content(&info.cwd),
                    };
                    watch.pending.retain(|pending| pending.request.id != id);
                    watch.open(&info);
                    watch.pending.push(Pending {
                        request,
                        asked,
                        call: None,
                        seen: false,
                        missed: 0,
                        retry,
                        answer,
                    });
                    watch.busy = true;
                    Some(receiver)
                }
                _ => None,
            };
            if watch.view.is_some() {
                self.0.publish(&session, &mut watch, &info);
            } else {
                // Fil oublié : l'app, si elle l'affiche encore, doit le relire.
                self.0.events.changed(Topic::Chat, Some(session.clone()));
            }
            waiting
        };
        let mut waiting = Waiting { inner: Arc::clone(&self.0), session, answer: Some(waiting?) };
        waiting.answer.as_mut()?.await.ok()?
    }
}

/// Ajoute les lignes affichées à la réponse en cours.
fn show(watch: &mut Watch, input: &Value) {
    let (Some(message), Some(index), Some(delta)) =
        (input["message_id"].as_str(), input["index"].as_u64(), input["delta"].as_str())
    else {
        return;
    };
    if !watch.live.iter().any(|live| live.message == message) {
        watch.live.push(Live { message: message.to_owned(), ..Live::default() });
    }
    let done = input["final"] == true;
    if let Some(live) = watch.live.iter_mut().find(|live| live.message == message) {
        live.parts.insert(index, delta.to_owned());
        live.done |= done;
    }
    watch.busy |= !done;
}
