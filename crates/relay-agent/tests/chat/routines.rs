//! Tâches programmées et demandes enregistrées, avec le même décor que le chat. L'heure n'est pas
//! attendue : le fichier d'état est avancé ou reculé pendant que l'agent est arrêté.

use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{Duration, Instant};

use hyper::{Method, StatusCode};
use serde_json::{Value, json};

use super::Stage;

const MINUTE: i64 = 60_000;

fn folder(stage: &Stage, name: &str) -> PathBuf {
    let path = stage.paths.home.join(name);
    std::fs::create_dir_all(&path).unwrap();
    path
}

/// Tous les jours à 9 h, à Paris.
fn daily(cwd: &Path, text: &str) -> Value {
    json!({
        "name": "Veille du matin",
        "text": text,
        "kind": "claude",
        "cwd": cwd,
        "rhythm": { "type": "weekly", "at": "09:00", "days":
            ["monday", "tuesday", "wednesday", "thursday", "friday", "saturday", "sunday"] },
        "timezone": "Europe/Paris",
        "enabled": true,
    })
}

async fn create(stage: &Stage, settings: Value) -> Value {
    let (status, routine) = stage.call(Method::POST, "/v1/routines", Some(settings)).await;
    assert_eq!(status, StatusCode::CREATED, "{routine}");
    routine
}

async fn until(stage: &Stage, what: &str, ready: impl Fn(&Value) -> bool) -> Value {
    let start = Instant::now();
    loop {
        let (_, routines) = stage.call(Method::GET, "/v1/routines", None).await;
        if ready(&routines[0]) {
            return routines[0].clone();
        }
        assert!(start.elapsed() < Duration::from_secs(60), "attente : {what}\n{routines:#}");
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
}

async fn sessions(stage: &Stage) -> Vec<Value> {
    let (_, sessions) = stage.call(Method::GET, "/v1/sessions", None).await;
    sessions.as_array().unwrap().clone()
}

/// Lance la tâche à la main et attend que ce passage atteigne `outcome`.
async fn run(stage: &Stage, id: &str, outcome: &str) -> Value {
    let path = format!("/v1/routines/{id}/run");
    let (status, routine) = stage.call(Method::POST, &path, None).await;
    assert_eq!(status, StatusCode::ACCEPTED, "{routine}");
    let run = routine["runs"][0]["id"].clone();
    let routine = until(stage, outcome, |routine| {
        routine["runs"][0]["id"] == run && routine["runs"][0]["outcome"] == outcome
    })
    .await;
    routine["runs"][0].clone()
}

fn saved(stage: &Stage) -> Value {
    let file = stage.paths.state().join("routines.json");
    serde_json::from_slice(&std::fs::read(file).unwrap()).unwrap()
}

/// Agent arrêté : change ce qu'il a rangé.
fn rewrite(stage: &Stage, change: impl FnOnce(&mut Value)) {
    let mut tasks = saved(stage);
    change(&mut tasks);
    std::fs::write(stage.paths.state().join("routines.json"), tasks.to_string()).unwrap();
}

#[tokio::test(flavor = "multi_thread")]
async fn a_routine_leaves_on_time_finishes_and_keeps_its_answer() {
    let mut stage = Stage::new();
    let project = folder(&stage, "veille");
    stage.start().await;
    let mut settings = daily(&project, "Regarde les horaires");
    let at = relay_agent::util::now_ms() + 2_000;
    settings["rhythm"] = json!({ "type": "once", "at_ms": at });
    let routine = create(&stage, settings).await;
    assert_eq!((&routine["next_at_ms"], &routine["runs"]), (&json!(at), &json!([])));
    assert!(sessions(&stage).await.is_empty());

    let done = until(&stage, "fin", |routine| routine["runs"][0]["outcome"] == "done").await;
    let run = &done["runs"][0];
    assert_eq!((&run["at_ms"], &run["reason"]), (&json!(at), &Value::Null));
    assert!(run["ended_at_ms"].as_i64().unwrap() > at);
    assert!(run["summary"].as_str().unwrap().starts_with("Reçu : Regarde les horaires"), "{run}");
    // Passée, elle s'arrête et reste visible.
    assert_eq!((&done["enabled"], &done["next_at_ms"]), (&json!(false), &Value::Null));
    let open = sessions(&stage).await;
    assert_eq!(open.len(), 1);
    assert_eq!((&open[0]["id"], &open[0]["name"]), (&run["session_id"], &json!("Veille du matin")));

    // Le résumé de ce jour montre le passage, celui d'un autre jour non.
    let today = jiff::Timestamp::from_millisecond(at).unwrap().to_string();
    for (day, runs) in [(&today[..10], json!([run])), ("2020-01-01", json!([]))] {
        let path = format!("/v1/digest?timezone=UTC&day={day}");
        let (_, digest) = stage.call(Method::GET, &path, None).await;
        let routines = digest["routines"].as_array().unwrap().iter();
        assert_eq!(routines.map(|one| one["run"].clone()).collect::<Value>(), runs, "{digest:#}");
    }

    // Retirée, sa session reste.
    let path = format!("/v1/routines/{}", done["id"].as_str().unwrap());
    assert_eq!(stage.call(Method::DELETE, &path, None).await.0, StatusCode::NO_CONTENT);
    assert_eq!(stage.call(Method::DELETE, &path, None).await.0, StatusCode::NOT_FOUND);
    assert_eq!(sessions(&stage).await.len(), 1);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_restarted_agent_follows_its_run_and_never_leaves_twice() {
    let mut stage = Stage::new();
    let project = folder(&stage, "veille");
    stage.start().await;
    let routine = create(&stage, daily(&project, "patience")).await;
    let id = routine["id"].as_str().unwrap().to_owned();
    let path = format!("/v1/routines/{id}/run");
    assert_eq!(stage.call(Method::POST, &path, None).await.0, StatusCode::ACCEPTED);
    let started = until(&stage, "session", |routine| {
        routine["runs"][0]["session_id"].is_string() && routine["runs"][0]["outcome"] == "running"
    })
    .await;
    let session = started["runs"][0]["session_id"].as_str().unwrap().to_owned();
    stage.chat(&session, "au travail", |chat| chat["busy"] == true).await;
    let (status, refused) = stage.call(Method::POST, &path, None).await;
    assert_eq!(
        (status, &refused["error"]["code"]),
        (StatusCode::CONFLICT, &json!("still_running"))
    );

    stage.kill();
    stage.start().await;
    let done = until(&stage, "fin", |routine| routine["runs"][0]["outcome"] == "done").await;
    assert_eq!(done["runs"].as_array().unwrap().len(), 1, "{done}");
    assert_eq!(done["runs"][0]["summary"], "J'ai pris mon temps.");
    assert_eq!(sessions(&stage).await.len(), 1);

    // Arrêté entre la note et l'ouverture : noté en échec, pas relancé.
    stage.kill();
    rewrite(&stage, |tasks| {
        let run = &mut tasks[0]["runs"][0];
        (run["outcome"], run["session_id"]) = (json!("running"), Value::Null);
    });
    stage.start().await;
    let failed = until(&stage, "échec", |routine| routine["runs"][0]["outcome"] == "failed").await;
    assert_eq!(failed["runs"][0]["reason"], "agent_restarted");
    tokio::time::sleep(Duration::from_secs(3)).await;
    assert_eq!(sessions(&stage).await.len(), 1);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_passage_too_late_is_noted_and_a_short_delay_still_leaves() {
    let mut stage = Stage::new();
    let project = folder(&stage, "veille");
    stage.start().await;
    create(&stage, daily(&project, "Bonjour")).await;
    let set_next = |stage: &Stage, late: i64| {
        let at = relay_agent::util::now_ms() - late;
        rewrite(stage, |tasks| tasks[0]["next_at_ms"] = json!(at));
        at
    };

    // Deux jours éteint. Le faux passage tombe hors de l'heure de grâce, comme le suivant.
    stage.kill();
    let missed = set_next(&stage, 48 * 60 * MINUTE);
    // Le rythme est réglé loin de l'heure qu'il est, pour qu'aucun passage du jour ne parte.
    let hour = (relay_agent::util::now_ms() / (60 * MINUTE) + 12) % 24;
    rewrite(&stage, |tasks| {
        tasks[0]["settings"]["timezone"] = json!("UTC");
        tasks[0]["settings"]["rhythm"]["at"] = json!(format!("{hour:02}:00"));
    });
    stage.start().await;
    let skipped = until(&stage, "manqué", |routine| routine["runs"][0].is_object()).await;
    let run = &skipped["runs"][0];
    assert_eq!(
        (&run["outcome"], &run["reason"], &run["at_ms"]),
        (&json!("skipped"), &json!("server_off"), &json!(missed))
    );
    assert!(skipped["next_at_ms"].as_i64().unwrap() > relay_agent::util::now_ms());
    tokio::time::sleep(Duration::from_secs(3)).await;
    let (_, routines) = stage.call(Method::GET, "/v1/routines", None).await;
    assert_eq!(routines[0]["runs"].as_array().unwrap().len(), 1);
    assert!(sessions(&stage).await.is_empty());

    stage.kill();
    let late = set_next(&stage, 59 * MINUTE);
    stage.start().await;
    let done = until(&stage, "fin", |routine| routine["runs"][0]["outcome"] == "done").await;
    assert_eq!(done["runs"][0]["at_ms"], json!(late));
    assert_eq!(sessions(&stage).await.len(), 1);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_routine_keeps_its_copy_and_closes_only_a_session_left_at_rest() {
    let mut stage = Stage::new();
    let project = folder(&stage, "repos/veille");
    let home = stage.paths.home.clone();
    let git = |args: &[&str]| {
        let mut command = Command::new("git");
        command.env_clear().env("HOME", &home).env("PATH", "/usr/bin:/bin");
        command.args(["-c", "user.name=Essai", "-c", "user.email=essai@example.com"]).args(args);
        let output = command.current_dir(&project).output().unwrap();
        assert!(output.status.success(), "git {args:?}");
        String::from_utf8(output.stdout).unwrap()
    };
    git(&["init", "-q", "-b", "main"]);
    git(&["commit", "-qm", "Début", "--allow-empty"]);
    stage.start().await;
    let mut settings = daily(&project, "Fais le point");
    settings["copy"] = json!(true);
    let routine = create(&stage, settings.clone()).await;
    let id = routine["id"].as_str().unwrap();
    let copy = stage.paths.home.join("worktrees/veille-veille-du-matin");

    let first = run(&stage, id, "done").await;
    std::fs::write(copy.join("notes"), "gardées").unwrap();
    let second = run(&stage, id, "done").await;
    let open = sessions(&stage).await;
    assert_eq!(open.len(), 1, "la première est fermée : {open:?}");
    assert_eq!((&open[0]["id"], &open[0]["cwd"]), (&second["session_id"], &json!(copy)));
    assert_ne!(first["session_id"], second["session_id"]);
    assert_eq!(git(&["worktree", "list"]).lines().count(), 2);
    assert_eq!(git(&["branch", "--list", "veille-du-matin*"]).lines().count(), 1);
    assert_eq!(std::fs::read_to_string(copy.join("notes")).unwrap(), "gardées");

    // Une question attend dans la session du passage fini : elle n'est pas fermée.
    let kept = second["session_id"].as_str().unwrap();
    stage.ask(kept, "question").await;
    run(&stage, id, "done").await;
    let open = sessions(&stage).await;
    assert_eq!(open.len(), 2, "{open:?}");
    assert!(open.iter().any(|session| session["id"] == kept));

    // Supprimée puis refaite sous le même nom : l'ancienne copie reste, la nouvelle a la sienne.
    let (status, _) = stage.call(Method::DELETE, &format!("/v1/routines/{id}"), None).await;
    assert_eq!(status, 204);
    let again = create(&stage, settings).await;
    run(&stage, again["id"].as_str().unwrap(), "done").await;
    assert_eq!(git(&["branch", "--list", "veille-du-matin*"]).lines().count(), 2);
    assert_eq!(std::fs::read_to_string(copy.join("notes")).unwrap(), "gardées");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_waiting_run_and_refused_settings_say_why() {
    let mut stage = Stage::new();
    let project = folder(&stage, "veille");
    stage.start().await;
    let refused = [
        ("/name", json!("  "), "invalid_name"),
        ("/name", json!("a".repeat(81)), "invalid_name"),
        ("/text", json!(" \n"), "invalid_message"),
        ("/kind", json!("shell"), "invalid_tool"),
        ("/cwd", json!("/nulle/part"), "folder_not_found"),
        ("/timezone", json!("Europe/Atlantide"), "invalid_timezone"),
        ("/rhythm/days", json!([]), "invalid_days"),
        ("/rhythm/at", json!("25:00"), "invalid_time"),
        ("/rhythm", json!({ "type": "monthly", "day": 32, "at": "09:00" }), "invalid_day"),
        ("/rhythm", json!({ "type": "once", "at_ms": 1 }), "time_passed"),
    ];
    for (field, value, code) in refused {
        let mut settings = daily(&project, "Bonjour");
        *settings.pointer_mut(field).unwrap() = value;
        let (status, body) = stage.call(Method::POST, "/v1/routines", Some(settings)).await;
        assert!(status.is_client_error(), "{body}");
        assert_eq!(body["error"]["code"], code, "{field} : {body}");
    }
    let mut settings = daily(&project, "Bonjour");
    settings["copy"] = json!(true);
    let (_, body) = stage.call(Method::POST, "/v1/routines", Some(settings)).await;
    assert_eq!(body["error"]["code"], "not_a_git_repository", "{body}");

    let routine = create(&stage, daily(&project, "autorisation")).await;
    let id = routine["id"].as_str().unwrap();
    let waiting = run(&stage, id, "waiting").await;
    // Aucun droit de plus : l'autorisation attend l'utilisateur.
    let session = waiting["session_id"].as_str().unwrap();
    assert!(stage.waiting(session).await);
    stage.call(Method::DELETE, &format!("/v1/sessions/{session}"), None).await;
    let failed = until(&stage, "fermée", |routine| routine["runs"][0]["outcome"] == "failed").await;
    assert_eq!(
        (&failed["runs"][0]["reason"], &failed["runs"][0]["session_id"]),
        (&json!("session_closed"), &Value::Null)
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn saved_prompts_are_listed_by_name_and_survive_a_restart() {
    let mut stage = Stage::new();
    stage.start().await;
    let add = async |stage: &Stage, body: Value| {
        stage.call(Method::POST, "/v1/prompts", Some(body)).await
    };
    let (status, second) = add(&stage, json!({ "name": "relire", "text": "Relis" })).await;
    assert_eq!(status, StatusCode::CREATED, "{second}");
    add(&stage, json!({ "name": "Corriger", "text": "Corrige", "project_path": "/srv/site" }))
        .await;
    for (body, code) in [
        (json!({ "name": "", "text": "x" }), "invalid_name"),
        (json!({ "name": "x", "text": "" }), "invalid_message"),
        (json!({ "name": "x", "text": "x", "project_path": "site" }), "invalid_project_path"),
    ] {
        let (status, refused) = add(&stage, body).await;
        assert_eq!(
            (status, &refused["error"]["code"]),
            (StatusCode::UNPROCESSABLE_ENTITY, &json!(code))
        );
    }
    let path = format!("/v1/prompts/{}", second["id"].as_str().unwrap());
    let changed = json!({ "name": "Ajouter", "text": "Ajoute" });
    assert_eq!(stage.call(Method::PUT, &path, Some(changed)).await.0, StatusCode::OK);

    stage.kill();
    stage.start().await;
    let (_, listed) = stage.call(Method::GET, "/v1/prompts", None).await;
    assert_eq!(
        (&listed[0]["name"], &listed[1]["name"], &listed[1]["project_path"]),
        (&json!("Ajouter"), &json!("Corriger"), &json!("/srv/site"))
    );
    assert_eq!(stage.call(Method::DELETE, &path, None).await.0, StatusCode::NO_CONTENT);
    let (status, gone) = stage.call(Method::DELETE, &path, None).await;
    assert_eq!(
        (status, &gone["error"]["code"]),
        (StatusCode::NOT_FOUND, &json!("prompt_not_found"))
    );
}
