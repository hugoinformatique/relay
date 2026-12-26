//! Fil d'une session Codex. Le terminal de Codex est client d'un service local ; l'agent en est un
//! second : il lit la même conversation, et sa réponse à une demande referme le dialogue du terminal.

pub mod bridge;
mod commands;
mod items;
mod state;
#[cfg(test)]
mod tests;

use std::collections::VecDeque;
use std::path::PathBuf;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use futures_util::{SinkExt, StreamExt};
use relay_protocol::chat::{Chat, ChatCommand, ChatReply, ChatState, ToolState};
use serde_json::{Value, json};
use tokio::net::UnixStream;
use tokio::sync::{mpsc, oneshot};
use tokio::time::{Instant, timeout};
use tokio_tungstenite::WebSocketStream;
use tokio_tungstenite::tungstenite::Message;
use tokio_tungstenite::tungstenite::protocol::WebSocketConfig;

pub use commands::{Outgoing, route};
pub use items::said;

use self::items::str_of;
use self::state::{Conversation, ReplyError};
use super::Position;
use super::thread::Thread;
use crate::error::{ApiError, ApiResult};

const SOCKET: &str = "app-server-control/app-server-control.sock";
const CALL_TIMEOUT: Duration = Duration::from_secs(20);
const RETRY: Duration = Duration::from_secs(1);
const RETRY_TOO_OLD: Duration = Duration::from_secs(30);
/// Délai minimal entre deux avis de changement, pendant qu'un texte arrive.
const COALESCE: Duration = Duration::from_millis(80);
const PAGE: u32 = 200;
/// Éléments repris au plus dans l'historique.
const HISTORY: usize = 1000;
const MAX_MESSAGE: usize = 64 * 1024 * 1024;

type Reply<T> = oneshot::Sender<ApiResult<T>>;

enum Ask {
    /// Texte, puis chemins des images jointes.
    Send(String, Vec<String>, Reply<()>),
    Interrupt(Reply<()>),
    Answer(String, ChatReply, Reply<()>),
    Commands(Reply<Vec<ChatCommand>>),
    ReadAgent(String, Position, Reply<Chat>),
}

impl Ask {
    fn refuse(self) {
        let error = || not_ready();
        match self {
            Self::Send(_, _, reply) | Self::Interrupt(reply) => drop(reply.send(Err(error()))),
            Self::Answer(_, _, reply) => drop(reply.send(Err(closed()))),
            // Sans le service, les commandes intégrées restent connues.
            Self::Commands(reply) => drop(reply.send(Ok(commands::list(Vec::new())))),
            Self::ReadAgent(_, _, reply) => drop(reply.send(Err(error()))),
        }
    }
}

fn not_ready() -> ApiError {
    ApiError::conflict("chat_not_ready", "codex is not ready yet")
}

fn closed() -> ApiError {
    ApiError::conflict("request_closed", "this request has already been answered")
}

/// Suit une conversation tant qu'on le garde.
pub struct Codex {
    asks: mpsc::Sender<Ask>,
    task: tokio::task::AbortHandle,
}

impl Drop for Codex {
    fn drop(&mut self) {
        self.task.abort();
    }
}

impl Codex {
    /// `config_dir` : le `CODEX_HOME` du compte. `changed` est appelé après chaque changement du
    /// fil ou d'un sous-agent.
    pub fn follow(
        config_dir: PathBuf,
        conversation_id: String,
        cwd: PathBuf,
        thread: Arc<Mutex<Thread>>,
        changed: impl Fn() + Send + Sync + 'static,
    ) -> Self {
        let (asks, receiver) = mpsc::channel(16);
        let follower = Follower {
            socket: config_dir.join(SOCKET),
            conversation: Conversation::new(conversation_id, cwd),
            thread,
            changed: Box::new(changed),
            seen: 0,
        };
        let task = tokio::spawn(follower.run(receiver)).abort_handle();
        Self { asks, task }
    }

    async fn ask<T>(&self, ask: impl FnOnce(Reply<T>) -> Ask) -> ApiResult<T> {
        let (sender, receiver) = oneshot::channel();
        self.asks.send(ask(sender)).await.map_err(|_| not_ready())?;
        receiver.await.map_err(|_| not_ready())?
    }

    /// `Outgoing::Terminal` : rien n'a été envoyé, le texte est à saisir dans le terminal.
    pub async fn send(&self, text: &str, images: &[String]) -> ApiResult<Outgoing> {
        if route(text) == Outgoing::Terminal {
            return Ok(Outgoing::Terminal);
        }
        self.ask(|reply| Ask::Send(text.to_owned(), images.to_vec(), reply)).await?;
        Ok(Outgoing::Turn)
    }

    pub async fn interrupt(&self) -> ApiResult<()> {
        self.ask(Ask::Interrupt).await
    }

    pub async fn reply(&self, request: &str, reply: ChatReply) -> ApiResult<()> {
        self.ask(|sender| Ask::Answer(request.to_owned(), reply, sender)).await
    }

    pub async fn commands(&self) -> ApiResult<Vec<ChatCommand>> {
        self.ask(Ask::Commands).await
    }

    pub async fn read_agent(&self, agent: &str, position: &Position) -> ApiResult<Chat> {
        let position = Position {
            epoch: position.epoch.clone(),
            since: position.since,
            before: position.before,
        };
        self.ask(|reply| Ask::ReadAgent(agent.to_owned(), position, reply)).await
    }
}

enum Failure {
    /// Liaison perdue ou muette.
    Gone,
    /// Le service a refusé l'appel.
    Refused { code: i64, message: String },
}

impl Failure {
    /// Méthode ou protocole inconnus de cette version.
    fn too_old(&self) -> bool {
        matches!(self, Self::Refused { code, message }
            if *code == -32601 || message.contains("unknown variant") || message.contains("experimentalApi"))
    }

    fn api(self) -> ApiError {
        match self {
            Self::Gone => not_ready(),
            Self::Refused { message, .. } => ApiError::conflict("tool_refused", message),
        }
    }
}

struct Link {
    socket: WebSocketStream<UnixStream>,
    next: u64,
    /// Messages arrivés pendant qu'on attendait une réponse.
    backlog: VecDeque<Value>,
}

impl Link {
    async fn open(path: &std::path::Path) -> Option<Self> {
        let stream = UnixStream::connect(path).await.ok()?;
        let config = WebSocketConfig::default()
            .max_message_size(Some(MAX_MESSAGE))
            .max_frame_size(Some(MAX_MESSAGE));
        let handshake =
            tokio_tungstenite::client_async_with_config("ws://localhost/", stream, Some(config));
        let (socket, _) = timeout(CALL_TIMEOUT, handshake).await.ok()?.ok()?;
        Some(Self { socket, next: 0, backlog: VecDeque::new() })
    }

    async fn greet(&mut self) -> Result<(), Failure> {
        let hello = json!({
            "clientInfo": {"name": "relay", "title": "Relay", "version": crate::app::VERSION},
            "capabilities": {"experimentalApi": true},
        });
        self.call("initialize", hello).await?;
        self.write(&json!({"method": "initialized"})).await
    }

    /// Le service a cette conversation en mémoire.
    async fn loaded(&mut self, conversation: &str) -> Result<bool, Failure> {
        let mut cursor = Value::Null;
        loop {
            let page = self.call("thread/loaded/list", json!({ "cursor": cursor })).await?;
            let ids = page.get("data").and_then(Value::as_array);
            if ids.into_iter().flatten().any(|id| id.as_str() == Some(conversation)) {
                return Ok(true);
            }
            match page.get("nextCursor") {
                Some(next) if next.is_string() => cursor = next.clone(),
                _ => return Ok(false),
            }
        }
    }

    async fn write(&mut self, message: &Value) -> Result<(), Failure> {
        let message = Message::text(message.to_string());
        self.socket.send(message).await.map_err(|_| Failure::Gone)
    }

    /// Le prochain message JSON. Sans perte si l'attente est abandonnée.
    async fn read(&mut self) -> Result<Value, Failure> {
        loop {
            match self.socket.next().await {
                Some(Ok(Message::Text(text))) => {
                    // Un message illisible est ignoré, pas fatal.
                    if let Ok(value) = serde_json::from_str(&text) {
                        return Ok(value);
                    }
                }
                Some(Ok(Message::Close(_)) | Err(_)) | None => return Err(Failure::Gone),
                Some(Ok(_)) => {}
            }
        }
    }

    async fn call(&mut self, method: &str, params: Value) -> Result<Value, Failure> {
        self.next += 1;
        let id = self.next;
        self.write(&json!({"id": id, "method": method, "params": params})).await?;
        let answer = async {
            loop {
                let mut message = self.read().await?;
                // Une demande du service a aussi un `id`, mais avec une méthode.
                if message.get("method").is_some() {
                    self.backlog.push_back(message);
                } else if message.get("id").and_then(Value::as_u64) == Some(id) {
                    if let Some(error) = message.get("error") {
                        let code = error.get("code").and_then(Value::as_i64).unwrap_or(0);
                        let message = str_of(error, "message").unwrap_or("refused").to_owned();
                        return Err(Failure::Refused { code, message });
                    }
                    return Ok(message.get_mut("result").map(Value::take).unwrap_or_default());
                }
            }
        };
        timeout(CALL_TIMEOUT, answer).await.unwrap_or(Err(Failure::Gone))
    }
}

/// Fait oublier une conversation au service d'un compte, avant que son journal soit remplacé. Il la
/// garde en mémoire bien après le départ du terminal, et reprendrait sans la suite écrite ailleurs.
///
/// Le protocole n'a pas de demande pour cela : l'archiver la décharge, la désarchiver remet son
/// journal en place, inchangé.
pub async fn unload(config_dir: &std::path::Path, conversation: &str) -> Result<(), String> {
    let Some(mut link) = Link::open(&config_dir.join(SOCKET)).await else { return Ok(()) };
    let forget = async {
        link.greet().await?;
        if link.loaded(conversation).await? {
            let thread = json!({ "threadId": conversation });
            link.call("thread/archive", thread.clone()).await?;
            link.call("thread/unarchive", thread).await?;
        }
        Ok(())
    };
    forget.await.map_err(|failure| match failure {
        Failure::Gone => "the Codex service stopped answering".to_owned(),
        Failure::Refused { message, .. } => message,
    })
}

/// Où l'on en est avec la conversation.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Stage {
    /// Le terminal ne l'a pas encore chargée : au mieux, son historique est lu.
    Waiting {
        history: bool,
    },
    /// Chargée, mais encore vide : on peut écrire, pas encore s'abonner.
    Empty,
    Attached,
}

enum End {
    Gone,
    TooOld,
    Dropped,
}

struct Follower {
    socket: PathBuf,
    conversation: Conversation,
    thread: Arc<Mutex<Thread>>,
    changed: Box<dyn Fn() + Send + Sync>,
    /// Somme des révisions au dernier avis.
    seen: u64,
}

fn lock(thread: &Mutex<Thread>) -> MutexGuard<'_, Thread> {
    thread.lock().unwrap_or_else(PoisonError::into_inner)
}

impl Follower {
    async fn run(mut self, mut asks: mpsc::Receiver<Ask>) {
        loop {
            let end = match Link::open(&self.socket).await {
                Some(link) => self.converse(link, &mut asks).await,
                None => End::Gone,
            };
            let (state, delay) = match end {
                End::Gone => (ChatState::Starting, RETRY),
                End::TooOld => (ChatState::ToolTooOld, RETRY_TOO_OLD),
                End::Dropped => return,
            };
            {
                let mut thread = lock(&self.thread);
                self.conversation.disconnected(&mut thread);
                thread.set_state(state);
            }
            self.notify();
            let retry = tokio::time::sleep(delay);
            tokio::pin!(retry);
            loop {
                tokio::select! {
                    () = &mut retry => break,
                    ask = asks.recv() => match ask {
                        Some(ask) => ask.refuse(),
                        None => return,
                    },
                }
            }
        }
    }

    fn revision(&self) -> u64 {
        let children = self.conversation.children.values().map(Thread::revision);
        children.fold(lock(&self.thread).revision(), u64::wrapping_add)
    }

    fn notify(&mut self) {
        let now = self.revision();
        if now != self.seen {
            self.seen = now;
            (self.changed)();
        }
    }

    fn set_state(&self, state: ChatState) {
        lock(&self.thread).set_state(state);
    }

    async fn converse(&mut self, mut link: Link, asks: &mut mpsc::Receiver<Ask>) -> End {
        match link.greet().await {
            Ok(()) => {}
            Err(Failure::Gone) => return End::Gone,
            Err(Failure::Refused { .. }) => return End::TooOld,
        }

        let mut stage = Stage::Waiting { history: false };
        let mut attach_at = Instant::now();
        let mut notified = Instant::now();
        loop {
            if stage != Stage::Attached && Instant::now() >= attach_at {
                match self.attach(&mut link, stage).await {
                    Ok(next) => stage = next,
                    Err(failure) if failure.too_old() => return End::TooOld,
                    Err(Failure::Gone) => return End::Gone,
                    Err(Failure::Refused { code, .. }) => {
                        tracing::debug!(code, "conversation Codex pas encore disponible");
                    }
                }
                attach_at = Instant::now() + RETRY;
            }
            while let Some(message) = link.backlog.pop_front() {
                if let Err(end) = self.receive(&mut link, &mut stage, &message).await {
                    return end;
                }
            }
            let due = self.revision() != self.seen;
            if due && notified.elapsed() >= COALESCE {
                self.notify();
                notified = Instant::now();
            }
            let wake = if due && self.revision() != self.seen {
                notified + COALESCE
            } else if stage == Stage::Attached {
                Instant::now() + Duration::from_secs(3600)
            } else {
                attach_at
            };
            tokio::select! {
                message = link.read() => match message {
                    Ok(message) => link.backlog.push_back(message),
                    Err(_) => return End::Gone,
                },
                ask = asks.recv() => match ask {
                    Some(ask) => {
                        self.serve(&mut link, stage, ask).await;
                        // Un premier message rend la conversation abonnable.
                        if stage != Stage::Attached {
                            attach_at = Instant::now() + Duration::from_millis(200);
                        }
                    }
                    None => return End::Dropped,
                },
                () = tokio::time::sleep_until(wake) => {}
            }
        }
    }

    async fn receive(
        &mut self,
        link: &mut Link,
        stage: &mut Stage,
        message: &Value,
    ) -> Result<(), End> {
        let own = message.get("params").and_then(|params| str_of(params, "threadId"))
            == Some(&self.conversation.id);
        match str_of(message, "method") {
            // Retour en arrière dans le terminal : le fil est à reconstruire.
            Some("thread/reverted") if own => {
                lock(&self.thread).reset();
                self.load_main(link).await.map_err(|_| End::Gone)?;
            }
            Some("thread/closed") if own => *stage = Stage::Waiting { history: true },
            _ => self.conversation.apply(&mut lock(&self.thread), message),
        }
        Ok(())
    }

    /// S'abonne à la conversation, mais seulement une fois chargée par le terminal : la charger
    /// d'ici lui donnerait nos réglages à la place des siens.
    async fn attach(&mut self, link: &mut Link, stage: Stage) -> Result<Stage, Failure> {
        let id = self.conversation.id.clone();
        if !link.loaded(&id).await? {
            self.set_state(ChatState::Starting);
            let Stage::Waiting { history } = stage else {
                return Ok(Stage::Waiting { history: true });
            };
            let history = history || self.load_main(link).await.is_ok();
            return Ok(Stage::Waiting { history });
        }
        let params = json!({"threadId": id, "excludeTurns": true});
        let resumed = match link.call("thread/resume", params).await {
            Ok(resumed) => resumed,
            Err(Failure::Refused { message, .. }) if message.contains("no rollout") => {
                self.set_state(ChatState::Ready);
                return Ok(Stage::Empty);
            }
            Err(failure) => return Err(failure),
        };
        self.load_main(link).await?;
        {
            let status = resumed.get("thread").and_then(|thread| thread.get("status"));
            let active = status.and_then(|status| str_of(status, "type")) == Some("active");
            let mut thread = lock(&self.thread);
            thread.set_busy(active);
            thread.set_state(ChatState::Ready);
        }
        // Les sous-agents encore à l'œuvre redonnent leurs demandes en attente.
        let running: Vec<String> = self
            .conversation
            .agents
            .iter()
            .filter(|agent| agent.state == ToolState::Running)
            .map(|agent| agent.id.clone())
            .collect();
        for agent in running {
            let params = json!({"threadId": agent, "excludeTurns": true});
            match link.call("thread/resume", params).await {
                Ok(_) => self.load_agent(link, &agent).await?,
                Err(Failure::Gone) => return Err(Failure::Gone),
                Err(Failure::Refused { .. }) => {}
            }
        }
        Ok(Stage::Attached)
    }

    /// Les tours et les derniers éléments d'une conversation, du plus ancien au plus récent.
    async fn history(link: &mut Link, id: &str) -> Result<(Vec<Value>, Vec<Value>), Failure> {
        let data = |mut page: Value| match page.get_mut("data").map(Value::take) {
            Some(Value::Array(data)) => data,
            _ => Vec::new(),
        };
        let turns = |view: &str| json!({"threadId": id, "sortDirection": "desc", "limit": PAGE, "itemsView": view});
        let mut entries: Vec<Value> = Vec::new();
        let mut cursor = Value::Null;
        let paged = loop {
            let params = json!({
                "threadId": id, "sortDirection": "desc", "limit": PAGE, "cursor": cursor,
            });
            match link.call("thread/items/list", params).await {
                Ok(page) => {
                    cursor = page.get("nextCursor").cloned().unwrap_or_default();
                    entries.extend(data(page));
                    if !cursor.is_string() || entries.len() >= HISTORY {
                        break true;
                    }
                }
                Err(Failure::Gone) => return Err(Failure::Gone),
                Err(Failure::Refused { .. }) => break false,
            }
        };
        let view = if paged { "notLoaded" } else { "full" };
        let mut turns = data(link.call("thread/turns/list", turns(view)).await?);
        turns.reverse();
        if paged {
            entries.reverse();
        } else {
            // Ancien historique sans pagination par élément : les tours les portent.
            entries = turns
                .iter()
                .flat_map(|turn| {
                    let items = turn.get("items").and_then(Value::as_array);
                    let id = turn.get("id");
                    items.into_iter().flatten().map(move |item| json!({"turnId": id, "item": item}))
                })
                .collect();
        }
        Ok((turns, entries))
    }

    async fn load_main(&mut self, link: &mut Link) -> Result<(), Failure> {
        let id = self.conversation.id.clone();
        let (turns, entries) = Self::history(link, &id).await?;
        let mut thread = lock(&self.thread);
        self.conversation.history(&mut thread, &id, &turns, &entries);
        self.conversation.publish(&mut thread);
        Ok(())
    }

    async fn load_agent(&mut self, link: &mut Link, agent: &str) -> Result<(), Failure> {
        let (turns, entries) = Self::history(link, agent).await?;
        let Some(mut child) = self.conversation.children.remove(agent) else { return Ok(()) };
        self.conversation.history(&mut child, agent, &turns, &entries);
        child.set_state(ChatState::Ready);
        self.conversation.children.insert(agent.to_owned(), child);
        Ok(())
    }

    async fn skills(&self, link: &mut Link) -> Vec<(String, Option<String>, String)> {
        let params = json!({"cwds": [self.conversation.cwd]});
        link.call("skills/list", params).await.map(|r| commands::skills(&r)).unwrap_or_default()
    }

    async fn submit(
        &mut self,
        link: &mut Link,
        stage: Stage,
        text: &str,
        images: &[String],
    ) -> ApiResult<()> {
        if matches!(stage, Stage::Waiting { .. }) {
            return Err(not_ready());
        }
        if !lock(&self.thread).requests().is_empty() {
            return Err(ApiError::conflict("request_pending", "answer the pending request first"));
        }
        let thread_id = self.conversation.id.clone();
        if commands::split(text).is_some_and(|(name, _)| name == "compact") {
            let params = json!({ "threadId": thread_id });
            link.call("thread/compact/start", params).await.map_err(Failure::api)?;
            return Ok(());
        }
        let skills = if text.starts_with('/') || text.contains('$') {
            self.skills(link).await
        } else {
            Vec::new()
        };
        // Pendant un tour, le service ajoute le message à ce tour, comme le terminal.
        let params =
            json!({"threadId": thread_id, "input": commands::input(text, &skills, images)});
        link.call("turn/start", params).await.map_err(Failure::api)?;
        Ok(())
    }

    async fn answer(&mut self, link: &mut Link, request: &str, reply: ChatReply) -> ApiResult<()> {
        let response = {
            let mut thread = lock(&self.thread);
            let response =
                self.conversation.reply(request, reply).map_err(|error| match error {
                    ReplyError::Closed => closed(),
                    ReplyError::Invalid => {
                        ApiError::invalid("invalid_reply", "this answer does not fit the request")
                    }
                })?;
            self.conversation.publish(&mut thread);
            response
        };
        let message = json!({"id": response.rpc, "result": response.result});
        link.write(&message).await.map_err(Failure::api)?;
        if let (Some(text), Some(turn)) = (response.message, &self.conversation.turn) {
            let params = json!({
                "threadId": self.conversation.id,
                "expectedTurnId": turn,
                "input": [{"type": "text", "text": text}],
            });
            link.call("turn/steer", params).await.map_err(Failure::api)?;
        }
        Ok(())
    }

    async fn serve(&mut self, link: &mut Link, stage: Stage, ask: Ask) {
        match ask {
            Ask::Send(text, images, reply) => {
                let _ = reply.send(self.submit(link, stage, &text, &images).await);
            }
            Ask::Interrupt(reply) => {
                let result = match &self.conversation.turn {
                    Some(turn) => {
                        let params = json!({"threadId": self.conversation.id, "turnId": turn});
                        match link.call("turn/interrupt", params).await {
                            // Refus : le tour venait de finir.
                            Ok(_) | Err(Failure::Refused { .. }) => Ok(()),
                            Err(failure) => Err(failure.api()),
                        }
                    }
                    None => Ok(()),
                };
                let _ = reply.send(result);
            }
            Ask::Answer(request, answer, reply) => {
                let _ = reply.send(self.answer(link, &request, answer).await);
            }
            Ask::Commands(reply) => {
                let skills = self.skills(link).await;
                let _ = reply.send(Ok(commands::list(skills)));
            }
            Ask::ReadAgent(agent, position, reply) => {
                let result = if self.conversation.children.contains_key(&agent) {
                    match self.load_agent(link, &agent).await {
                        Ok(()) => self
                            .conversation
                            .children
                            .get(&agent)
                            .map(|child| child.page(&position))
                            .ok_or_else(not_ready),
                        Err(failure) => Err(failure.api()),
                    }
                } else {
                    Err(ApiError::not_found("agent_not_found", "unknown sub-agent"))
                };
                let _ = reply.send(result);
            }
        }
    }
}
