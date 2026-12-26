#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use relay_protocol::history::Speaker;
use relay_protocol::tools::ToolId;
use serde_json::{Value, json};

use super::digest::{self, Day};
use super::search::{Bounds, Found, passages, scan, words};
use super::{State, list};
use crate::accounts::AccountRef;

const AT: &str = "2026-03-10T10:00:00.000Z";

struct Home {
    root: tempfile::TempDir,
    accounts: Vec<AccountRef>,
}

impl Home {
    /// Deux comptes Claude Code, puis un compte Codex.
    fn new() -> Self {
        let root = tempfile::tempdir().unwrap();
        let account = |id: &str, tool| AccountRef {
            id: id.to_owned(),
            tool,
            config_dir: root.path().join(id),
            default: false,
        };
        let accounts = vec![
            account("claude", ToolId::Claude),
            account("second", ToolId::Claude),
            account("codex", ToolId::Codex),
        ];
        Self { root, accounts }
    }

    fn write(&self, path: &str, text: &str) -> PathBuf {
        let path = self.root.path().join(path);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        let mut file = std::fs::File::options().create(true).append(true).open(&path).unwrap();
        file.write_all(text.as_bytes()).unwrap();
        path
    }

    fn claude(&self, id: &str, lines: &[Value]) -> PathBuf {
        self.write(&format!("claude/projects/-p/{id}.jsonl"), &joined(lines))
    }

    fn codex(&self, id: &str, lines: &[Value]) -> PathBuf {
        let meta = json!({"type": "session_meta", "timestamp": AT,
            "payload": {"id": id, "session_id": id, "cwd": "/srv/atelier", "thread_source": "user"}});
        let path = format!("codex/sessions/2026/03/10/rollout-2026-03-10T10-00-00-{id}.jsonl");
        self.write(&path, &joined(&[&[meta], lines].concat()))
    }

    fn find(&self, query: &str) -> Vec<Found> {
        let stop = AtomicBool::new(false);
        let deadline = Instant::now() + Duration::from_secs(60);
        let bounds = Bounds { limit: 100, deadline, stop: &stop };
        scan(&self.accounts, &words(query).unwrap(), &bounds).0
    }

    fn ids(&self, query: &str) -> Vec<String> {
        let mut ids: Vec<String> =
            self.find(query).into_iter().map(|one| one.conversation.id).collect();
        ids.sort();
        ids
    }
}

fn joined(lines: &[Value]) -> String {
    lines.iter().map(|line| format!("{line}\n")).collect()
}

fn claude_line(kind: &str, at: &str, content: &Value) -> Value {
    let message = match kind {
        "assistant" => json!({"id": "m1", "model": "claude-x", "content": content}),
        _ => json!({"role": "user", "content": content}),
    };
    json!({"parentUuid": null, "isSidechain": false, "type": kind, "uuid": "u", "timestamp": at,
        "cwd": "/srv/atelier", "sessionId": "s", "message": message})
}

fn asked(text: &str) -> Value {
    claude_line("user", AT, &json!(text))
}

fn answered(text: &str) -> Value {
    claude_line("assistant", AT, &json!([{"type": "text", "text": text}]))
}

fn event(kind: &str, text: &str) -> Value {
    json!({"timestamp": AT, "type": "event_msg", "payload": {"type": kind, "message": text}})
}

fn item(kind: &str, block: &str, text: &str) -> Value {
    json!({"timestamp": AT, "type": "event_msg", "payload": {"type": "item_completed",
        "item": {"type": kind, "id": "i", "content": [{"type": block, "text": text}]}}})
}

#[test]
fn case_and_accents_are_ignored_both_ways_and_the_real_text_comes_back() {
    let home = Home::new();
    home.claude("a", &[asked("Réparer l'ÉCRAN de l’œuvre")]);
    home.claude("b", &[asked("ecran noir, oeuvre")]);
    // Accent écrit à part, comme le colle un Mac.
    home.claude("c", &[asked("e\u{301}cran")]);
    for query in ["ecran", "Écran", "ÉCRAN"] {
        assert_eq!(home.ids(query), ["a", "b", "c"], "{query}");
    }
    assert_eq!(home.ids("œuvre"), ["a", "b"]);
    let matched = |query: &str, id: &str| {
        let found = home.find(query);
        let one = found.into_iter().find(|one| one.conversation.id == id).unwrap();
        one.hits[0].matched.clone()
    };
    assert_eq!(matched("ecran", "a"), "ÉCRAN");
    assert_eq!(matched("oeuvre", "a"), "œuvre");
    assert_eq!(matched("ecran", "c"), "e\u{301}cran");
}

#[test]
fn text_escaped_in_json_is_found() {
    let home = Home::new();
    let line = concat!(
        r#"{"type":"user","uuid":"u","timestamp":"2026-03-10T10:00:00Z","message":"#,
        r#"{"role":"user","content":"L'\u00e9cran \ud83d\ude80 dit \"non\"\nsur C:\\temp"}}"#,
        "\n"
    );
    home.write("claude/projects/-p/a.jsonl", line);
    for query in ["écran", "🚀 dit", "\"non\"", "c:\\temp", "sur"] {
        assert_eq!(home.ids(query), ["a"], "{query}");
    }
}

#[test]
fn all_words_must_be_there_but_not_in_one_message() {
    let home = Home::new();
    home.claude("a", &[asked("le portail"), answered("la serrure est remplacée")]);
    home.claude("b", &[asked("le portail seul")]);
    home.codex("c", &[event("user_message", "portail"), event("agent_message", "serrure")]);
    assert_eq!(home.ids("portail serrure"), ["a", "c"]);
    let found = home.find("portail serrure");
    let one = found.iter().find(|one| one.conversation.id == "a").unwrap();
    assert_eq!(one.hits_total, 2);
    let speakers: Vec<Speaker> = one.hits.iter().map(|hit| hit.speaker).collect();
    // La plus récente d'abord.
    assert_eq!(speakers, [Speaker::Assistant, Speaker::User]);
    assert_eq!(one.folder.as_deref(), Some("/srv/atelier"));
}

#[test]
fn only_messages_are_searched() {
    let home = Home::new();
    let mut meta = asked("zebre rappel de l'outil");
    meta["isMeta"] = true.into();
    let mut summary = asked("zebre résumé de compactage");
    summary["isCompactSummary"] = true.into();
    let mut side = answered("zebre sous-agent");
    side["isSidechain"] = true.into();
    let mut notified = asked("zebre fin de tâche");
    notified["origin"] = json!({"kind": "task-notification"});
    let output = json!([{"type": "tool_result", "tool_use_id": "t", "content": "zebre sortie"}]);
    let call = json!([{"type": "thinking", "thinking": "zebre raisonnement"},
        {"type": "tool_use", "id": "t", "name": "Bash", "input": {"command": "echo zebre"}}]);
    home.claude(
        "a",
        &[
            asked("<system-reminder>zebre injecté</system-reminder>bonjour"),
            meta,
            summary,
            side,
            notified,
            claude_line("user", AT, &output),
            claude_line("assistant", AT, &call),
            asked("<command-name>/zebre</command-name>"),
        ],
    );
    home.write("claude/projects/-p/a/subagents/agent-1.jsonl", &joined(&[asked("zebre")]));
    let response = |role: &str, text: &str| {
        json!({"timestamp": AT, "type": "response_item", "payload": {"type": "message",
            "role": role, "content": [{"type": "input_text", "text": text}]}})
    };
    home.codex(
        "c",
        &[
            response("user", "<environment_context>zebre</environment_context>"),
            response("user", "# AGENTS.md zebre"),
            json!({"timestamp": AT, "type": "response_item",
            "payload": {"type": "function_call_output", "output": "zebre"}}),
            item("Reasoning", "Text", "zebre"),
            json!({"timestamp": AT, "type": "compacted", "payload": {"message": "zebre"}}),
        ],
    );
    let meta = json!({"type": "session_meta", "timestamp": AT, "payload": {"id": "sub",
        "thread_source": "subagent", "cwd": "/srv/atelier"}});
    let rollout = "codex/sessions/2026/03/10/rollout-2026-03-10T10-00-00-sub.jsonl";
    home.write(rollout, &joined(&[meta, event("user_message", "zebre")]));
    assert_eq!(home.ids("zebre"), Vec::<String>::new());

    // Les mêmes journaux portent bien de vrais messages, sous les deux formes de Codex.
    assert_eq!(home.ids("bonjour"), ["a"]);
    home.codex("d", &[item("UserMessage", "text", "zebre demandé")]);
    home.codex("e", &[item("AgentMessage", "Text", "zebre répondu")]);
    let mut queued = json!({"type": "attachment", "uuid": "q", "timestamp": AT,
        "attachment": {"type": "queued_command", "origin": {"kind": "human"}, "prompt": "zebre en file"}});
    queued["isSidechain"] = false.into();
    home.claude("f", &[queued]);
    assert_eq!(home.ids("zebre"), ["d", "e", "f"]);
}

#[test]
fn a_damaged_journal_keeps_what_can_be_read() {
    let home = Home::new();
    let path = home.claude("a", &[asked("avant castor")]);
    let mut file = std::fs::File::options().append(true).open(&path).unwrap();
    file.write_all(b"{\"type\":\"user\" castor\n\xff\xfe castor\n").unwrap();
    file.write_all(joined(&[asked("apres castor")]).as_bytes()).unwrap();
    // Ligne en cours d'écriture.
    file.write_all(b"{\"type\":\"user\",\"message\":{\"content\":\"castor").unwrap();
    home.write("claude/projects/-p/vide.jsonl", "");
    let found = home.find("castor");
    assert_eq!((found.len(), found[0].hits_total), (1, 2));
}

#[test]
fn a_conversation_moved_to_another_account_counts_once() {
    let home = Home::new();
    let first = home.claude("a", &[asked("renard")]);
    let old = std::time::SystemTime::now() - Duration::from_secs(600);
    std::fs::File::options().write(true).open(&first).unwrap().set_modified(old).unwrap();
    home.write("second/projects/-p/a.jsonl", &joined(&[asked("renard"), answered("renard ici")]));
    let found = home.find("renard");
    assert_eq!(found.len(), 1);
    assert_eq!((found[0].conversation.account.id.as_str(), found[0].hits_total), ("second", 2));
}

#[test]
fn passages_are_cut_between_words_and_never_inside_a_character() {
    let filler = "é🚀 ".repeat(60);
    // Les longueurs font tomber les 80 caractères au milieu d'un mot, des deux côtés.
    let text = format!("{filler}\n\nune Cible\tlà ok {filler}");
    let (hits, total) = passages(&text, &["cible".to_owned()], &mut [false]);
    assert_eq!((hits.len(), total), (1, 1));
    let hit = &hits[0];
    assert_eq!(hit.matched, "Cible");
    assert!(hit.before.ends_with("é🚀 une "), "{:?}", hit.before);
    assert!(hit.after.starts_with(" là ok é🚀"), "{:?}", hit.after);
    for part in [&hit.before, &hit.after] {
        assert!(!part.contains(['\n', '\t']));
        assert!((70..=81).contains(&part.chars().count()), "{}", part.chars().count());
    }
    assert!(hit.before.starts_with("é🚀 ") && hit.after.ends_with("é🚀…"), "{hit:?}");

    // La fin d'un message n'est pas une coupure.
    let (hits, _) = passages("une cible au bout\n", &["cible".to_owned()], &mut [false]);
    assert_eq!(hits[0].after, " au bout");

    // Un mot plus long que le contexte est coupé sur un caractère, sans paniquer.
    let long = "é".repeat(300);
    let (hits, _) = passages(&format!("{long}cible{long}"), &["cible".to_owned()], &mut [false]);
    assert_eq!((hits[0].before.chars().count(), hits[0].after.chars().count()), (80, 81));

    // Au plus trois passages par message, tous comptés.
    let many = format!("{}{}", "cible ", "x ".repeat(100)).repeat(5);
    let (hits, total) = passages(&many, &["cible".to_owned()], &mut [false]);
    assert_eq!((hits.len(), total), (3, 5));
}

#[test]
fn the_query_has_bounds() {
    let code = |query: &str| words(query).unwrap_err().code;
    assert_eq!(code("a"), "query_too_short");
    assert_eq!(code("  é  "), "query_too_short");
    assert_eq!(code("\u{301}\u{301}\u{301}"), "query_too_short");
    assert_eq!(code(&"a".repeat(201)), "query_too_long");
    assert!(words(&"é".repeat(200)).is_ok());
    assert_eq!(words("à B a").unwrap(), ["a", "b"]);
}

#[test]
fn a_search_out_of_time_or_replaced_says_it_is_partial() {
    let home = Home::new();
    home.claude("a", &[asked("loutre")]);
    home.claude("b", &[asked("loutre")]);
    let run = |limit, deadline, stopped| {
        let stop = AtomicBool::new(stopped);
        let bounds = Bounds { limit, deadline, stop: &stop };
        let (found, partial) = scan(&home.accounts, &words("loutre").unwrap(), &bounds);
        (found.len(), partial)
    };
    let later = Instant::now() + Duration::from_secs(60);
    assert_eq!(run(10, later, false), (2, false));
    assert_eq!(run(10, Instant::now(), false), (0, true));
    assert_eq!(run(10, later, true), (0, true));
    assert_eq!(run(1, later, false), (1, true));

    // Une nouvelle recherche du même appareil arrête la précédente, pas celle d'un autre.
    let state = State::default();
    let first = state.replace_search(Some("telephone".into()));
    let other = state.replace_search(Some("mac".into()));
    let second = state.replace_search(Some("telephone".into()));
    let stopped = [first, other, second].map(|stop| stop.load(Ordering::Relaxed));
    assert_eq!(stopped, [true, false, false]);
}

#[test]
fn an_identifier_that_looks_like_a_path_or_an_option_is_not_listed() {
    let home = Home::new();
    home.claude("-x", &[asked("lynx")]);
    home.claude("..%2f", &[asked("lynx")]);
    home.claude("bon_1-a", &[asked("lynx")]);
    for (name, id) in [("un", "../../etc"), ("deux", "--dangerous")] {
        let meta = json!({"type": "session_meta", "payload": {"id": id}});
        let path = format!("codex/sessions/2026/03/10/rollout-{name}.jsonl");
        home.write(&path, &joined(&[meta, event("user_message", "lynx")]));
    }
    let ids: Vec<String> = list(&home.accounts).into_iter().map(|one| one.id).collect();
    assert_eq!(ids, ["bon_1-a"]);
}

#[test]
fn a_conversation_is_named_by_its_titles_then_its_first_request() {
    let home = Home::new();
    let title =
        |kind: &str, key: &str, text: &str| json!({"type": kind, key: text, "sessionId": "s"});
    home.claude("a", &[asked("lama premier message"), answered("lama")]);
    home.claude(
        "b",
        &[
            asked("lama"),
            title("custom-title", "customTitle", "Choisi"),
            title("ai-title", "aiTitle", "Trouvé par l'outil"),
        ],
    );
    home.claude("c", &[title("ai-title", "aiTitle", "Trouvé"), asked("lama")]);
    home.codex("d", &[event("user_message", "lama")]);
    let index = json!({"id": "d", "thread_name": "Nom de Codex", "updated_at": AT});
    home.write("codex/session_index.jsonl", &joined(&[index]));
    let mut names: Vec<(String, String)> =
        home.find("lama").into_iter().map(|one| (one.conversation.id, one.name.unwrap())).collect();
    names.sort();
    let names: Vec<&str> = names.iter().map(|(_, name)| name.as_str()).collect();
    assert_eq!(names, ["lama premier message", "Choisi", "Trouvé", "Nom de Codex"]);
}

#[test]
fn a_day_follows_its_time_zone_and_the_clock_changes() {
    let hours = |day: &str| {
        let day = Day::new(Some(day), "Europe/Paris").unwrap();
        (day.end_ms - day.start_ms) / 3_600_000
    };
    assert_eq!((hours("2026-03-29"), hours("2026-10-25"), hours("2026-03-10")), (23, 25, 24));
    let paris = Day::new(Some("2026-03-10"), "Europe/Paris").unwrap();
    let utc = Day::new(Some("2026-03-10"), "UTC").unwrap();
    assert_eq!(utc.start_ms - paris.start_ms, 3_600_000);
    let code = |day, zone| Day::new(day, zone).unwrap_err().code;
    assert_eq!(code(Some("2026-02-30"), "UTC"), "invalid_day");
    assert_eq!(code(Some("20260310"), "UTC"), "invalid_day");
    assert_eq!(code(None, "Mars/Olympus"), "invalid_timezone");
}

#[test]
fn a_digest_keeps_what_was_written_on_that_day_only() {
    let home = Home::new();
    let at = |at: &str, text: &str| claude_line("user", at, &json!(text));
    let reply = |at: &str, text: &str| {
        claude_line("assistant", at, &json!([{"type": "text", "text": text}]))
    };
    let long = "mot ".repeat(200);
    home.claude(
        "a",
        &[
            at("2026-03-09T12:00:00Z", "la toute première demande"),
            // 23 h 59 à Paris la veille, puis minuit pile.
            at("2026-03-09T22:59:59Z", "hier"),
            at("2026-03-09T23:00:00Z", "à minuit"),
            at("2026-03-10T09:00:00Z", &format!("dernière\n```\ncode secret\n```\n{long}")),
            reply("2026-03-10T09:01:00Z", "C'est  fait."),
            reply("2026-03-10T09:02:00Z", "```sh\nls\n```"),
            at("2026-03-10T23:00:00Z", "demain"),
        ],
    );
    home.claude("b", &[at("2026-03-09T12:00:00Z", "seulement hier")]);
    let day = Day::new(Some("2026-03-10"), "Europe/Paris").unwrap();
    let activities = digest::scan(&home.accounts, &day);
    assert_eq!(activities.len(), 1);
    let one = &activities[0];
    assert_eq!((one.requests, one.answered.as_deref()), (2, Some("C'est fait.")));
    assert_eq!(one.name.as_deref(), Some("la toute première demande"));
    let asked = one.asked.as_deref().unwrap();
    assert!(asked.starts_with("dernière mot mot") && asked.ends_with("mot…"), "{asked}");
    assert!(asked.chars().count() <= 300);
    assert_eq!(one.folder.as_deref(), Some(Path::new("/srv/atelier").to_str().unwrap()));
}

/// `cargo test --release -p relay-agent history::tests::timing -- --ignored --nocapture`
#[test]
#[ignore = "mesure, environ 200 Mo écrits"]
fn timing() {
    let home = Home::new();
    let output = "src/atelier.rs:12: fn réparer() { let état = 0; }\n".repeat(160);
    let prose = "Voici ce que j'ai vérifié dans le dépôt, étape par étape. ".repeat(12);
    let mut size = 0;
    for number in 0..200 {
        let mut lines = Vec::new();
        let mut written = 0;
        while written < 1_000_000 {
            let call = json!([{"type": "tool_use", "id": "t", "name": "Bash",
                "input": {"command": prose}}]);
            let result = json!([{"type": "tool_result", "tool_use_id": "t", "content": output}]);
            for line in [
                asked("Peux-tu regarder le portail ?"),
                answered(&prose),
                claude_line("assistant", AT, &call),
                claude_line("user", AT, &result),
            ] {
                written += line.to_string().len();
                lines.push(line);
            }
        }
        size += written;
        home.claude(&format!("c{number}"), &lines);
    }
    println!("{} Mo, 200 conversations", size / 1_000_000);
    for query in ["introuvable", "portail vérifié", "le"] {
        let stop = AtomicBool::new(false);
        let deadline = Instant::now() + Duration::from_secs(600);
        let bounds = Bounds { limit: 1000, deadline, stop: &stop };
        let start = Instant::now();
        let (found, _) = scan(&home.accounts, &words(query).unwrap(), &bounds);
        println!("« {query} » : {} conversations, {:?}", found.len(), start.elapsed());
    }
    let start = Instant::now();
    let day = Day::new(Some("2026-03-10"), "UTC").unwrap();
    println!(
        "résumé : {} conversations, {:?}",
        digest::scan(&home.accounts, &day).len(),
        start.elapsed()
    );
}
