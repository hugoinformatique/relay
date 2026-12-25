use std::io::Write;

use relay_protocol::chat::Chat;
use serde_json::json;

use super::*;
use crate::chat::Position;

fn record(kind: &str, uuid: &str, extra: &Value) -> Value {
    let mut record = json!({ "type": kind, "uuid": uuid, "timestamp": "2026-03-01T10:00:00.000Z" });
    for (key, value) in extra.as_object().unwrap() {
        record[key] = value.clone();
    }
    record
}

fn user(uuid: &str, content: &Value) -> Value {
    record("user", uuid, &json!({ "message": { "content": content } }))
}

fn assistant(uuid: &str, block: &Value) -> Value {
    let message = json!({ "id": "m1", "model": "claude-x", "content": [block],
        "usage": { "input_tokens": 10, "output_tokens": 5 } });
    record("assistant", uuid, &json!({ "message": message }))
}

fn read(lines: &[Value], live: &mut Vec<Live>) -> (Parser, Thread) {
    let (mut parser, mut thread) = (Parser::new(Path::new("/p")), Thread::default());
    for line in lines {
        parser.line(line, &mut thread, live);
    }
    (parser, thread)
}

fn contents(chat: Chat) -> Vec<ChatContent> {
    chat.items.into_iter().map(|item| item.content).collect()
}

#[test]
fn a_turn_becomes_messages_and_tools_without_technical_noise() {
    let call = json!({ "type": "tool_use", "id": "t1", "name": "Edit",
        "input": { "file_path": "/p/src/a.ts", "old_string": "a", "new_string": "b" } });
    let done = json!([{ "type": "tool_result", "tool_use_id": "t1", "content": "ok" }]);
    let patch = json!({ "filePath": "/p/src/a.ts", "structuredPatch": [
        { "oldStart": 1, "oldLines": 1, "newStart": 1, "newLines": 1, "lines": ["-a", "+b"] }] });
    let mut result = user("u3", &done);
    result["toolUseResult"] = patch;
    let mut meta = user("u4", &json!("<local-command-caveat>x</local-command-caveat>"));
    meta["isMeta"] = true.into();
    let notification = user(
        "u5",
        &json!(
            "<task-notification><task-id>ab</task-id><status>completed</status></task-notification>"
        ),
    );
    let command = "<command-name>/context</command-name><command-args></command-args>";
    let lines = [
        user("u1", &json!("<pasted_content id=\"e7\">\nbonjour\n</pasted_content>")),
        assistant("u2", &call),
        result,
        meta,
        notification,
        record("system", "s1", &json!({ "subtype": "local_command", "content": command })),
        record("system", "s2", &json!({ "subtype": "compact_boundary" })),
        user("u6", &json!([{ "type": "text", "text": "[Request interrupted by user]" }])),
        json!({ "type": "something-new" }),
    ];
    let (parser, thread) = read(&lines, &mut Vec::new());
    assert_eq!(parser.busy, Some(false));
    assert_eq!(parser.endings["ab"], ToolState::Done);
    assert_eq!(parser.tokens().unwrap().input, 10);
    let shown = contents(thread.page(&Position::default()));
    let [
        ChatContent::User { text, .. },
        ChatContent::Tool(tool),
        ChatContent::Notice { kind: NoticeKind::Command, text: command },
        ChatContent::Notice { kind: NoticeKind::Compacted, .. },
        ChatContent::Notice { kind: NoticeKind::Interrupted, .. },
    ] = &shown[..]
    else {
        panic!("{shown:#?}");
    };
    assert_eq!((text.as_str(), command.as_deref()), ("bonjour", Some("/context")));
    assert_eq!((tool.state, tool.subject.as_deref()), (ToolState::Done, Some("src/a.ts")));
    assert_eq!(tool.files[0].patch, "@@ -1,1 +1,1 @@\n-a\n+b");
}

#[test]
fn the_final_text_takes_the_place_of_the_streamed_one() {
    let mut live = vec![Live { message: "x".into(), ..Live::default() }];
    live[0].parts.insert(0, "Voici ".into());
    live[0].parts.insert(2, "perdu".into());
    assert_eq!(live[0].text(), "Voici ", "une ligne manquante arrête le texte");
    let (mut parser, mut thread) = (Parser::new(Path::new("/p")), Thread::default());
    thread.put("live:x", None, ChatContent::Assistant { text: "Voici ".into(), streaming: true });
    let block = json!({ "type": "text", "text": "Voici le plan." });
    parser.line(&assistant("u1", &block), &mut thread, &mut live);
    let chat = thread.page(&Position::default());
    assert!(live.is_empty() && chat.items.len() == 1);
    assert_eq!(chat.items[0].id, "live:x");
    assert!(parser.knows("Voici le"));
}

#[test]
fn tasks_queued_messages_and_refusals_are_followed() {
    let call = |uuid: &str, id: &str, name: &str, input: &Value| {
        assistant(uuid, &json!({ "type": "tool_use", "id": id, "name": name, "input": input }))
    };
    let result = |id: &str, details: &Value| {
        let mut line = user("r", &json!([{ "type": "tool_result", "tool_use_id": id }]));
        line["toolUseResult"] = details.clone();
        line
    };
    let mut refused = result("t3", &json!("User rejected tool use"));
    refused["toolDenialKind"] = "user-rejected".into();
    let lines = [
        call("a", "t1", "TaskCreate", &json!({ "subject": "Lire" })),
        result("t1", &json!({ "task": { "id": "1" } })),
        call("b", "t2", "TaskUpdate", &json!({ "taskId": "1", "status": "in_progress" })),
        result("t2", &json!({})),
        call("c", "t3", "Bash", &json!({ "command": "rm x" })),
        refused,
        json!({ "type": "queue-operation", "operation": "enqueue", "content": "et aussi" }),
    ];
    let (_, mut thread) = read(&lines, &mut Vec::new());
    let shown = contents(thread.page(&Position::default()));
    let [_, ChatContent::Tool(update), ChatContent::Tool(refused), ChatContent::User { .. }] =
        &shown[..]
    else {
        panic!("{shown:#?}");
    };
    assert_eq!(
        super::without_marks("vois [Image #1] et [Image #12][Image #x] [Image #3]"),
        ("vois et [Image #x]".to_owned(), 3)
    );
    assert_eq!(update.tasks, [ChatTask { label: "Lire".into(), state: TaskState::Active }]);
    assert_eq!(refused.state, ToolState::Denied);

    let mut parser = Parser::new(Path::new("/p"));
    let queue = |operation: &str| json!({ "type": "queue-operation", "operation": operation, "content": "et aussi" });
    thread = Thread::default();
    parser.line(&queue("enqueue"), &mut thread, &mut Vec::new());
    parser.line(&queue("remove"), &mut thread, &mut Vec::new());
    assert!(thread.page(&Position::default()).items.is_empty());
}

#[test]
fn a_journal_is_followed_line_by_line() {
    let folder = tempfile::tempdir().unwrap();
    let path = folder.path().join("c.jsonl");
    let mut journal = Journal::new(path.clone(), Path::new("/p"));
    journal.read(&mut Vec::new());
    let mut file = std::fs::File::create(&path).unwrap();
    let line = user("u1", &json!("un")).to_string();
    write!(file, "pas du json\n{}", &line[..10]).unwrap();
    journal.read(&mut Vec::new());
    assert!(journal.thread.page(&Position::default()).items.is_empty());
    writeln!(file, "{}", &line[10..]).unwrap();
    journal.read(&mut Vec::new());
    assert_eq!(journal.thread.page(&Position::default()).items.len(), 1);
}

#[test]
fn a_subagent_does_not_outlive_the_tool_that_ran_it() {
    let dir = tempfile::tempdir().unwrap();
    let transcript = dir.path().join("c.jsonl");
    let folder = dir.path().join("c/subagents");
    std::fs::create_dir_all(&folder).unwrap();
    std::fs::write(&transcript, "").unwrap();
    let journal = folder.join("agent-a.jsonl");
    std::fs::write(&journal, format!("{}\n", user("u1", &json!("Relis")))).unwrap();
    // Écrit 0,4 ms après la milliseconde ronde.
    let at = std::time::UNIX_EPOCH + std::time::Duration::from_micros(1_800_000_000_000_400);
    std::fs::File::options().append(true).open(&journal).unwrap().set_modified(at).unwrap();
    let mut main = Journal::new(transcript.clone(), Path::new("/p"));
    let mut agents = super::agents::Agents::default();
    agents.read(&transcript, Path::new("/p"));
    let mut state = |since| agents.list(&mut main, since)[0].state;
    let now = 1_800_000_000_000;
    assert_eq!(state(Some(now - 1)), ToolState::Running);
    // L'outil a été rouvert depuis : rien n'écrira plus la fin de ce sous-agent.
    assert_eq!(state(Some(now)), ToolState::Stopped);
    assert_eq!(state(Some(now + 60_000)), ToolState::Stopped);
    assert_eq!(state(None), ToolState::Stopped);
}
