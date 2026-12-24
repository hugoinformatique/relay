//! Fil en mémoire : chaque changement porte une révision, pour n'envoyer que la suite.

use std::collections::{BTreeMap, HashMap};

use relay_protocol::chat::{Chat, ChatAgent, ChatContent, ChatItem, ChatRequest, ChatState};

use super::Position;
use crate::util::random_hex;

/// Éléments envoyés d'un coup.
const PAGE: usize = 150;
/// Suppressions retenues ; au-delà, l'app relit tout.
const REMEMBERED: usize = 64;

#[derive(Debug)]
struct Stored {
    id: String,
    at_ms: Option<i64>,
    content: ChatContent,
    revision: u64,
}

#[derive(Debug)]
pub struct Thread {
    epoch: String,
    revision: u64,
    next: u64,
    items: BTreeMap<u64, Stored>,
    orders: HashMap<String, u64>,
    removed: Vec<(u64, String)>,
    /// Révision la plus ancienne dont la suite est encore connue.
    oldest: u64,
    state: ChatState,
    busy: bool,
    limited: bool,
    requests: Vec<ChatRequest>,
    agents: Vec<ChatAgent>,
}

impl Default for Thread {
    fn default() -> Self {
        Self {
            // Sans hasard, une app qui se reconnecte pourrait seulement relire tout le fil.
            epoch: random_hex(8).unwrap_or_default(),
            revision: 1,
            next: 1,
            items: BTreeMap::new(),
            orders: HashMap::new(),
            removed: Vec::new(),
            oldest: 0,
            state: ChatState::Starting,
            busy: false,
            limited: false,
            requests: Vec::new(),
            agents: Vec::new(),
        }
    }
}

impl Thread {
    /// Repart d'un fil vide : conversation effacée ou remplacée.
    pub fn reset(&mut self) {
        let Self { state, busy, limited, .. } = *self;
        *self = Self { state, busy, limited, ..Self::default() };
    }

    /// Ajoute l'élément à la fin, ou remplace son contenu à la même place.
    pub fn put(&mut self, id: &str, at_ms: Option<i64>, content: ChatContent) {
        let order = self.orders.get(id).copied();
        if let Some(stored) = order.and_then(|order| self.items.get_mut(&order)) {
            if stored.content != content {
                self.revision += 1;
                (stored.content, stored.revision) = (content, self.revision);
            }
            return;
        }
        self.revision += 1;
        self.orders.insert(id.to_owned(), self.next);
        let stored = Stored { id: id.to_owned(), at_ms, content, revision: self.revision };
        self.items.insert(self.next, stored);
        self.next += 1;
    }

    #[must_use]
    pub fn get(&self, id: &str) -> Option<&ChatContent> {
        Some(&self.items.get(self.orders.get(id)?)?.content)
    }

    pub fn remove(&mut self, id: &str) {
        let Some(order) = self.orders.remove(id) else { return };
        self.items.remove(&order);
        self.revision += 1;
        self.removed.push((self.revision, id.to_owned()));
        if self.removed.len() > REMEMBERED {
            self.oldest = self.removed.remove(0).0;
        }
    }

    pub fn set_state(&mut self, state: ChatState) {
        if self.state != state {
            (self.state, self.revision) = (state, self.revision + 1);
        }
    }

    pub fn set_busy(&mut self, busy: bool) {
        if self.busy != busy {
            (self.busy, self.revision) = (busy, self.revision + 1);
        }
    }

    /// Le dernier tour s'est arrêté sur la limite du compte. L'app l'apprend par la session.
    pub fn set_limited(&mut self, limited: bool) {
        self.limited = limited;
    }

    pub fn set_requests(&mut self, requests: Vec<ChatRequest>) {
        if self.requests != requests {
            (self.requests, self.revision) = (requests, self.revision + 1);
        }
    }

    pub fn set_agents(&mut self, agents: Vec<ChatAgent>) {
        if self.agents != agents {
            (self.agents, self.revision) = (agents, self.revision + 1);
        }
    }

    #[must_use]
    pub fn agents(&self) -> &[ChatAgent] {
        &self.agents
    }

    /// Ce que fait l'outil : au travail ou non, arrêté par une limite ou non, et ses sous-agents.
    #[must_use]
    pub fn work(&self) -> (bool, bool, Vec<ChatAgent>) {
        (self.busy, self.limited, self.agents.clone())
    }

    #[must_use]
    pub fn state(&self) -> ChatState {
        self.state
    }

    #[must_use]
    pub fn busy(&self) -> bool {
        self.busy
    }

    #[must_use]
    pub fn requests(&self) -> &[ChatRequest] {
        &self.requests
    }

    /// Change à chaque modification : sert à savoir s'il faut prévenir l'app.
    #[must_use]
    pub fn revision(&self) -> u64 {
        self.revision
    }

    #[must_use]
    pub fn page(&self, position: &Position) -> Chat {
        let item = |(order, stored): (&u64, &Stored)| ChatItem {
            id: stored.id.clone(),
            order: *order,
            at_ms: stored.at_ms,
            content: stored.content.clone(),
        };
        let same = position.epoch.as_deref() == Some(self.epoch.as_str());
        let since =
            position.since.filter(|since| same && *since >= self.oldest && *since <= self.revision);
        let last = |end: u64| {
            let mut items: Vec<_> = self.items.range(..end).rev().take(PAGE).map(item).collect();
            items.reverse();
            items
        };
        let (full, items) = match (position.before.filter(|_| same), since) {
            (Some(before), _) => (false, last(before)),
            (None, Some(since)) => {
                let changed = self.items.iter().filter(|(_, stored)| stored.revision > since);
                (false, changed.map(item).collect())
            }
            (None, None) => (true, last(u64::MAX)),
        };
        let first = items.first().map(|item| item.order);
        let earlier = |first| self.items.range(..first).next().is_some();
        Chat {
            state: self.state,
            epoch: self.epoch.clone(),
            revision: self.revision,
            full,
            // Ne vaut que pour une page : la suite d'un fil ne dit rien de son début.
            has_earlier: since.is_none_or(|_| position.before.is_some())
                && first.is_some_and(earlier),
            items,
            removed: since.map_or_else(Vec::new, |since| {
                let after = self.removed.iter().filter(|(revision, _)| *revision > since);
                after.map(|(_, id)| id.clone()).collect()
            }),
            busy: self.busy,
            requests: self.requests.clone(),
            agents: self.agents.clone(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn text(text: &str) -> ChatContent {
        ChatContent::Assistant { text: text.to_owned(), streaming: false }
    }

    fn after(chat: &Chat) -> Position {
        Position { epoch: Some(chat.epoch.clone()), since: Some(chat.revision), before: None }
    }

    fn ids(chat: &Chat) -> Vec<&str> {
        chat.items.iter().map(|item| item.id.as_str()).collect()
    }

    #[test]
    fn only_what_changed_is_sent() {
        let mut thread = Thread::default();
        thread.put("a", None, text("un"));
        thread.put("b", None, text("deux"));
        let first = thread.page(&Position::default());
        assert!(first.full && !first.has_earlier);
        assert_eq!(ids(&first), ["a", "b"]);

        assert!(thread.page(&after(&first)).items.is_empty());
        thread.put("a", None, text("un"));
        assert_eq!(thread.revision(), first.revision, "un contenu identique ne change rien");
        thread.put("a", None, text("un, complété"));
        thread.remove("b");
        thread.set_busy(true);
        let next = thread.page(&after(&first));
        assert!(!next.full && next.busy);
        assert_eq!((ids(&next), next.items[0].order), (vec!["a"], first.items[0].order));
        assert_eq!(next.removed, ["b"]);
    }

    #[test]
    fn another_epoch_or_a_forgotten_past_sends_everything() {
        let mut thread = Thread::default();
        thread.put("a", None, text("un"));
        let first = thread.page(&Position::default());
        thread.reset();
        thread.put("c", None, text("trois"));
        let next = thread.page(&after(&first));
        assert!(next.full && next.epoch != first.epoch);
        assert_eq!(ids(&next), ["c"]);

        for index in 0..=REMEMBERED {
            thread.put(&format!("x{index}"), None, text("bref"));
            thread.remove(&format!("x{index}"));
        }
        assert!(thread.page(&after(&next)).full);
    }

    #[test]
    fn earlier_items_come_by_page() {
        let mut thread = Thread::default();
        for index in 0..PAGE + 10 {
            thread.put(&index.to_string(), None, text("ligne"));
        }
        let last = thread.page(&Position::default());
        assert!(last.has_earlier && last.items.len() == PAGE);
        let before = Position { before: Some(last.items[0].order), ..after(&last) };
        let earlier = thread.page(&before);
        assert!(!earlier.full && !earlier.has_earlier);
        assert_eq!((earlier.items.len(), earlier.items[0].id.as_str()), (10, "0"));
    }
}
