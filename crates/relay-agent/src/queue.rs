//! Demandes à la suite : envoyées une à une, dès que l'outil a fini la précédente, app fermée ou non.
//!
//! Une demande part au plus une fois. Si l'agent s'arrête pendant l'envoi, il ne sait pas si elle est
//! arrivée : la suite attend alors une décision de l'utilisateur.

use std::collections::{BTreeMap, HashSet};
use std::path::PathBuf;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError, Weak};
use std::time::Duration;

use relay_protocol::chat::{Chat, ChatContent, ChatState, NoticeKind, ToolState};
use relay_protocol::queue::{AddToQueue, Queue, QueueHold, QueuedMessage};
use relay_protocol::sessions::SessionKind;
use relay_protocol::system::Topic;
use relay_protocol::usage::RateLimit;
use serde::{Deserialize, Serialize};

use crate::app::App;
use crate::chat::{Position, pasteable};
use crate::error::{ApiError, ApiResult};
use crate::events::Events;
use crate::images;
use crate::paths::Paths;
use crate::sessions::Sessions;
use crate::team;
use crate::util::{create_private_dir, now_ms, random_hex, read_json, write_json};

const TICK: Duration = Duration::from_secs(1);
const MAX_ITEMS: usize = 50;
/// Repos à observer avant l'envoi : l'outil enchaîne parfois de lui-même.
const REST_MS: i64 = 3_000;
/// Au-delà, une demande partie sans que l'outil se mette au travail n'en demandait pas (`/clear`).
const TAKEN_MS: i64 = 20_000;
/// Un sous-agent disparu sans un mot paraît travailler pour toujours : la suite ne l'attend pas plus.
const HELPED_MS: i64 = 30 * 60_000;
/// L'heure annoncée par la limite est arrondie : on laisse passer un peu.
const RENEWED_MS: i64 = 60_000;
/// Sans heure connue, un nouvel essai de temps en temps.
const RETRY_MS: i64 = 30 * 60_000;
const SEND_LIMIT: Duration = Duration::from_secs(60);
/// Un menu ouvert dans le terminal prendrait la demande : nouvel essai une fois ce délai passé.
const MENU_MS: i64 = 10_000;
/// Ce que l'arrêt d'un menu peut laisser dans le fil n'est pas un arrêt demandé par l'utilisateur.
const DISMISSED_MS: i64 = 3_000;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
struct Limit {
    account: Option<String>,
    until_ms: i64,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
struct Line {
    items: Vec<QueuedMessage>,
    #[serde(default)]
    paused: bool,
    #[serde(default)]
    failed: bool,
    /// La première est en train de partir.
    #[serde(default)]
    sending: bool,
    /// L'outil travaille sur une demande de la suite, même si plus rien n'attend derrière elle.
    #[serde(default)]
    running: bool,
    #[serde(default)]
    limit: Option<Limit>,
    /// Dernière décision de l'utilisateur ou dernier envoi : un arrêt plus ancien ne compte plus.
    #[serde(default)]
    touched_ms: i64,
    #[serde(skip)]
    watch: Watch,
}

/// Ce qui se voit d'un battement à l'autre, et ne survit pas à l'agent.
#[derive(Debug, Clone, Default)]
struct Watch {
    epoch: Option<String>,
    since: Option<u64>,
    hold: Option<QueueHold>,
    idle_ms: Option<i64>,
    /// Depuis quand il ne reste que des sous-agents au travail.
    helped_ms: Option<i64>,
    /// Un menu a refusé le dernier envoi.
    menu_ms: Option<i64>,
    /// Dernier envoi, tant que l'outil n'a pas commencé.
    sent_ms: Option<i64>,
}

/// Où en est la session.
#[derive(Debug, Clone)]
struct Facts {
    state: ChatState,
    busy: bool,
    asked: bool,
    /// Des sous-agents travaillent encore.
    helped: bool,
    limited: bool,
    account: Option<String>,
    /// Dernier arrêt demandé par l'utilisateur, ici ou dans le terminal.
    stopped_ms: Option<i64>,
    /// Dernière demande que l'outil a notée.
    heard_ms: Option<i64>,
}

impl Facts {
    fn read(chat: &Chat, limited: bool, account: Option<String>) -> Self {
        let last = |wanted: fn(&ChatContent) -> bool| {
            let items = chat.items.iter().filter(|item| wanted(&item.content));
            items.filter_map(|item| item.at_ms).max()
        };
        Self {
            state: chat.state,
            busy: chat.busy,
            asked: !chat.requests.is_empty(),
            helped: chat.agents.iter().any(|agent| agent.state == ToolState::Running),
            limited,
            account,
            stopped_ms: last(|content| {
                matches!(content, ChatContent::Notice { kind: NoticeKind::Interrupted, .. })
            }),
            heard_ms: last(|content| {
                matches!(
                    content,
                    ChatContent::User { .. }
                        | ChatContent::Notice { kind: NoticeKind::Command, .. }
                )
            }),
        }
    }
}

impl Line {
    /// Regarde la session et dit si la première demande doit partir maintenant.
    fn step(&mut self, facts: &Facts, now: i64) -> bool {
        let rested = self.advance(facts, now);
        if !rested {
            self.watch.idle_ms = None;
            return false;
        }
        now - *self.watch.idle_ms.get_or_insert(now) >= REST_MS
    }

    /// Vrai si rien ne retient la première demande. `hold` dit sinon pourquoi.
    fn advance(&mut self, facts: &Facts, now: i64) -> bool {
        self.watch.hold = None;
        let helped = facts.helped && !facts.busy;
        self.watch.helped_ms = helped.then(|| self.watch.helped_ms.unwrap_or(now));
        if facts.stopped_ms.is_some_and(|at| at > self.touched_ms) {
            self.stop(now);
        }
        if facts.busy {
            self.watch.sent_ms = None;
            // Repris sans attendre : il n'y a plus rien à reprendre.
            if self.limit.take().is_some() {
                self.items.retain(|item| !item.resume);
            }
            self.watch.hold = self.held(facts);
            return false;
        }
        if let Some(sent) = &mut self.watch.sent_ms {
            // Notée, elle a pu être finie entre deux regards : le temps qu'elle commence suffit.
            if facts.heard_ms.is_some_and(|at| at >= *sent) {
                *sent = (*sent).min(now - TAKEN_MS + REST_MS);
            }
            if now - *sent < TAKEN_MS {
                return false;
            }
        }
        self.watch.sent_ms = None;
        if self.limit.as_ref().is_some_and(|limit| limit.account != facts.account) {
            self.limit = None;
        }
        let refused = facts.limited && facts.state == ChatState::Ready && !self.paused;
        if refused && self.limit.is_none() && (self.running || !self.items.is_empty()) {
            self.limit = Some(Limit { account: facts.account.clone(), until_ms: now + RETRY_MS });
            // La demande refusée n'a pas été faite : elle passe avant la suite.
            self.resume(None, now);
        }
        self.running = false;
        self.watch.menu_ms = self.watch.menu_ms.filter(|at| now - at < MENU_MS);
        self.watch.hold = self.held(facts);
        if self.watch.hold.is_some() || self.items.is_empty() {
            return false;
        }
        if let Some(limit) = &self.limit {
            if now < limit.until_ms {
                self.watch.hold = Some(QueueHold::Limit);
                return false;
            }
            // Arrêtés par la même limite, les sous-agents n'ont rien à finir.
            return true;
        }
        let alone = self.watch.helped_ms.is_none_or(|since| now - since >= HELPED_MS);
        facts.state == ChatState::Ready && alone
    }

    /// Ce qui retient la suite, limite mise à part.
    fn held(&self, facts: &Facts) -> Option<QueueHold> {
        if self.items.is_empty() {
            None
        } else if self.paused {
            Some(if self.failed { QueueHold::Failed } else { QueueHold::Paused })
        } else if facts.asked || self.watch.menu_ms.is_some() {
            Some(QueueHold::Question)
        } else if matches!(facts.state, ChatState::Ready | ChatState::Starting) {
            None
        } else {
            Some(QueueHold::Closed)
        }
    }

    /// Arrêt demandé par l'utilisateur : la suite ne part pas dans son dos.
    fn stop(&mut self, now: i64) {
        (self.paused, self.running, self.touched_ms) = (!self.items.is_empty(), false, now);
    }

    /// Met en tête la demande qui reprend le travail arrêté, s'il n'y en a pas déjà une.
    fn resume(&mut self, text: Option<String>, now: i64) {
        if !self.items.iter().any(|item| item.resume) {
            let text = text.unwrap_or_else(|| "Continue".to_owned());
            let id = random_hex(8).unwrap_or_else(|_| format!("resume-{now}"));
            let item = QueuedMessage { id, at_ms: now, text, images: Vec::new(), resume: true };
            self.items.insert(0, item);
        }
    }

    /// Demandes à montrer sous la session, celle qui vient de partir comprise.
    fn count(&self) -> u32 {
        let leaving = usize::from(self.watch.sent_ms.is_some());
        u32::try_from(self.items.len() + leaving).unwrap_or(u32::MAX)
    }

    fn queue(&self) -> Queue {
        let held = self.watch.hold == Some(QueueHold::Limit);
        Queue {
            items: self.items.clone(),
            hold: self.watch.hold,
            resumes_at_ms: self.limit.as_ref().filter(|_| held).map(|limit| limit.until_ms),
        }
    }

    /// Une suite vidée repart de zéro.
    fn settle(&mut self) {
        if self.items.is_empty() {
            (self.paused, self.failed, self.limit, self.watch.hold) = (false, false, None, None);
        } else if !self.paused {
            self.failed = false;
        }
    }

    fn done(&self) -> bool {
        self.items.is_empty() && !self.running && self.watch.sent_ms.is_none()
    }
}

/// Retour du compte, d'après ses fenêtres pleines ; à défaut, d'après la plus entamée.
fn renewal(limits: &[RateLimit]) -> Option<i64> {
    let full = limits.iter().filter(|limit| limit.used_percent >= 99.5);
    let latest = full.filter_map(|limit| limit.resets_at_ms).max();
    latest.or_else(|| {
        let near = limits.iter().filter(|limit| limit.used_percent >= 90.0);
        near.max_by(|left, right| left.used_percent.total_cmp(&right.used_percent))?.resets_at_ms
    })
}

/// Les demandes à la suite de toutes les sessions.
#[derive(Debug)]
pub struct Lines {
    paths: Paths,
    events: Events,
    lines: Mutex<BTreeMap<String, Line>>,
    /// Sessions qu'une tâche regarde déjà.
    looking: Mutex<HashSet<String>>,
}

fn file(paths: &Paths) -> PathBuf {
    paths.state().join("queue.json")
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

fn leaving() -> ApiError {
    ApiError::conflict("queue_sending", "this message is being sent")
}

impl Lines {
    pub fn load(paths: &Paths, events: Events) -> std::io::Result<Self> {
        let mut lines: BTreeMap<String, Line> = read_json(&file(paths))?.unwrap_or_default();
        for line in lines.values_mut() {
            // L'agent s'est arrêté pendant l'envoi : la demande est peut-être arrivée.
            if std::mem::take(&mut line.sending) {
                (line.paused, line.failed) = (true, true);
            }
        }
        let looking = Mutex::default();
        Ok(Self { paths: paths.clone(), events, lines: Mutex::new(lines), looking })
    }

    fn save(&self, lines: &BTreeMap<String, Line>) {
        let kept: BTreeMap<&String, &Line> =
            lines.iter().filter(|(_, line)| line.running || !line.items.is_empty()).collect();
        let state = self.paths.state();
        let written =
            create_private_dir(&state).and_then(|()| write_json(&file(&self.paths), &kept));
        if let Err(error) = written {
            tracing::error!(%error, "queued messages not saved");
        }
    }

    /// Change la suite d'une session, l'enregistre et prévient les apps.
    fn change<T>(
        &self,
        sessions: &Sessions,
        id: &str,
        with: impl FnOnce(&mut Line) -> ApiResult<T>,
    ) -> ApiResult<T> {
        let mut lines = lock(&self.lines);
        let line = lines.entry(id.to_owned()).or_default();
        let before = line.clone();
        let result = with(line);
        line.settle();
        let announced = line.queue() != before.queue();
        // Sous le verrou : une annonce en retard sur la suivante resterait affichée.
        sessions.set_queue(id, line.count(), line.watch.hold);
        let flags =
            |line: &Line| (line.paused, line.failed, line.sending, line.running, line.touched_ms);
        let changed = line.items != before.items
            || flags(line) != flags(&before)
            || line.limit != before.limit;
        if line.done() {
            lines.remove(id);
        }
        if changed {
            self.save(&lines);
        }
        drop(lines);
        if announced {
            self.events.changed(Topic::Chat, Some(id.to_owned()));
        }
        result
    }

    #[must_use]
    pub fn read(&self, id: &str) -> Queue {
        lock(&self.lines).get(id).map(Line::queue).unwrap_or_default()
    }

    pub fn add(&self, app: &App, id: &str, message: AddToQueue) -> ApiResult<Queue> {
        let session = app.sessions.get(id)?;
        if !matches!(session.kind, SessionKind::Claude | SessionKind::Codex) {
            return Err(ApiError::not_found(
                "chat_unavailable",
                "this session has no conversation",
            ));
        }
        images::find(&self.paths, id, &message.images)?;
        let alone = !message.images.is_empty() && message.text.trim().is_empty();
        let text = if alone { String::new() } else { pasteable(&message.text)? };
        let item = random_hex(8).map_err(|error| ApiError::internal("no random numbers", error))?;
        let now = now_ms();
        self.change(&app.sessions, id, |line| {
            if line.items.len() >= MAX_ITEMS {
                return Err(ApiError::conflict("queue_full", "too many messages are waiting"));
            }
            if line.items.is_empty() {
                line.touched_ms = now;
            }
            if message.resume {
                line.resume(Some(text), now);
            } else {
                let images = message.images;
                line.items.push(QueuedMessage {
                    id: item,
                    at_ms: now,
                    text,
                    images,
                    resume: false,
                });
            }
            Ok(line.queue())
        })
    }

    /// Avis de Relay à une session qui dirige une équipe. Ceux qui attendent n'en font qu'un.
    pub fn notify(&self, app: &App, id: &str, text: &str) -> ApiResult<()> {
        app.sessions.get(id)?;
        let joined = self.change(&app.sessions, id, |line| {
            let leaving = line.sending && line.items.len() == 1;
            let last = line.items.last_mut().filter(|last| last.text.starts_with(team::NOTICE));
            let Some(last) = last.filter(|_| !leaving) else { return Ok(false) };
            last.text.push('\n');
            last.text.push_str(text);
            Ok(true)
        })?;
        if !joined {
            let text = format!("{}{text}", team::NOTICE);
            self.add(app, id, AddToQueue { text, images: Vec::new(), resume: false })?;
        }
        Ok(())
    }

    pub fn remove(&self, sessions: &Sessions, id: &str, item: &str) -> ApiResult<Queue> {
        self.change(sessions, id, |line| {
            let index = line.items.iter().position(|one| one.id == item);
            let index = index.ok_or_else(|| {
                ApiError::not_found("queued_message_not_found", "this message is no longer waiting")
            })?;
            if index == 0 && line.sending {
                return Err(leaving());
            }
            line.items.remove(index);
            line.settle();
            Ok(line.queue())
        })
    }

    pub fn set(&self, sessions: &Sessions, id: &str, paused: bool) -> ApiResult<Queue> {
        self.change(sessions, id, |line| {
            if !line.items.is_empty() {
                (line.paused, line.touched_ms) = (paused, now_ms());
                line.settle();
                let hold = if line.failed { QueueHold::Failed } else { QueueHold::Paused };
                line.watch.hold = paused.then_some(hold);
            }
            Ok(line.queue())
        })
    }

    /// L'utilisateur vient d'arrêter l'outil depuis une app.
    pub fn hold_back(&self, sessions: &Sessions, id: &str) {
        let _ = self.change(sessions, id, |line| {
            line.stop(now_ms());
            line.watch.hold = line.paused.then_some(QueueHold::Paused);
            Ok(())
        });
    }

    pub fn forget(&self, id: &str) {
        let mut lines = lock(&self.lines);
        if lines.remove(id).is_some() {
            self.save(&lines);
        }
    }
}

/// Libère la session quand la tâche qui la regarde finit, même mal.
struct Looking(Arc<App>, String);

impl Drop for Looking {
    fn drop(&mut self) {
        lock(&self.0.queue.looking).remove(&self.1);
    }
}

pub async fn watch(app: Weak<App>) {
    loop {
        tokio::time::sleep(TICK).await;
        let Some(app) = app.upgrade() else { return };
        let ids: Vec<String> = lock(&app.queue.lines).keys().cloned().collect();
        for id in ids {
            // Une longue conversation, ou un envoi, ne retarde pas les autres sessions.
            if lock(&app.queue.looking).insert(id.clone()) {
                let looking = Looking(Arc::clone(&app), id);
                tokio::spawn(async move { beat(&looking.0, &looking.1).await });
            }
        }
    }
}

async fn beat(app: &App, id: &str) {
    let queue = &app.queue;
    let position = lock(&queue.lines).get(id).map(|line| Position {
        epoch: line.watch.epoch.clone(),
        since: line.watch.since,
        before: None,
    });
    let Some(position) = position else { return };
    let Ok(chat) = app.chats.read(id, &position).await else {
        if app.sessions.get(id).is_err() {
            queue.forget(id);
        }
        return;
    };
    let Ok(session) = app.sessions.get(id) else { return queue.forget(id) };
    let facts = Facts::read(&chat, session.limited, session.account_id.clone());
    let account = app.session_account(session.kind, session.account_id.as_deref()).ok().flatten();
    let renewal =
        account.filter(|_| facts.limited).and_then(|account| renewal(&app.usage.limits(&account)));

    let next = queue.change(&app.sessions, id, |line| {
        (line.watch.epoch, line.watch.since) = (Some(chat.epoch), Some(chat.revision));
        let mut ready = line.step(&facts, now_ms());
        if let (Some(limit), Some(at)) = (&mut line.limit, renewal) {
            limit.until_ms = at + RENEWED_MS;
            ready &= now_ms() >= limit.until_ms;
        }
        line.sending = ready;
        Ok(line.items.first().filter(|_| ready).cloned().map(|item| (item, line.limit.is_some())))
    });
    if let Ok(Some((item, limited))) = next {
        deliver(app, id, item, limited).await;
    }
}

async fn deliver(app: &App, id: &str, item: QueuedMessage, limited: bool) {
    let now = now_ms();
    let sending = app.chats.send(id, &item.text, &item.images);
    let sent = tokio::time::timeout(SEND_LIMIT, sending).await;
    let code = match &sent {
        Ok(Ok(())) => None,
        Ok(Err(error)) => Some(error.code),
        Err(_) => Some("too_slow"),
    };
    // Après une limite, l'outil laisse parfois un menu ouvert, qui prendrait la demande.
    let menu = limited && code == Some("request_pending");
    if menu {
        let _ = app.chats.interrupt(id).await;
    }
    let _ = app.queue.change(&app.sessions, id, |line| {
        line.sending = false;
        match code {
            None => {
                line.items.retain(|one| one.id != item.id);
                line.limit = None;
                (line.running, line.touched_ms, line.watch.sent_ms) = (true, now, Some(now));
            }
            Some(
                "session_starting" | "request_pending" | "session_interrupted" | "tool_closed",
            ) => {
                if menu {
                    line.touched_ms = now_ms() + DISMISSED_MS;
                } else if code == Some("request_pending") {
                    line.watch.menu_ms = Some(now);
                    line.watch.hold = Some(QueueHold::Question);
                }
            }
            Some(code) => {
                tracing::warn!(code, session = id, "queued message not sent");
                (line.paused, line.failed) = (true, true);
                line.watch.hold = Some(QueueHold::Failed);
            }
        }
        Ok(())
    });
}

#[cfg(test)]
mod tests;
