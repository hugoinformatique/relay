//! Messages relevés sur Codex 0.180.0 (fausse API, contenus inventés).

use std::path::PathBuf;

use relay_protocol::chat::{
    ChatContent, ChatReply, ChoiceEffect, NoticeKind, RequestContent, ToolAction, ToolState,
};
use serde_json::{Value, json};

use super::commands::{self, Outgoing};
use super::state::{Conversation, ReplyError};
use super::{Position, route};
use crate::chat::thread::Thread;

fn conversation() -> (Conversation, Thread) {
    (Conversation::new("main".into(), PathBuf::from("/projet")), Thread::default())
}

fn contents(thread: &Thread) -> Vec<ChatContent> {
    thread.page(&Position::default()).items.into_iter().map(|item| item.content).collect()
}

fn event(method: &str, params: Value) -> Value {
    let mut message = json!({"method": method, "params": params});
    let params = message["params"].as_object_mut().unwrap();
    params.entry("threadId").or_insert(json!("main"));
    params.entry("turnId").or_insert(json!("t1"));
    message
}

fn started(item: Value) -> Value {
    event("item/started", json!({ "item": item }))
}

fn completed(item: Value) -> Value {
    event("item/completed", json!({ "item": item }))
}

fn command(status: &str) -> Value {
    json!({"type": "commandExecution", "id": "call_1", "command": "/bin/bash -lc 'ls; cat note.txt'",
        "cwd": "/projet", "status": status, "commandActions": [{"type": "unknown"}]})
}

fn approval(rpc: u64) -> Value {
    let mut request = event(
        "item/commandExecution/requestApproval",
        json!({"itemId": "call_1", "startedAtMs": 5, "reason": "Créer le fichier ?",
            "command": "/bin/bash -lc 'touch a'", "availableDecisions": ["accept",
            {"acceptWithExecpolicyAmendment": {"execpolicy_amendment": ["touch", "a"]}}, "cancel"]}),
    );
    request["id"] = json!(rpc);
    request
}

fn apply(conversation: &mut Conversation, thread: &mut Thread, messages: &[Value]) {
    for message in messages {
        conversation.apply(thread, message);
    }
}

#[test]
fn text_streams_then_settles_and_an_interruption_closes_the_turn() {
    let (mut c, mut thread) = conversation();
    let message = |text: &str| json!({"type": "agentMessage", "id": "msg_1", "text": text});
    apply(
        &mut c,
        &mut thread,
        &[
            event("turn/started", json!({"turn": {"id": "t1"}})),
            started(message("")),
            event("item/agentMessage/delta", json!({"itemId": "msg_1", "delta": "Bon"})),
            event("item/agentMessage/delta", json!({"itemId": "msg_1", "delta": "jour"})),
        ],
    );
    let streaming = ChatContent::Assistant { text: "Bonjour".into(), streaming: true };
    assert_eq!(contents(&thread), [streaming]);
    assert!(thread.busy() && c.turn.as_deref() == Some("t1"));

    apply(
        &mut c,
        &mut thread,
        &[
            started(command("inProgress")),
            event("turn/completed", json!({"turn": {"id": "t1", "status": "interrupted"}})),
        ],
    );
    let all = contents(&thread);
    assert_eq!(all[0], ChatContent::Assistant { text: "Bonjour".into(), streaming: false });
    let ChatContent::Tool(tool) = &all[1] else { panic!("appel attendu") };
    assert_eq!(
        (tool.state, tool.subject.as_deref()),
        (ToolState::Stopped, Some("ls; cat note.txt"))
    );
    assert!(matches!(all[2], ChatContent::Notice { kind: NoticeKind::Interrupted, .. }));
    assert!(!thread.busy() && c.turn.is_none());
}

#[test]
fn a_turn_refused_by_the_usage_limit_is_told_apart_from_other_failures() {
    let (mut c, mut thread) = conversation();
    let turn = |id: &str, info: Value| {
        let error = json!({"message": "refusé", "codexErrorInfo": info});
        let turn = json!({"turn": {"id": id, "status": "failed", "error": error}});
        [event("turn/started", json!({"turn": {"id": id}})), event("turn/completed", turn)]
    };
    apply(&mut c, &mut thread, &turn("t1", json!("usageLimitExceeded")));
    assert!(thread.work().1);
    c.apply(&mut thread, &event("turn/started", json!({"turn": {"id": "t2"}})));
    assert!(!thread.work().1);
    apply(&mut c, &mut thread, &turn("t3", json!("serverOverloaded")));
    assert!(!thread.work().1);
}

#[test]
fn file_changes_become_unified_hunks_relative_to_the_session_folder() {
    let (mut c, mut thread) = conversation();
    let item = json!({"type": "fileChange", "id": "call_2", "status": "completed", "changes": [
        {"path": "/projet/note.txt", "kind": {"type": "add"}, "diff": "un\ndeux\n"},
        {"path": "/ailleurs/b", "kind": {"type": "update"}, "diff": "@@ -1 +1 @@\n-a\n+b\n"}]});
    c.apply(&mut thread, &completed(item));
    let ChatContent::Tool(tool) = contents(&thread).remove(0) else { panic!("appel attendu") };
    assert_eq!((tool.action, tool.state), (ToolAction::Edit, ToolState::Done));
    assert_eq!(tool.files[0].path, "note.txt");
    assert_eq!(tool.files[0].patch, "@@ -0,0 +1,2 @@\n+un\n+deux\n");
    assert_eq!((tool.files[0].added, tool.files[0].removed), (2, 0));
    assert_eq!((tool.files[1].path.as_str(), tool.files[1].removed), ("/ailleurs/b", 1));
}

#[test]
fn a_request_is_answered_once_here_or_in_the_terminal() {
    let (mut c, mut thread) = conversation();
    apply(&mut c, &mut thread, &[started(command("inProgress")), approval(0)]);
    let request = thread.requests()[0].clone();
    let RequestContent::Approval { tool, reason, choices } = &request.content else {
        panic!("autorisation attendue")
    };
    assert_eq!((tool.name.as_str(), reason.as_deref()), ("shell", Some("Créer le fichier ?")));
    let effects: Vec<ChoiceEffect> = choices.iter().map(|choice| choice.effect).collect();
    assert_eq!(effects, [ChoiceEffect::AllowOnce, ChoiceEffect::AllowAlways, ChoiceEffect::Deny]);
    assert_eq!(choices[1].scope.as_deref(), Some("touch a"));

    let refuse = |id: &str| ChatReply::Choice { id: id.into(), message: Some("plutôt ls".into()) };
    assert_eq!(c.reply(&request.id, refuse("accept_session")), Err(ReplyError::Invalid));
    let response = c.reply(&request.id, refuse("decline")).unwrap();
    assert_eq!((response.rpc, response.result), (json!(0), json!({"decision": "decline"})));
    assert_eq!(response.message.as_deref(), Some("plutôt ls"));
    assert_eq!(c.reply(&request.id, refuse("decline")), Err(ReplyError::Closed));

    // Répondu dans le terminal : le service le dit.
    c.apply(&mut thread, &approval(1));
    assert_eq!(thread.requests().len(), 1);
    c.apply(&mut thread, &event("serverRequest/resolved", json!({"requestId": 1})));
    assert!(thread.requests().is_empty());
}

#[test]
fn questions_are_asked_and_answered() {
    let (mut c, mut thread) = conversation();
    let mut request = event(
        "item/tool/requestUserInput",
        json!({"itemId": "call_3", "questions": [{"id": "couleur", "header": "Couleur",
            "question": "Quelle couleur ?", "isOther": true, "isSecret": false,
            "options": [{"label": "Ardoise", "description": "Du projet"}]}]}),
    );
    request["id"] = json!(2);
    c.apply(&mut thread, &request);
    let request = thread.requests()[0].clone();
    let RequestContent::Questions { questions } = &request.content else { panic!("questions") };
    assert!(questions[0].free_text && !questions[0].multiple);
    let answers = [("couleur".to_owned(), vec!["Vert".to_owned()])].into();
    let response = c.reply(&request.id, ChatReply::Answers { answers }).unwrap();
    assert_eq!(response.result, json!({"answers": {"couleur": {"answers": ["Vert"]}}}));
}

#[test]
fn other_sessions_and_unknown_messages_are_ignored() {
    let (mut c, mut thread) = conversation();
    let mut foreign = approval(0);
    foreign["params"]["threadId"] = json!("autre");
    let mut token = event("account/chatgptAuthTokens/refresh", json!({}));
    token["id"] = json!(9);
    apply(
        &mut c,
        &mut thread,
        &[
            foreign,
            token,
            event("turn/started", json!({"threadId": "autre", "turn": {"id": "x"}})),
            completed(json!({"type": "unTypeAVenir", "id": "z"})),
            json!({"method": "item/started"}),
            json!(12),
        ],
    );
    assert!(contents(&thread).is_empty() && thread.requests().is_empty() && !thread.busy());
}

#[test]
fn a_sub_agent_has_its_own_thread_and_marks_its_call_when_done() {
    let (mut c, mut thread) = conversation();
    let activity = |id: &str, kind: &str| {
        json!({"type": "subAgentActivity", "id": id, "kind": kind, "agentThreadId": "child",
            "agentPath": "/root/explore", "model": "gpt-test"})
    };
    let mut asked = approval(4);
    asked["params"]["threadId"] = json!("child");
    apply(
        &mut c,
        &mut thread,
        &[
            completed(activity("call_4", "started")),
            event("turn/started", json!({"threadId": "child", "turn": {"id": "c1"}})),
            event(
                "item/completed",
                json!({"threadId": "child", "turnId": "c1", "item": command("completed")}),
            ),
            asked,
        ],
    );
    assert_eq!(thread.requests()[0].agent_id.as_deref(), Some("child"));
    let chat = thread.page(&Position::default());
    assert_eq!(chat.items.len(), 1, "le travail du sous-agent reste dans son fil");
    assert_eq!(chat.agents[0].title.as_deref(), Some("explore"));
    assert_eq!(chat.agents[0].activity.as_deref(), Some("ls; cat note.txt"));
    assert_eq!(contents(&c.children["child"]).len(), 1);

    c.apply(&mut thread, &completed(activity("fin", "completed")));
    let chat = thread.page(&Position::default());
    assert_eq!(chat.agents[0].state, ToolState::Done);
    let ChatContent::Tool(tool) = &chat.items[0].content else { panic!("appel attendu") };
    assert_eq!((tool.state, tool.agent_id.as_deref()), (ToolState::Done, Some("child")));
    assert_eq!(chat.items.len(), 1);
}

#[test]
fn history_replays_turns_with_their_errors_and_merges_with_what_is_already_there() {
    let (mut c, mut thread) = conversation();
    let turns = [
        json!({"id": "t1", "status": "failed",
            "error": {"message": "{\"error\":{\"message\":\"Requête refusée\"}}"}}),
        json!({"id": "t2", "status": "inProgress"}),
    ];
    let user = json!({"type": "userMessage", "id": "u1", "content": [
        {"type": "text", "text": "erreur"}, {"type": "localImage", "path": "/x.png"}]});
    let entries = [
        json!({"turnId": "t1", "item": user}),
        json!({"turnId": "t2", "item": command("inProgress")}),
    ];
    c.history(&mut thread, "main", &turns, &entries);
    let all = contents(&thread);
    assert_eq!(all[0], ChatContent::User { text: "erreur".into(), images: 1 });
    let error = Some("Requête refusée".to_owned());
    assert_eq!(all[1], ChatContent::Notice { kind: NoticeKind::Error, text: error });
    assert!(matches!(&all[2], ChatContent::Tool(tool) if tool.state == ToolState::Running));
    assert_eq!(c.turn.as_deref(), Some("t2"));

    let revision = thread.revision();
    c.history(&mut thread, "main", &turns, &entries);
    assert_eq!(thread.revision(), revision, "relire ne change rien");

    // Des éléments plus anciens que la liste des tours ne sont pas pris pour du travail en cours.
    let (mut c, mut thread) = conversation();
    let older = json!({"turnId": "t0", "item": command("inProgress")});
    c.history(&mut thread, "main", &turns, &[older, entries[0].clone()]);
    assert!(matches!(&contents(&thread)[0], ChatContent::Tool(t) if t.state == ToolState::Stopped));
    assert!(matches!(contents(&thread)[1], ChatContent::User { .. }));
}

#[test]
fn plan_updates_and_reasoning_summaries() {
    let (mut c, mut thread) = conversation();
    let reasoning = json!({"type": "reasoning", "id": "rs", "summary": []});
    apply(
        &mut c,
        &mut thread,
        &[
            started(reasoning),
            event("item/reasoning/summaryTextDelta", json!({"itemId": "rs", "delta": "Un"})),
            event("item/reasoning/summaryPartAdded", json!({"itemId": "rs"})),
            event("item/reasoning/summaryTextDelta", json!({"itemId": "rs", "delta": "Deux"})),
            event(
                "turn/plan/updated",
                json!({"plan": [{"step": "Lire", "status": "completed"},
                {"step": "Écrire", "status": "inProgress"}]}),
            ),
            completed(json!({"type": "contextCompaction", "id": "cc"})),
        ],
    );
    let all = contents(&thread);
    assert_eq!(all[0], ChatContent::Reasoning { text: "Un\n\nDeux".into() });
    assert!(matches!(&all[1], ChatContent::Tool(tool) if tool.tasks.len() == 2));
    assert!(matches!(all[2], ChatContent::Notice { kind: NoticeKind::Compacted, .. }));
}

#[test]
fn slash_commands_go_to_the_terminal_unless_the_protocol_has_them() {
    for text in ["/model", "/review", "/status", "/exit", "/new "] {
        assert_eq!(route(text), Outgoing::Terminal, "{text}");
    }
    for text in ["bonjour", "/compact", "/skill-creator un outil", "/home/x ne marche pas"] {
        assert_eq!(route(text), Outgoing::Turn, "{text}");
    }
    let skills = commands::skills(&json!({"data": [{"skills": [
        {"name": "relire", "description": "Relit", "path": "/s/relire", "enabled": true},
        {"name": "eteinte", "description": "", "path": "/s/e", "enabled": false}]}]}));
    let input = commands::input("/relire ce fichier", &skills, &[]);
    assert_eq!(input[0]["text"], "$relire ce fichier");
    assert_eq!(input[1], json!({"type": "skill", "name": "relire", "path": "/s/relire"}));
    let input = commands::input("", &skills, &["/i/a.png".to_owned()]);
    assert_eq!(input, json!([{"type": "localImage", "path": "/i/a.png"}]));
    let listed = commands::list(skills);
    assert!(listed.iter().any(|c| c.name == "relire" && !c.terminal));
    assert!(listed.iter().any(|c| c.name == "model" && c.terminal));
    assert!(!listed.iter().any(|c| c.name == "exit" || c.name == "eteinte"));
}

/// Contre un vrai Codex d'un banc isolé : `RELAY_CODEX_HOME`, `RELAY_CODEX_THREAD`,
/// `RELAY_CODEX_CWD`, et `RELAY_CODEX_STEPS` (`say:texte`, `wait:ms`, `answer:choix`, `stop`,
/// `commands`, `agent`). N'affiche que les contenus du banc.
#[tokio::test]
#[ignore = "demande un Codex lancé par un banc"]
async fn follow_a_real_codex() {
    use std::sync::{Arc, Mutex};
    use std::time::Duration;

    let variable = |name: &str| std::env::var(name).expect(name);
    let thread = Arc::new(Mutex::new(Thread::default()));
    let codex = super::Codex::follow(
        variable("RELAY_CODEX_HOME").into(),
        variable("RELAY_CODEX_THREAD"),
        variable("RELAY_CODEX_CWD").into(),
        Arc::clone(&thread),
        || {},
    );
    let mut position = Position::default();
    let mut show = |label: &str| {
        let chat = super::lock(&thread).page(&position);
        println!("== {label} : {:?}, occupé {}, complet {}", chat.state, chat.busy, chat.full);
        let count = chat.items.len();
        for item in chat.items.iter().skip(count.saturating_sub(8)) {
            println!("   {} {}", item.order, serde_json::to_string(&item.content).unwrap());
        }
        for request in &chat.requests {
            println!("   DEMANDE {}", serde_json::to_string(request).unwrap());
        }
        for agent in &chat.agents {
            println!("   AGENT {}", serde_json::to_string(agent).unwrap());
        }
        position = Position { epoch: Some(chat.epoch), since: Some(chat.revision), before: None };
    };
    tokio::time::sleep(Duration::from_millis(2500)).await;
    show("départ");
    for step in variable("RELAY_CODEX_STEPS").split(';') {
        let (what, argument) = step.split_once(':').unwrap_or((step, ""));
        match what {
            "say" => println!("== envoi {argument} : {:?}", codex.send(argument, &[]).await),
            "wait" => tokio::time::sleep(Duration::from_millis(argument.parse().unwrap())).await,
            "stop" => println!("== arrêt : {:?}", codex.interrupt().await),
            "answer" => {
                let request = super::lock(&thread).requests().first().cloned().expect("demande");
                let reply = match request.content {
                    RequestContent::Questions { ref questions } => ChatReply::Answers {
                        answers: [(questions[0].id.clone(), vec![argument.to_owned()])].into(),
                    },
                    _ => ChatReply::Choice { id: argument.to_owned(), message: None },
                };
                println!("== réponse : {:?}", codex.reply(&request.id, reply.clone()).await);
                println!("== seconde réponse : {:?}", codex.reply(&request.id, reply).await);
            }
            "commands" => {
                let listed = codex.commands().await.unwrap();
                let names: Vec<_> = listed.iter().map(|command| command.name.as_str()).collect();
                println!("== {} commandes, dernières {:?}", names.len(), &names[names.len() - 6..]);
            }
            "agent" => {
                let agent = super::lock(&thread).page(&Position::default()).agents[0].id.clone();
                let chat = codex.read_agent(&agent, &Position::default()).await.unwrap();
                println!("== sous-agent : {} éléments, {:?}", chat.items.len(), chat.state);
                for item in chat.items.iter().rev().take(3) {
                    println!("   {}", serde_json::to_string(&item.content).unwrap());
                }
            }
            other => panic!("étape inconnue {other}"),
        }
        show(step);
    }
}
