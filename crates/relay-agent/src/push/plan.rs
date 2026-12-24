//! Quoi envoyer, et quand. Aucune horloge ni réseau ici : tout se teste.
//!
//! Une seule activité par iPhone, pour tous les agents du serveur. iOS n'accorde qu'un petit nombre
//! d'envois pressés : ils sont réservés à ce qui change vraiment, le reste attend quinze secondes.

use std::collections::HashSet;
use std::hash::{DefaultHasher, Hash, Hasher};

use relay_protocol::live::{Live, LiveMood};
use relay_protocol::push::PushPreferences;

use crate::live::Reading;

/// Une demande réglée aussitôt sur le Mac ne fait pas vibrer le téléphone.
pub const ASK_GRACE_MS: i64 = 3_000;
/// Un travail plus court ne mérite pas d'activité, ni qu'on annonce sa fin.
const WORTH_MS: i64 = 20_000;
const PROGRESS_EVERY_MS: i64 = 15_000;
/// Sans nouvelle depuis ce délai, iOS grise l'activité : on l'entretient avant.
const HEARTBEAT_MS: i64 = 8 * 60_000;
pub const STALE_MS: i64 = 20 * 60_000;
/// Après la dernière fin, l'île reste un moment : souvent, une autre demande suit.
const LINGER_MS: i64 = 2 * 60_000;
pub const DISMISS_MS: i64 = 30 * 60_000;
/// iOS arrête toute activité après huit heures.
const OLD_MS: i64 = 7 * 3_600_000 + 45 * 60_000;
/// L'app, réveillée, a ce délai pour rendre le jeton de l'activité lancée.
const START_ANSWER_MS: i64 = 60_000;
/// Un lancement resté sans réponse n'est pas retenté tout de suite : les activités s'empileraient.
const START_RETRY_MS: i64 = 30 * 60_000;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Note {
    Asks,
    Done(String),
    Limited(String),
    /// Lancement discret, sans son.
    Working,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Step {
    Start(Note),
    Update {
        urgent: bool,
        note: Option<Note>,
    },
    End {
        dismiss_at_ms: i64,
    },
    Alert(Note),
    /// Retire du téléphone les notifications de demandes réglées ailleurs.
    Withdraw(Vec<String>),
}

/// Ce que l'appareil peut recevoir.
#[derive(Debug, Clone, Copy)]
pub struct Reach {
    pub preferences: PushPreferences,
    pub alerts: bool,
    pub start: bool,
    /// Début de l'activité dont le jeton est connu.
    pub activity: Option<i64>,
}

/// Ce qui a déjà été dit à un appareil.
#[derive(Debug, Default)]
pub struct Memory {
    primed: bool,
    asked: HashSet<String>,
    /// Demandes montrées par une notification ordinaire, à retirer une fois réglées.
    posted: HashSet<String>,
    ended: HashSet<(String, i64)>,
    pressing: Option<u64>,
    detail: Option<u64>,
    sent_at_ms: i64,
    quiet_since_ms: Option<i64>,
    started_at_ms: Option<i64>,
}

fn digest(value: impl Hash) -> u64 {
    let mut hasher = DefaultHasher::new();
    value.hash(&mut hasher);
    hasher.finish()
}

/// Ce qui mérite d'arriver tout de suite.
fn pressing(live: &Live) -> u64 {
    let moods: Vec<_> = live.lines.iter().map(|line| (&line.session, line.mood)).collect();
    let ask = live.ask.as_ref().map(|ask| (&ask.request, ask.others));
    digest((live.working, live.waiting, moods, ask))
}

/// Tout ce qui se voit, hormis l'heure du relevé.
fn detail(live: &Live) -> u64 {
    digest(serde_json::to_string(&Live { at_ms: 0, ..live.clone() }).unwrap_or_default())
}

impl Memory {
    /// L'activité est finie ou perdue : la suivante repart de rien.
    pub fn forget_activity(&mut self) {
        (self.pressing, self.detail, self.quiet_since_ms) = (None, None, None);
    }

    /// L'app vient de rendre le jeton attendu, ou en montre une nouvelle.
    pub fn activity_known(&mut self) {
        self.started_at_ms = None;
        self.forget_activity();
    }

    fn news(&mut self, reading: &Reading, wants: PushPreferences, now: i64) -> Option<Note> {
        let fresh = |asked: &HashSet<String>, id: &String, at: i64| {
            !asked.contains(id) && now - at >= ASK_GRACE_MS
        };
        let asks: Vec<String> = reading
            .asks
            .iter()
            .filter(|ask| fresh(&self.asked, &ask.request, ask.at_ms))
            .map(|ask| ask.request.clone())
            .collect();
        let news = !asks.is_empty();
        self.asked.extend(asks);
        self.asked.retain(|id| reading.asks.iter().any(|ask| ask.request == *id));

        let mut ends = Vec::new();
        for line in &reading.live.lines {
            if !matches!(line.mood, LiveMood::Done | LiveMood::Limited) {
                continue;
            }
            let new = self.ended.insert((line.session.clone(), line.since_ms));
            let note = match line.mood {
                LiveMood::Limited if wants.limits => Note::Limited(line.name.clone()),
                LiveMood::Done if wants.done && line.worked_ms.is_some_and(|ms| ms >= WORTH_MS) => {
                    Note::Done(line.name.clone())
                }
                _ => continue,
            };
            if new && self.primed {
                ends.push(note);
            }
        }
        let shown = |(id, since): &(String, i64)| {
            reading.live.lines.iter().any(|line| line.session == *id && line.since_ms == *since)
        };
        self.ended.retain(shown);
        self.primed = true;
        if news && wants.asks { Some(Note::Asks) } else { ends.into_iter().next() }
    }

    /// Prochains envois. Les considérer comme faits : un envoi perdu se rattrape au suivant.
    pub fn next(&mut self, reading: &Reading, reach: Reach, now: i64) -> Vec<Step> {
        let live = &reading.live;
        let mut steps = Vec::new();
        let settled: Vec<String> = self
            .posted
            .extract_if(|id| !reading.asks.iter().any(|ask| ask.request == *id))
            .collect();
        if !settled.is_empty() && reach.alerts {
            steps.push(Step::Withdraw(settled));
        }
        let note = self.news(reading, reach.preferences, now);
        let active = live.working + live.waiting > 0;

        let Some(started_at) = reach.activity.filter(|_| reach.preferences.activity) else {
            let waiting = self.started_at_ms.map(|at| now - at);
            let awaited = waiting.is_some_and(|ms| ms < START_ANSWER_MS);
            let may_start = reach.start
                && reach.preferences.activity
                && waiting.is_none_or(|ms| ms >= START_RETRY_MS);
            let long = live
                .lines
                .iter()
                .any(|line| line.mood == LiveMood::Working && now - line.since_ms >= WORTH_MS);
            if may_start && active && (note == Some(Note::Asks) || long) {
                self.started_at_ms = Some(now);
                steps.push(Step::Start(note.unwrap_or(Note::Working)));
            } else if let Some(note) = note.filter(|_| reach.alerts)
                // L'activité lancée à l'instant montre déjà l'état du moment.
                && !(awaited && note == Note::Asks && live.waiting == 0)
            {
                if note == Note::Asks {
                    self.posted.extend(reading.asks.iter().map(|ask| ask.request.clone()));
                }
                steps.push(Step::Alert(note));
            }
            return steps;
        };

        if now - started_at >= OLD_MS {
            self.forget_activity();
            steps.push(Step::End { dismiss_at_ms: now });
            return steps;
        }
        let (press, all) = (Some(pressing(live)), Some(detail(live)));
        if active {
            self.quiet_since_ms = None;
        } else {
            let since = *self.quiet_since_ms.get_or_insert(now);
            if now - since >= LINGER_MS && note.is_none() {
                self.forget_activity();
                steps.push(Step::End { dismiss_at_ms: now + DISMISS_MS });
                return steps;
            }
        }
        let urgent = note.is_some() || press != self.pressing;
        let elapsed = now - self.sent_at_ms;
        let progress = all != self.detail && elapsed >= PROGRESS_EVERY_MS;
        if urgent || progress || (active && elapsed >= HEARTBEAT_MS) {
            (self.pressing, self.detail, self.sent_at_ms) = (press, all, now);
            steps.push(Step::Update { urgent, note });
        }
        steps
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use relay_protocol::live::{LiveAsk, LiveAskContent, LiveLine, LiveTasks};
    use relay_protocol::sessions::SessionKind;

    const REACH: Reach = Reach {
        preferences: PushPreferences { activity: true, asks: true, done: true, limits: true },
        alerts: true,
        start: true,
        activity: None,
    };

    fn line(id: &str, mood: LiveMood, since_ms: i64, worked_ms: Option<i64>) -> LiveLine {
        LiveLine {
            session: id.into(),
            name: id.into(),
            folder: None,
            kind: SessionKind::Claude,
            assistant: None,
            mood,
            since_ms,
            step: None,
            tasks: None,
            agents: 0,
            worked_ms,
        }
    }

    fn reading(lines: Vec<LiveLine>, asks: &[(&str, i64)]) -> Reading {
        let of =
            |mood| u32::try_from(lines.iter().filter(|line| line.mood == mood).count()).unwrap();
        let ask = |(id, at_ms): &(&str, i64)| LiveAsk {
            session: "a".into(),
            request: (*id).into(),
            at_ms: *at_ms,
            content: LiveAskContent::Folder { path: "/x".into(), choices: Vec::new() },
            others: 0,
        };
        let asks: Vec<LiveAsk> = asks.iter().map(ask).collect();
        let live = Live {
            at_ms: 0,
            server: "vps".into(),
            working: of(LiveMood::Working),
            waiting: of(LiveMood::Asking),
            lines,
            more: 0,
            ask: asks.first().cloned(),
        };
        Reading { live, asks }
    }

    fn working(since: i64) -> Reading {
        reading(vec![line("a", LiveMood::Working, since, None)], &[])
    }

    fn asking(at: i64) -> Reading {
        reading(vec![line("a", LiveMood::Asking, at, None)], &[("r", at)])
    }

    fn done(at: i64, worked: i64) -> Reading {
        reading(vec![line("a", LiveMood::Done, at, Some(worked))], &[])
    }

    #[test]
    fn a_short_work_starts_nothing_and_a_long_one_starts_once() {
        let mut memory = Memory::default();
        assert_eq!(memory.next(&working(0), REACH, 5_000), []);
        assert_eq!(memory.next(&working(0), REACH, 20_000), [Step::Start(Note::Working)]);
        assert_eq!(memory.next(&working(0), REACH, 40_000), []);
    }

    #[test]
    fn a_question_starts_the_activity_after_the_grace() {
        let mut memory = Memory::default();
        assert_eq!(memory.next(&asking(0), REACH, 1_000), []);
        assert_eq!(memory.next(&asking(0), REACH, 3_000), [Step::Start(Note::Asks)]);
        // Réglée sur le Mac pendant le délai : rien ne sonne.
        let mut memory = Memory::default();
        assert_eq!(memory.next(&asking(0), REACH, 1_000), []);
        assert_eq!(memory.next(&working(0), REACH, 4_000), []);
    }

    #[test]
    fn a_lost_start_falls_back_to_plain_notifications_then_withdraws_them() {
        let mut memory = Memory::default();
        memory.next(&working(0), REACH, 20_000);
        let steps = memory.next(&asking(100_000), REACH, 104_000);
        assert_eq!(steps, [Step::Alert(Note::Asks)]);
        assert_eq!(memory.next(&asking(100_000), REACH, 105_000), []);
        let steps = memory.next(&working(100_000), REACH, 106_000);
        assert_eq!(steps, [Step::Withdraw(vec!["r".into()])]);
    }

    #[test]
    fn the_activity_is_told_at_once_what_matters_and_the_rest_in_time() {
        let reach = Reach { activity: Some(0), ..REACH };
        let mut memory = Memory::default();
        let update = |urgent, note| Step::Update { urgent, note };
        assert_eq!(memory.next(&working(0), reach, 1_000), [update(true, None)]);
        assert_eq!(memory.next(&working(0), reach, 2_000), []);
        let mut moved = working(0);
        moved.live.lines[0].tasks = Some(LiveTasks { done: 1, total: 3, current: None });
        assert_eq!(memory.next(&moved, reach, 5_000), []);
        assert_eq!(memory.next(&moved, reach, 16_000), [update(false, None)]);
        assert_eq!(memory.next(&asking(20_000), reach, 20_500), [update(true, None)]);
        assert_eq!(memory.next(&asking(20_000), reach, 23_000), [update(true, Some(Note::Asks))]);
        let steps = memory.next(&working(0), reach, 23_000 + 1_000);
        assert_eq!(steps, [update(true, None)]);
        assert_eq!(memory.next(&working(0), reach, 24_000 + HEARTBEAT_MS), [update(false, None)]);
    }

    #[test]
    fn an_end_is_announced_then_the_activity_leaves() {
        let reach = Reach { activity: Some(0), ..REACH };
        let mut memory = Memory::default();
        memory.next(&working(0), reach, 1_000);
        let note = Some(Note::Done("a".into()));
        let steps = memory.next(&done(60_000, 59_000), reach, 60_000);
        assert_eq!(steps, [Step::Update { urgent: true, note }]);
        assert_eq!(memory.next(&done(60_000, 59_000), reach, 100_000), []);
        let at = 60_000 + LINGER_MS;
        let steps = memory.next(&done(60_000, 59_000), reach, at);
        assert_eq!(steps, [Step::End { dismiss_at_ms: at + DISMISS_MS }]);
    }

    #[test]
    fn old_news_and_short_works_stay_silent() {
        let quiet = Reach { start: false, ..REACH };
        // Fin déjà là quand l'agent démarre.
        assert_eq!(Memory::default().next(&done(0, 90_000), quiet, 1_000), []);
        let mut memory = Memory::default();
        memory.next(&working(0), quiet, 0);
        assert_eq!(memory.next(&done(9_000, 9_000), quiet, 9_000), []);
        memory.next(&working(10_000), quiet, 10_000);
        let steps = memory.next(&done(90_000, 80_000), quiet, 90_000);
        assert_eq!(steps, [Step::Alert(Note::Done("a".into()))]);
    }

    #[test]
    fn an_activity_near_eight_hours_is_replaced() {
        let mut memory = Memory::default();
        let reach = Reach { activity: Some(0), ..REACH };
        assert_eq!(memory.next(&working(0), reach, OLD_MS), [Step::End { dismiss_at_ms: OLD_MS }]);
        assert_eq!(memory.next(&working(0), REACH, OLD_MS + 1), [Step::Start(Note::Working)]);
    }

    #[test]
    fn refused_kinds_are_never_sent() {
        let nothing = PushPreferences { activity: false, asks: false, done: false, limits: false };
        let reach = Reach { preferences: nothing, activity: Some(0), ..REACH };
        let mut memory = Memory::default();
        for (reading, now) in
            [(asking(0), 9_000), (working(0), 60_000), (done(61_000, 60_000), 61_000)]
        {
            assert_eq!(memory.next(&reading, reach, now), []);
        }
    }
}
