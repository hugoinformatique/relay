#![allow(clippy::unwrap_used)]

use relay_protocol::routines::Weekday;

use super::*;

const HOUR: i64 = 60 * 60_000;

fn ms(text: &str) -> i64 {
    text.parse::<jiff::Timestamp>().unwrap().as_millisecond()
}

fn paris(rhythm: &Rhythm, after: &str) -> Option<String> {
    let zone = TimeZone::get("Europe/Paris").unwrap();
    let at = clock::next_after(rhythm, &zone, ms(after))?;
    Some(jiff::Timestamp::from_millisecond(at).unwrap().to_string())
}

fn daily(at: &str) -> Rhythm {
    use Weekday::{Friday, Monday, Saturday, Sunday, Thursday, Tuesday, Wednesday};
    let days = vec![Monday, Tuesday, Wednesday, Thursday, Friday, Saturday, Sunday];
    Rhythm::Weekly { days, at: at.to_owned() }
}

fn monthly(day: u8) -> Rhythm {
    Rhythm::Monthly { day, at: "09:00".to_owned() }
}

#[track_caller]
fn follows(rhythm: &Rhythm, after: &str, expected: &str) {
    assert_eq!(paris(rhythm, after).as_deref(), Some(expected), "après {after}");
}

#[test]
fn the_hour_that_march_skips_passes_right_after_the_jump() {
    let rhythm = daily("02:30");
    follows(&rhythm, "2026-03-28T00:00:00Z", "2026-03-28T01:30:00Z");
    // Le 29, 2 h devient 3 h, soit 01:00 UTC.
    follows(&rhythm, "2026-03-28T01:30:00Z", "2026-03-29T01:00:00Z");
    follows(&rhythm, "2026-03-29T01:00:00Z", "2026-03-30T00:30:00Z");
}

#[test]
fn the_hour_that_october_repeats_passes_once() {
    let rhythm = daily("02:30");
    follows(&rhythm, "2026-10-24T22:00:00Z", "2026-10-25T00:30:00Z");
    // La seconde 2 h 30, à 01:30 UTC, ne compte pas.
    follows(&rhythm, "2026-10-25T00:30:00Z", "2026-10-26T01:30:00Z");
}

#[test]
fn a_short_month_passes_on_its_last_day() {
    follows(&monthly(31), "2026-01-31T08:00:00Z", "2026-02-28T08:00:00Z");
    follows(&monthly(31), "2026-02-28T08:00:00Z", "2026-03-31T07:00:00Z");
    follows(&monthly(31), "2026-03-31T07:00:00Z", "2026-04-30T07:00:00Z");
    follows(&monthly(29), "2028-02-01T00:00:00Z", "2028-02-29T08:00:00Z");
    follows(&monthly(30), "2028-02-01T00:00:00Z", "2028-02-29T08:00:00Z");
    follows(&monthly(1), "2026-12-01T08:00:00Z", "2027-01-01T08:00:00Z");
}

#[test]
fn a_week_passes_on_its_days_in_the_zone_of_the_task() {
    let days = vec![Weekday::Monday, Weekday::Friday];
    let rhythm = Rhythm::Weekly { days, at: "00:15".to_owned() };
    // Le vendredi 2 janvier à Paris commence le jeudi soir en UTC.
    follows(&rhythm, "2026-01-01T12:00:00Z", "2026-01-01T23:15:00Z");
    follows(&rhythm, "2026-01-01T23:15:00Z", "2026-01-04T23:15:00Z");
    let single = Rhythm::Weekly { days: vec![Weekday::Sunday], at: "08:00".to_owned() };
    follows(&single, "2026-01-04T07:00:00Z", "2026-01-11T07:00:00Z");
}

#[test]
fn a_single_date_passes_once_and_times_are_strict() {
    let once = Rhythm::Once { at_ms: ms("2026-05-01T10:00:00Z") };
    follows(&once, "2026-05-01T09:00:00Z", "2026-05-01T10:00:00Z");
    assert_eq!(paris(&once, "2026-05-01T10:00:00Z"), None);
    assert!(clock::time("23:59").is_some());
    for wrong in ["24:00", "9:00", "09:60", "09:00:00", "+9:00", ""] {
        assert!(clock::time(wrong).is_none(), "{wrong}");
    }
}

fn task(rhythm: Rhythm, next: &str) -> Task {
    Task {
        id: "t".to_owned(),
        settings: RoutineSettings {
            name: "Veille".to_owned(),
            text: "Regarde".to_owned(),
            kind: SessionKind::Claude,
            cwd: "/".to_owned(),
            account_id: None,
            copy: false,
            rhythm,
            timezone: "Europe/Paris".to_owned(),
            enabled: true,
        },
        next_at_ms: Some(ms(next)),
        created_at_ms: 0,
        copy: None,
        runs: Vec::new(),
    }
}

fn last(task: &Task) -> (RoutineOutcome, Option<&str>) {
    (task.runs[0].outcome, task.runs[0].reason.as_deref())
}

#[test]
fn an_hour_of_delay_still_leaves_and_more_is_noted_once() {
    let next = "2026-06-01T07:00:00Z";
    let mut late = task(daily("09:00"), next);
    assert_eq!(late.due("a", ms(next) - 1), None);
    assert_eq!(late.due("a", ms(next) + HOUR), Some(true));
    assert_eq!(late.next_at_ms, Some(ms("2026-06-02T07:00:00Z")));

    // Une semaine éteint : un seul passage manqué, pas sept.
    let mut off = task(daily("09:00"), next);
    assert_eq!(off.due("a", ms("2026-06-08T12:00:00Z")), Some(false));
    assert_eq!(last(&off), (RoutineOutcome::Skipped, Some("server_off")));
    assert_eq!(off.runs[0].at_ms, ms(next));
    assert_eq!(off.next_at_ms, Some(ms("2026-06-09T07:00:00Z")));
    assert_eq!(off.due("b", ms("2026-06-08T12:00:01Z")), None);

    // Rallumé peu après l'heure du jour : celui d'aujourd'hui part encore.
    let mut back = task(daily("09:00"), next);
    let now = ms("2026-06-08T07:20:00Z");
    assert_eq!(back.due("a", now), Some(false));
    assert_eq!(back.due("b", now + 1000), Some(true));
    assert_eq!(back.runs.len(), 2);
}

#[test]
fn a_run_that_lasts_is_neither_doubled_nor_forgotten() {
    let mut busy = task(daily("09:00"), "2026-06-01T07:00:00Z");
    assert_eq!(busy.due("premier", ms("2026-06-01T07:00:00Z")), Some(true));
    for day in 0..30 {
        let now = busy.next_at_ms.unwrap();
        assert_eq!(busy.due(&day.to_string(), now), Some(false));
        assert_eq!(last(&busy), (RoutineOutcome::Skipped, Some("still_running")));
    }
    assert_eq!(busy.runs.len(), KEPT_RUNS);
    assert_eq!(busy.runs.last().unwrap().id, "premier");
}

#[test]
fn a_single_date_stops_the_task() {
    let at = "2026-06-01T07:00:00Z";
    let mut once = task(Rhythm::Once { at_ms: ms(at) }, at);
    assert_eq!(once.due("a", ms(at)), Some(true));
    assert_eq!((once.settings.enabled, once.next_at_ms), (false, None));
}

fn facts() -> Facts {
    Facts {
        interrupted: false,
        state: ChatState::Ready,
        busy: false,
        asked: false,
        limited: false,
        queued: 0,
        hold: None,
        helped: false,
        heard: true,
        stopped: false,
        errored: false,
        summary: Some("Fait".to_owned()),
    }
}

/// Suit un passage lancé à 0, avec les mêmes faits, jusqu'à `until`.
fn after(facts: &Facts, until: i64) -> (RoutineOutcome, Option<String>) {
    let mut run = task(daily("09:00"), "2026-06-01T07:00:00Z");
    run.due("a", ms("2026-06-01T07:00:00Z"));
    let mut run = run.runs.remove(0);
    run.at_ms = 0;
    let mut still = None;
    follow(&mut run, facts, &mut still, 0);
    follow(&mut run, facts, &mut still, until);
    (run.outcome, run.reason)
}

#[test]
fn a_run_is_done_once_the_tool_has_rested() {
    let done = facts();
    assert_eq!(after(&done, REST_MS - 1).0, RoutineOutcome::Running);
    assert_eq!(after(&done, REST_MS).0, RoutineOutcome::Done);
    let helped = Facts { helped: true, ..facts() };
    assert_eq!(after(&helped, REST_MS).0, RoutineOutcome::Running);
    assert_eq!(after(&helped, HELPED_MS).0, RoutineOutcome::Done);
    for working in [Facts { busy: true, ..facts() }, Facts { queued: 1, ..facts() }] {
        assert_eq!(after(&working, HELPED_MS).0, RoutineOutcome::Running);
    }
}

#[test]
fn what_holds_a_run_is_told_and_what_breaks_it_has_a_code() {
    use RoutineOutcome::{Failed, Limited, Running, Waiting};
    let asked = Facts { asked: true, busy: true, ..facts() };
    assert_eq!(after(&asked, HELPED_MS).0, Waiting);
    for limited in [
        Facts { limited: true, ..facts() },
        Facts { hold: Some(QueueHold::Limit), queued: 1, ..facts() },
    ] {
        assert_eq!(after(&limited, HELPED_MS).0, Limited);
    }
    let starting = Facts { state: ChatState::Starting, queued: 1, ..facts() };
    assert_eq!(after(&starting, STARTING_MS - 1).0, Running);
    assert_eq!(after(&starting, STARTING_MS).0, Waiting);
    for (broken, code) in [
        (Facts { interrupted: true, ..facts() }, "session_interrupted"),
        (Facts { state: ChatState::Closed, ..facts() }, "tool_closed"),
        (Facts { hold: Some(QueueHold::Failed), queued: 1, ..facts() }, "send_failed"),
        (Facts { stopped: true, ..facts() }, "stopped"),
        (Facts { errored: true, ..facts() }, "tool_error"),
        (Facts { heard: false, ..facts() }, "not_sent"),
    ] {
        assert_eq!(after(&broken, UNHEARD_MS), (Failed, Some(code.to_owned())), "{code}");
    }
}

#[test]
fn a_summary_is_cut_between_two_words() {
    assert_eq!(summary("  Fait.  ").as_deref(), Some("Fait."));
    assert_eq!(summary(" \n "), None);
    let long = summary(&"été ".repeat(400)).unwrap();
    assert!(long.chars().count() <= SUMMARY, "{}", long.chars().count());
    assert!(long.ends_with("été…"), "{long}");
}
