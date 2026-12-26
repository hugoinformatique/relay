//! Sessions Codex : le fil est tenu par `codex::Codex`, qui parle au service de l'outil. Ici, le
//! choix du suivi et ce que l'agent en fait : prévenir l'app, signaler l'attente.

use std::path::PathBuf;
use std::sync::{Arc, Mutex, Weak};
use std::time::Instant;

use relay_protocol::chat::{Chat, ChatState};
use relay_protocol::system::Topic;

use super::codex::Codex;
use super::thread::Thread;
use super::{Inner, Position, lock, shown};
use crate::sessions::Watched;

#[derive(Debug)]
pub(super) struct CodexView {
    pub thread: Arc<Mutex<Thread>>,
    /// Absent tant que la conversation n'est pas connue.
    pub follower: Option<Arc<Follower>>,
    /// Compte et conversation suivis.
    source: Source,
    pub read_at: Instant,
}

type Source = (Option<PathBuf>, Option<String>);

/// `Codex` ne se décrit pas lui-même.
pub(super) struct Follower(pub Codex);

impl std::fmt::Debug for Follower {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str("Codex")
    }
}

impl CodexView {
    pub fn page(&self, position: &Position, info: &Watched) -> Chat {
        let mut chat = lock(&self.thread).page(position);
        // Le service peut survivre au terminal : la session, elle, est bien interrompue.
        if info.hub.is_none() {
            chat.state = ChatState::Interrupted;
            chat.busy = false;
            chat.requests.clear();
        } else if info.quit {
            // Lisible, mais plus aucun terminal ne montrerait ce qu'on y écrit.
            chat.state = ChatState::Closed;
            chat.busy = false;
            chat.requests.clear();
        }
        chat
    }
}

/// Suivi à jour de la session : un autre fil si la conversation a changé, ou si elle continue avec un
/// autre compte. Chacun a son service : l'ancien répondrait encore, aux frais de l'ancien compte.
pub(super) fn open<'a>(
    inner: &Arc<Inner>,
    session: &str,
    slot: &'a mut Option<CodexView>,
    info: &Watched,
) -> &'a mut CodexView {
    let source: Source = (info.config_dir.clone(), info.conversation_id.clone());
    if slot.as_ref().is_some_and(|view| view.source != source) {
        *slot = None;
    }
    slot.get_or_insert_with(|| {
        let thread = Arc::new(Mutex::new(Thread::default()));
        let follower = source.0.clone().zip(source.1.clone()).map(|(config_dir, id)| {
            let changed =
                changed(Arc::downgrade(inner), session.to_owned(), Arc::downgrade(&thread));
            let cwd = info.cwd.clone();
            Arc::new(Follower(Codex::follow(config_dir, id, cwd, Arc::clone(&thread), changed)))
        });
        CodexView { thread, follower, source, read_at: Instant::now() }
    })
}

fn changed(
    inner: Weak<Inner>,
    session: String,
    thread: Weak<Mutex<Thread>>,
) -> impl Fn() + Send + Sync + 'static {
    move || {
        let (Some(inner), Some(thread)) = (inner.upgrade(), thread.upgrade()) else { return };
        let quit = inner.sessions.watched(&session).is_some_and(|info| info.quit);
        let waiting = !quit && !lock(&thread).requests().is_empty();
        inner.sessions.set_waiting(&session, waiting);
        let (busy, limited, agents) = lock(&thread).work();
        inner.sessions.set_work(&session, Some(busy), limited, shown(&agents));
        inner.points.turn(&session, busy);
        inner.events.changed(Topic::Chat, Some(session.clone()));
    }
}
