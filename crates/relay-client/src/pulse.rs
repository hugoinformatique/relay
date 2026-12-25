//! Ce que font les agents en ce moment, tous serveurs confondus : l'icône de la barre de menus en vit,
//! fenêtre ouverte ou non.

use std::collections::{BTreeMap, HashMap, HashSet};

use relay_protocol::chat::ToolState;
use relay_protocol::sessions::{Session, SessionState};
use serde::Serialize;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Mood {
    #[default]
    Idle,
    /// Un agent a fini depuis la dernière visite.
    Done,
    Working,
    /// Une question ou une autorisation attend : passe avant tout le reste.
    Asking,
}

/// Une session à montrer dans le menu.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Line {
    pub server: String,
    pub session: String,
    pub name: String,
    /// Nom du dossier de travail.
    pub folder: String,
    pub mood: Mood,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct Pulse {
    pub mood: Mood,
    /// Les plus pressantes d'abord.
    pub lines: Vec<Line>,
}

#[derive(Debug, Default)]
pub struct Watcher {
    servers: BTreeMap<String, Vec<Session>>,
    /// Sessions qui travaillaient à la dernière lecture.
    busy: HashMap<String, HashSet<String>>,
    finished: HashSet<(String, String)>,
}

fn works(session: &Session) -> bool {
    session.state == SessionState::Running
        && (session.working == Some(true)
            // Entre deux demandes à la suite, rien n'est fini.
            || (session.queued > 0 && session.queue_hold.is_none())
            || session.agents.iter().any(|agent| agent.state == ToolState::Running))
}

impl Watcher {
    /// Nouvelle liste d'un serveur. Rend vrai si un agent vient de finir.
    pub fn read(&mut self, server: &str, sessions: Vec<Session>) -> bool {
        let busy: HashSet<String> = sessions
            .iter()
            .filter(|session| works(session) || session.waiting)
            .map(|session| session.id.clone())
            .collect();
        let before = self.busy.insert(server.to_owned(), busy.clone()).unwrap_or_default();
        let mut ended = false;
        for session in &sessions {
            let key = (server.to_owned(), session.id.clone());
            if busy.contains(&session.id) || session.state != SessionState::Running {
                self.finished.remove(&key);
            } else if before.contains(&session.id) {
                ended |= self.finished.insert(key);
            }
        }
        // Une session fermée n'a plus rien à annoncer.
        self.finished
            .retain(|(on, id)| on != server || sessions.iter().any(|session| session.id == *id));
        self.servers.insert(server.to_owned(), sessions);
        ended
    }

    /// Serveur injoignable : on ne sait plus ce qu'il fait. Ce qui y travaillait n'a pas fini pour autant.
    pub fn lose(&mut self, server: &str) {
        self.servers.remove(server);
    }

    pub fn forget(&mut self, server: &str) {
        self.lose(server);
        self.busy.remove(server);
        self.finished.retain(|(on, _)| on != server);
    }

    /// L'utilisateur est revenu : ce qui a fini est vu.
    pub fn seen(&mut self) {
        self.finished.clear();
    }

    #[must_use]
    pub fn pulse(&self) -> Pulse {
        let mut lines: Vec<Line> = Vec::new();
        for (server, sessions) in &self.servers {
            for session in sessions {
                let key = (server.clone(), session.id.clone());
                let mood = if session.waiting && session.state == SessionState::Running {
                    Mood::Asking
                } else if works(session) {
                    Mood::Working
                } else if self.finished.contains(&key) {
                    Mood::Done
                } else {
                    continue;
                };
                let folder = session.cwd.rsplit('/').find(|part| !part.is_empty());
                lines.push(Line {
                    server: server.clone(),
                    session: session.id.clone(),
                    name: session.title.clone().unwrap_or_else(|| session.name.clone()),
                    folder: folder.unwrap_or("/").to_owned(),
                    mood,
                });
            }
        }
        lines.sort_by_key(|line| std::cmp::Reverse(line.mood));
        Pulse { mood: lines.first().map(|line| line.mood).unwrap_or_default(), lines }
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    fn session(id: &str, working: bool, waiting: bool) -> Session {
        serde_json::from_value(json!({
            "id": id, "name": id, "kind": "claude", "state": "running", "cwd": "/home/camille/atelier",
            "working": working, "waiting": waiting, "cols": 80, "rows": 24, "viewers": 0,
            "created_at_ms": 0,
        }))
        .unwrap()
    }

    fn moods(watcher: &Watcher) -> Vec<(String, Mood)> {
        watcher.pulse().lines.into_iter().map(|line| (line.session, line.mood)).collect()
    }

    #[test]
    fn a_question_comes_first_and_the_end_stays_until_seen() {
        let mut watcher = Watcher::default();
        assert!(
            !watcher.read("a", vec![session("un", true, false), session("deux", false, false)])
        );
        assert_eq!(watcher.pulse().mood, Mood::Working);
        assert_eq!(watcher.pulse().lines[0].folder, "atelier");

        assert!(!watcher.read("a", vec![session("un", true, false), session("deux", true, true)]));
        assert_eq!(moods(&watcher), [("deux".into(), Mood::Asking), ("un".into(), Mood::Working)]);

        assert!(watcher.read("a", vec![session("un", false, false), session("deux", true, false)]));
        assert_eq!(moods(&watcher), [("deux".into(), Mood::Working), ("un".into(), Mood::Done)]);
        // Relire la même liste n'annonce pas la fin une seconde fois.
        assert!(
            !watcher.read("a", vec![session("un", false, false), session("deux", true, false)])
        );
        assert!(
            watcher.read("a", vec![session("un", false, false), session("deux", false, false)])
        );
        assert_eq!(watcher.pulse().mood, Mood::Done);
        watcher.seen();
        assert_eq!(watcher.pulse(), Pulse::default());
    }

    #[test]
    fn a_lost_or_closed_session_never_counts_as_finished() {
        let mut watcher = Watcher::default();
        watcher.read("a", vec![session("un", true, false)]);
        watcher.lose("a");
        assert_eq!(watcher.pulse(), Pulse::default());
        // Le travail a continué pendant la coupure, ou s'est terminé : on le dit au retour.
        assert!(watcher.read("a", vec![session("un", false, false)]));
        assert!(!watcher.read("a", vec![]));
        assert_eq!(watcher.pulse(), Pulse::default());

        let mut interrupted = session("deux", true, false);
        watcher.read("b", vec![interrupted.clone()]);
        interrupted.state = SessionState::Interrupted;
        assert!(!watcher.read("b", vec![interrupted]));
        assert_eq!(watcher.pulse(), Pulse::default());
    }

    #[test]
    fn a_sub_agent_at_work_is_work() {
        let mut one = session("un", false, false);
        one.agents =
            vec![serde_json::from_value(json!({ "id": "x", "state": "running" })).unwrap()];
        let mut watcher = Watcher::default();
        watcher.read("a", vec![one]);
        assert_eq!(watcher.pulse().mood, Mood::Working);
    }
}
