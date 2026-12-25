use super::*;

const START: i64 = 1_000_000;

fn item(id: &str) -> QueuedMessage {
    let (id, text) = (id.to_owned(), format!("Demande {id}"));
    QueuedMessage { id, at_ms: START, text, images: Vec::new(), resume: false }
}

fn line(ids: &[&str]) -> Line {
    Line { items: ids.iter().map(|id| item(id)).collect(), touched_ms: START, ..Line::default() }
}

fn idle() -> Facts {
    Facts {
        state: ChatState::Ready,
        busy: false,
        asked: false,
        helped: false,
        limited: false,
        account: Some("a".to_owned()),
        stopped_ms: None,
        heard_ms: None,
    }
}

/// Laisse passer le temps, une seconde à la fois, jusqu'à l'envoi.
fn wait(line: &mut Line, facts: &Facts, from: i64, seconds: i64) -> Option<i64> {
    (0..=seconds).map(|second| from + second * 1000).find(|now| line.step(facts, *now))
}

/// Ce que fait `deliver` quand l'envoi réussit.
fn sent(line: &mut Line, now: i64) {
    line.items.remove(0);
    line.limit = None;
    (line.running, line.touched_ms, line.watch.sent_ms) = (true, now, Some(now));
}

#[test]
fn the_next_message_leaves_once_the_tool_has_rested() {
    let mut line = line(&["1", "2"]);
    let busy = Facts { busy: true, ..idle() };
    assert_eq!(wait(&mut line, &busy, START, 60), None);
    assert_eq!(line.watch.hold, None);
    // Un répit d'une seconde entre deux étapes n'est pas une fin.
    assert_eq!(wait(&mut line, &idle(), START + 61_000, 1), None);
    assert_eq!(wait(&mut line, &busy, START + 63_000, 1), None);
    assert_eq!(wait(&mut line, &idle(), START + 65_000, 60), Some(START + 65_000 + REST_MS));

    // Partie, elle compte encore tant que l'outil n'a pas commencé, et la suivante l'attend.
    let now = START + 70_000;
    sent(&mut line, now);
    assert_eq!(line.count(), 2);
    assert_eq!(wait(&mut line, &idle(), now, 15), None);
    assert!(!line.step(&busy, now + 16_000));
    assert_eq!((line.count(), wait(&mut line, &idle(), now + 17_000, 10)), (1, Some(now + 20_000)));
}

#[test]
fn a_command_without_work_does_not_block_the_next_one() {
    let mut line = line(&["1", "2"]);
    sent(&mut line, START);
    assert_eq!(wait(&mut line, &idle(), START, 60), Some(START + TAKEN_MS + REST_MS));

    // Notée par l'outil, elle n'a plus besoin d'être vue au travail.
    let mut line = self::line(&["1", "2"]);
    sent(&mut line, START);
    let heard = Facts { heard_ms: Some(START + 200), ..idle() };
    assert_eq!(wait(&mut line, &heard, START, 60), Some(START + 2 * REST_MS));
}

#[test]
fn it_waits_for_sub_agents_but_not_forever() {
    let helped = Facts { helped: true, ..idle() };
    let mut line = line(&["1"]);
    assert_eq!(wait(&mut line, &helped, START, 600), None);
    // La réponse de l'outil au travail d'un sous-agent relance l'attente.
    line.step(&Facts { busy: true, ..helped.clone() }, START + 601_000);
    let from = START + 602_000;
    assert_eq!(wait(&mut line, &helped, from, 3_600), Some(from + HELPED_MS + REST_MS));
}

#[test]
fn it_says_what_holds_it() {
    let hold = |facts: Facts| {
        let mut line = line(&["1"]);
        assert_eq!(wait(&mut line, &facts, START, 30), None);
        line.watch.hold
    };
    assert_eq!(hold(Facts { asked: true, busy: true, ..idle() }), Some(QueueHold::Question));
    assert_eq!(hold(Facts { asked: true, ..idle() }), Some(QueueHold::Question));
    for state in [ChatState::Closed, ChatState::Interrupted, ChatState::ReadOnly] {
        assert_eq!(hold(Facts { state, ..idle() }), Some(QueueHold::Closed));
    }
    assert_eq!(hold(Facts { state: ChatState::Starting, ..idle() }), None);
    assert_eq!(hold(Facts { helped: true, ..idle() }), None);
}

#[test]
fn a_menu_left_open_in_the_terminal_holds_it() {
    let mut line = line(&["1"]);
    line.watch.menu_ms = Some(START);
    assert!(!line.step(&idle(), START + 1_000));
    assert_eq!(line.watch.hold, Some(QueueHold::Question));
    assert_eq!(wait(&mut line, &idle(), START, 60), Some(START + MENU_MS + REST_MS));
}

#[test]
fn stopping_the_tool_pauses_what_follows() {
    let mut paused = line(&["1"]);
    let stopped = Facts { stopped_ms: Some(START + 5_000), ..idle() };
    assert_eq!(wait(&mut paused, &stopped, START + 5_000, 60), None);
    assert_eq!((paused.paused, paused.watch.hold), (true, Some(QueueHold::Paused)));
    // Reprise : le même arrêt ne compte plus.
    (paused.paused, paused.touched_ms) = (false, START + 70_000);
    assert!(wait(&mut paused, &stopped, START + 70_000, 5).is_some());

    // Un arrêt d'avant la première demande n'a rien à voir avec elle.
    let before = Facts { stopped_ms: Some(START - 1), ..idle() };
    assert!(wait(&mut line(&["1"]), &before, START, 5).is_some());
}

#[test]
fn the_limit_resumes_the_refused_work_first() {
    let mut line = line(&["1"]);
    let limited = Facts { limited: true, ..idle() };
    assert_eq!(wait(&mut line, &limited, START, 5), None);
    assert_eq!(line.watch.hold, Some(QueueHold::Limit));
    assert_eq!((line.items.len(), line.items[0].resume, line.items[1].id.as_str()), (2, true, "1"));
    // Retirée par l'utilisateur, elle ne revient pas d'elle-même.
    line.items.remove(0);
    assert!(!line.step(&limited, START + 6_000));
    assert_eq!(line.items.len(), 1);

    let at = line.limit.as_ref().unwrap().until_ms;
    assert_eq!(line.queue().resumes_at_ms, Some(at));
    assert_eq!(wait(&mut line, &limited, at, 10), Some(at + REST_MS));
}

#[test]
fn the_last_message_resumes_too() {
    let mut line = line(&["1"]);
    sent(&mut line, START);
    line.step(&Facts { busy: true, ..idle() }, START + 1_000);
    assert!(!line.done());
    line.step(&Facts { limited: true, ..idle() }, START + 9_000);
    assert_eq!((line.items.len(), line.items[0].resume), (1, true));

    // Repris à la main avant l'heure, il n'y a plus rien à reprendre.
    line.step(&Facts { busy: true, limited: true, ..idle() }, START + 20_000);
    assert_eq!((line.items.len(), line.limit.is_some()), (0, false));

    let mut finished = self::line(&["1"]);
    sent(&mut finished, START);
    finished.step(&Facts { busy: true, ..idle() }, START + 1_000);
    finished.step(&idle(), START + 9_000);
    assert!(finished.done());
}

#[test]
fn another_account_does_not_wait() {
    let mut line = line(&["1"]);
    line.step(&Facts { limited: true, ..idle() }, START);
    let other = Facts { account: Some("b".to_owned()), ..idle() };
    assert_eq!(wait(&mut line, &other, START + 1_000, 10), Some(START + 1_000 + REST_MS));
    assert!(line.items[0].resume, "le travail arrêté passe toujours en premier");
}

#[test]
fn the_account_comes_back_with_its_full_windows() {
    let window = |used_percent, resets_at_ms| RateLimit {
        window_minutes: 300,
        used_percent,
        resets_at_ms: Some(resets_at_ms),
    };
    assert_eq!(renewal(&[window(100.0, 5), window(83.0, 9)]), Some(5));
    assert_eq!(renewal(&[window(100.0, 5), window(100.0, 9)]), Some(9));
    // Pas encore à jour : la plus entamée est la plus probable.
    assert_eq!(renewal(&[window(97.0, 5), window(92.0, 9)]), Some(5));
    assert_eq!(renewal(&[window(40.0, 5)]), None);
}

#[test]
fn a_message_cut_short_by_a_restart_is_not_sent_twice() {
    let dir = tempfile::tempdir().unwrap();
    let paths = Paths::at(dir.path());
    let lines = Lines::load(&paths, Events::default()).unwrap();
    let mut saved = line(&["1", "2"]);
    saved.sending = true;
    lines.save(&BTreeMap::from([("r-1".to_owned(), saved)]));

    let again = Lines::load(&paths, Events::default()).unwrap();
    let mut found = lock(&again.lines).get("r-1").cloned().unwrap();
    assert_eq!(wait(&mut found, &idle(), START, 60), None);
    assert_eq!((found.items.len(), found.watch.hold), (2, Some(QueueHold::Failed)));
}
