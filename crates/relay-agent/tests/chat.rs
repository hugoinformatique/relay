//! Le mode chat de bout en bout : vrai agent, vrai tmux, faux `claude` de démonstration, dans un
//! home jetable. Le contrat est appelé par la socket d'administration, qui ne demande pas de jeton.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::os::unix::fs::{PermissionsExt, symlink};
use std::path::Path;
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

use http_body_util::{BodyExt, Full};
use hyper::{Method, Request, StatusCode};
use hyper_util::rt::TokioIo;
use relay_agent::paths::Paths;
use serde_json::{Value, json};
use tokio::io::AsyncReadExt;
use tokio::net::{UnixListener, UnixStream};

#[path = "chat/routines.rs"]
mod routines;

const BINARY: &str = env!("CARGO_BIN_EXE_relay-agent");
const FAKE_CLAUDE: &str = include_str!("../../relay-client/dev/claude.js");

struct Stage {
    dir: tempfile::TempDir,
    paths: Paths,
    agent: Option<Child>,
}

impl Stage {
    fn new() -> Self {
        let dir = tempfile::tempdir().unwrap();
        let paths = Paths::at(dir.path().canonicalize().unwrap());
        std::fs::create_dir_all(paths.config()).unwrap();
        std::fs::write(paths.config().join("config.json"), r#"{"port":0,"tailscale":false}"#)
            .unwrap();
        std::fs::create_dir_all(paths.home.join("atelier-velo")).unwrap();
        std::fs::create_dir_all(paths.home.join(".local/bin")).unwrap();
        let stage = Self { dir, paths, agent: None };
        stage.program("claude", FAKE_CLAUDE);
        // Celle de la machine ne doit jamais être touchée.
        stage.program("crontab", "#!/bin/sh\nexit 0\n");
        symlink(BINARY, stage.paths.binary()).unwrap();
        // Le faux Claude est écrit pour Node, qui n'est pas dans /usr/bin partout.
        let path = std::env::var_os("PATH").unwrap();
        let node =
            std::env::split_paths(&path).map(|dir| dir.join("node")).find(|node| node.is_file());
        symlink(node.expect("Node est nécessaire"), stage.paths.home.join(".local/bin/node"))
            .unwrap();
        stage
    }

    fn program(&self, name: &str, body: &str) {
        let path = self.paths.home.join(".local/bin").join(name);
        std::fs::write(&path, body).unwrap();
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).unwrap();
    }

    fn command(&self, program: impl AsRef<Path>) -> Command {
        let mut command = Command::new(program.as_ref());
        let path = format!("{}:/usr/bin:/bin", self.paths.home.join(".local/bin").display());
        command
            .env_clear()
            .env("HOME", &self.paths.home)
            .env("PATH", path)
            .env("LANG", "C.UTF-8")
            .current_dir(&self.paths.home)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null());
        command
    }

    async fn start(&mut self) {
        self.agent = Some(self.command(BINARY).args(["run", "--detached"]).spawn().unwrap());
        let start = Instant::now();
        while self.try_call(Method::GET, "/v1/health", None).await.is_none() {
            assert!(start.elapsed() < Duration::from_secs(15), "l'agent ne répond pas");
            tokio::time::sleep(Duration::from_millis(30)).await;
        }
    }

    fn kill(&mut self) {
        let mut agent = self.agent.take().unwrap();
        agent.kill().unwrap();
        agent.wait().unwrap();
    }

    /// La version du serveur : une autre ne saurait pas forcément lui parler.
    fn tmux(&self) -> Command {
        let bundled = self.paths.bundled_tmux();
        let binary = if bundled.exists() { bundled } else { "tmux".into() };
        let mut command = self.command(binary);
        command.arg("-S").arg(self.paths.tmux_socket());
        command
    }

    fn keys(&self, session: &str, key: &str) {
        let target = format!("={session}:");
        let status = self.tmux().args(["send-keys", "-t", &target, key]).status().unwrap();
        assert!(status.success());
    }

    async fn try_call(
        &self,
        method: Method,
        path: &str,
        body: Option<Value>,
    ) -> Option<(StatusCode, Value)> {
        let body = body.map(|body| body.to_string().into_bytes()).unwrap_or_default();
        self.request(method, path, "application/json", body).await
    }

    async fn upload(&self, path: &str, data: &[u8]) -> (StatusCode, Value) {
        let sent = self.request(Method::POST, path, "application/octet-stream", data.to_vec());
        sent.await.expect("l'agent ne répond pas")
    }

    async fn request(
        &self,
        method: Method,
        path: &str,
        kind: &str,
        body: Vec<u8>,
    ) -> Option<(StatusCode, Value)> {
        let stream = UnixStream::connect(self.paths.admin_socket()).await.ok()?;
        let (mut sender, connection) =
            hyper::client::conn::http1::handshake(TokioIo::new(stream)).await.ok()?;
        tokio::spawn(connection);
        let request = Request::builder()
            .method(method)
            .uri(path)
            .header("host", "relay")
            .header("content-type", kind)
            .body(Full::new(bytes::Bytes::from(body)))
            .unwrap();
        let response = sender.send_request(request).await.ok()?;
        let status = response.status();
        let body = response.into_body().collect().await.ok()?.to_bytes();
        Some((status, serde_json::from_slice(&body).unwrap_or(Value::Null)))
    }

    async fn call(&self, method: Method, path: &str, body: Option<Value>) -> (StatusCode, Value) {
        self.try_call(method, path, body).await.expect("l'agent ne répond pas")
    }

    /// Relit le fil jusqu'à ce qu'il convienne.
    async fn chat(&self, session: &str, what: &str, ready: impl Fn(&Value) -> bool) -> Value {
        let path = format!("/v1/sessions/{session}/chat");
        let start = Instant::now();
        loop {
            let (status, chat) = self.call(Method::GET, &path, None).await;
            assert_eq!(status, StatusCode::OK, "{chat}");
            if ready(&chat) {
                return chat;
            }
            assert!(start.elapsed() < Duration::from_secs(20), "attente : {what}\n{chat:#}");
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
    }

    async fn idle(&self, session: &str) -> Value {
        self.chat(session, "repos", |chat| chat["busy"] == false && requests(chat).is_empty()).await
    }

    async fn send(&self, session: &str, text: &str) -> (StatusCode, Value) {
        let path = format!("/v1/sessions/{session}/chat/messages");
        self.call(Method::POST, &path, Some(json!({ "text": text }))).await
    }

    /// Envoie un message et rend la demande qu'il provoque.
    async fn ask(&self, session: &str, text: &str) -> Value {
        let (status, body) = self.send(session, text).await;
        assert_eq!(status, StatusCode::ACCEPTED, "{body}");
        let chat = self.chat(session, text, |chat| !requests(chat).is_empty()).await;
        requests(&chat)[0].clone()
    }

    async fn reply(&self, session: &str, request: &Value, reply: Value) -> (StatusCode, Value) {
        let id = request["id"].as_str().unwrap();
        let path = format!("/v1/sessions/{session}/chat/requests/{id}");
        self.call(Method::POST, &path, Some(reply)).await
    }

    async fn waiting(&self, session: &str) -> bool {
        let (_, body) = self.call(Method::GET, &format!("/v1/sessions/{session}"), None).await;
        body["waiting"] == true
    }
}

impl Drop for Stage {
    fn drop(&mut self) {
        if let Some(mut agent) = self.agent.take() {
            let _ = agent.kill();
            let _ = agent.wait();
        }
        let _ = self.tmux().arg("kill-server").status();
        let _ =
            self.command("pkill").args(["-f", &format!("{}/", self.dir.path().display())]).status();
    }
}

fn requests(chat: &Value) -> &[Value] {
    chat["requests"].as_array().map(Vec::as_slice).unwrap()
}

/// Appels de l'outil `name` dans le fil, du plus ancien au plus récent.
fn tools<'a>(chat: &'a Value, name: &str) -> Vec<&'a Value> {
    let items = chat["items"].as_array().unwrap().iter();
    items.map(|item| &item["content"]).filter(|content| content["name"] == name).collect()
}

fn says(chat: &Value, words: &str) -> bool {
    let items = chat["items"].as_array().unwrap();
    items.iter().any(|item| {
        item["content"]["type"] == "assistant"
            && item["content"]["streaming"] == false
            && item["content"]["text"].as_str().unwrap().contains(words)
    })
}

#[tokio::test(flavor = "multi_thread")]
async fn sub_agents_show_under_their_session_without_a_reader() {
    let mut stage = Stage::new();
    stage.start().await;
    let request = json!({ "kind": "claude", "cwd": "~/atelier-velo" });
    let (status, session) = stage.call(Method::POST, "/v1/sessions", Some(request)).await;
    assert_eq!(status, StatusCode::CREATED, "{session}");

    // Personne n'ouvre le chat : la liste des sessions suffit à les voir travailler.
    let start = Instant::now();
    let agents = loop {
        let (_, sessions) = stage.call(Method::GET, "/v1/sessions", None).await;
        let agents = sessions[0]["agents"].clone();
        if agents.as_array().is_some_and(|agents| agents.len() == 2) {
            break agents;
        }
        assert!(start.elapsed() < Duration::from_secs(20), "{sessions}");
        tokio::time::sleep(Duration::from_millis(100)).await;
    };
    assert_eq!(
        (&agents[0]["title"], &agents[0]["state"]),
        (&json!("Relire les horaires"), &json!("done"))
    );
    assert_eq!(
        (&agents[1]["title"], &agents[1]["state"]),
        (&json!("Relire la grille des tarifs"), &json!("running"))
    );

    // Un sous-agent s'ouvre par l'identifiant montré sous la session.
    let (session, agent) =
        (session["id"].as_str().unwrap(), agents[1]["id"].as_str().unwrap().to_owned());
    let path = format!("/v1/sessions/{session}/chat/agents/{agent}");
    let (status, thread) = stage.call(Method::GET, &path, None).await;
    assert_eq!((status, &thread["busy"]), (StatusCode::OK, &json!(true)), "{thread}");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_new_folder_is_approved_from_the_chat() {
    let mut stage = Stage::new();
    let demo = stage.paths.home.join(".demo");
    std::fs::create_dir_all(&demo).unwrap();
    std::fs::write(demo.join("ask-folder"), "").unwrap();
    stage.start().await;
    let open = |folder: &str| json!({ "kind": "claude", "cwd": folder });
    let asks = |chat: &Value| chat["requests"][0]["content"]["type"] == "folder";

    let (_, session) = stage.call(Method::POST, "/v1/sessions", Some(open("~/atelier-velo"))).await;
    let session = session["id"].as_str().unwrap().to_owned();
    let chat = stage.chat(&session, "dossier à approuver", asks).await;
    assert_eq!(chat["state"], "starting");
    let content = &chat["requests"][0]["content"];
    assert!(content["path"].as_str().unwrap().ends_with("/atelier-velo"), "{content}");
    // La session attend aussi dans la liste, que lit la barre de menus.
    let (_, listed) = stage.call(Method::GET, &format!("/v1/sessions/{session}"), None).await;
    assert_eq!(listed["waiting"], true);
    // Un message tapé trop tôt validerait la mauvaise ligne.
    assert_eq!(stage.send(&session, "bonjour").await.0, StatusCode::CONFLICT);

    let answer = async |stage: &Stage, session: &str, chat: &Value, id: &str| {
        let request = chat["requests"][0]["id"].as_str().unwrap();
        let path = format!("/v1/sessions/{session}/chat/requests/{request}");
        let reply = json!({ "type": "choice", "id": id, "message": null });
        stage.call(Method::POST, &path, Some(reply)).await
    };
    let (status, body) = answer(&stage, &session, &chat, "allow").await;
    assert!(status.is_success(), "{body}");
    assert_eq!(answer(&stage, &session, &chat, "allow").await.0, StatusCode::CONFLICT);
    let ready = |chat: &Value| chat["state"] == "ready" && chat["requests"] == json!([]);
    stage.chat(&session, "conversation ouverte", ready).await;

    // Refusé, l'outil se ferme ; approuvé pour toujours, le dossier suivant s'ouvre sans demander.
    let (_, second) = stage.call(Method::POST, "/v1/sessions", Some(open("~"))).await;
    let second = second["id"].as_str().unwrap().to_owned();
    let chat = stage.chat(&second, "dossier à refuser", asks).await;
    assert!(answer(&stage, &second, &chat, "deny").await.0.is_success());
    stage.chat(&second, "outil fermé", |chat| chat["state"] == "closed").await;

    let (_, third) = stage.call(Method::POST, "/v1/sessions", Some(open("~"))).await;
    let third = third["id"].as_str().unwrap().to_owned();
    let chat = stage.chat(&third, "dossier à toujours approuver", asks).await;
    assert!(answer(&stage, &third, &chat, "always").await.0.is_success());
    let (_, setting) = stage.call(Method::GET, "/v1/folders/trust", None).await;
    assert_eq!(setting, json!({ "enabled": true }));
    std::fs::create_dir_all(stage.paths.home.join("neuf")).unwrap();
    let (_, fourth) = stage.call(Method::POST, "/v1/sessions", Some(open("~/neuf"))).await;
    let fourth = fourth["id"].as_str().unwrap().to_owned();
    stage.chat(&fourth, "ouvert sans demander", ready).await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_conversation_is_read_and_answered_from_the_api() {
    let mut stage = Stage::new();
    stage.start().await;
    let request = json!({ "kind": "claude", "cwd": "~/atelier-velo" });
    let (status, session) = stage.call(Method::POST, "/v1/sessions", Some(request)).await;
    assert_eq!(status, StatusCode::CREATED, "{session}");
    let session = session["id"].as_str().unwrap().to_owned();

    // Ce que la session a déjà fait, avec ses modifications et ses sous-agents.
    let chat = stage
        .chat(&session, "démonstration", |chat| {
            chat["state"] == "ready" && says(chat, "encore en cours")
        })
        .await;
    assert_eq!(chat["items"][0]["content"]["type"], "user");
    let edit = tools(&chat, "Edit")[0];
    assert_eq!(
        (&edit["subject"], &edit["files"][0]["added"]),
        (&json!("src/horaires.ts"), &json!(2))
    );
    assert_eq!(tools(&chat, "Agent")[0]["state"], "done");
    assert_eq!(tools(&chat, "Agent")[1]["state"], "running");
    let states: Vec<_> =
        chat["agents"].as_array().unwrap().iter().map(|agent| agent["state"].clone()).collect();
    assert_eq!(states, ["done", "running"]);
    let agent = chat["agents"][0]["id"].as_str().unwrap();
    let path = format!("/v1/sessions/{session}/chat/agents/{agent}");
    let (status, thread) = stage.call(Method::GET, &path, None).await;
    assert_eq!((status, tools(&thread, "Read").len()), (StatusCode::OK, 1), "{thread}");

    // La suite seulement, puis une réponse diffusée.
    let since = format!(
        "/v1/sessions/{session}/chat?epoch={}&since={}",
        chat["epoch"].as_str().unwrap(),
        chat["revision"]
    );
    let (_, rest) = stage.call(Method::GET, &since, None).await;
    assert_eq!((&rest["full"], rest["items"].as_array().unwrap().len()), (&json!(false), 0));
    let message = "bonjour\navec une seconde ligne";
    assert_eq!(stage.send(&session, message).await.0, StatusCode::ACCEPTED);
    stage
        .chat(&session, "texte en cours", |chat| {
            chat["items"]
                .as_array()
                .unwrap()
                .iter()
                .any(|item| item["content"]["streaming"] == true)
        })
        .await;
    let chat = stage.chat(&session, "réponse", |chat| says(chat, "sans rien modifier")).await;
    let users = chat["items"].as_array().unwrap().iter();
    assert!(users.clone().any(|item| item["content"]["text"] == message), "{chat:#}");
    let answers = users.filter(|item| {
        item["content"]["text"].as_str().is_some_and(|text| text.starts_with("Reçu"))
    });
    assert_eq!(answers.count(), 1, "le texte provisoire ne reste pas en double");
    stage.idle(&session).await;

    // Une image, avec puis sans texte.
    let png = b"\x89PNG\r\n\x1a\n....";
    let folder = format!("/v1/sessions/{session}/images");
    let (status, error) = stage.upload(&folder, b"pas une image").await;
    assert_eq!(
        (status, &error["error"]["code"]),
        (StatusCode::UNPROCESSABLE_ENTITY, &json!("invalid_image"))
    );
    let (status, saved) = stage.upload(&folder, png).await;
    assert_eq!(status, StatusCode::CREATED, "{saved}");
    let path = format!("/v1/sessions/{session}/chat/messages");
    for text in ["regarde", ""] {
        let message = json!({ "text": text, "images": [saved["id"], saved["id"]] });
        let (status, body) = stage.call(Method::POST, &path, Some(message)).await;
        assert_eq!(status, StatusCode::ACCEPTED, "{body}");
        stage
            .chat(&session, "images jointes", |chat| {
                let content = json!({ "type": "user", "text": text, "images": 2 });
                chat["items"].as_array().unwrap().iter().any(|item| item["content"] == content)
            })
            .await;
        stage.idle(&session).await;
    }
    let unknown = json!({ "text": "regarde", "images": ["../../sessions.json"] });
    let (status, _) = stage.call(Method::POST, &path, Some(unknown)).await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    let empty = json!({ "text": " ", "images": [] });
    assert_eq!(
        stage.call(Method::POST, &path, Some(empty)).await.0,
        StatusCode::UNPROCESSABLE_ENTITY
    );

    // Une question, répondue d'ici.
    let request = stage.ask(&session, "question").await;
    assert_eq!(request["content"]["type"], "questions");
    assert_eq!(request["content"]["questions"][1]["multiple"], true);
    assert!(stage.waiting(&session).await);
    assert_eq!(stage.send(&session, "trop tôt").await.1["error"]["code"], "request_pending");
    let answers = json!({ "type": "answers", "answers": {
        "q0": ["9h à 13h"], "q1": ["Révision", "Freins"],
    } });
    assert_eq!(stage.reply(&session, &request, answers.clone()).await.0, StatusCode::NO_CONTENT);
    let (status, body) = stage.reply(&session, &request, answers).await;
    assert_eq!((status, &body["error"]["code"]), (StatusCode::CONFLICT, &json!("request_closed")));
    let chat = stage.chat(&session, "réponses notées", |chat| says(chat, "C'est noté")).await;
    let given = &tools(&chat, "AskUserQuestion")[0]["answers"];
    assert_eq!(given[1]["answers"], json!(["Révision", "Freins"]));
    assert!(!stage.waiting(&session).await);
    stage.idle(&session).await;

    // Une autorisation refusée.
    let request = stage.ask(&session, "autorisation").await;
    assert_eq!(request["content"]["tool"]["files"][0]["path"], "src/components/Reservation.astro");
    assert_eq!(request["content"]["choices"][1]["effect"], "accept_edits");
    let deny = json!({ "type": "choice", "id": "deny", "message": "pas maintenant" });
    assert_eq!(stage.reply(&session, &request, deny).await.0, StatusCode::NO_CONTENT);
    let chat = stage.chat(&session, "refus", |chat| says(chat, "je ne modifie pas")).await;
    assert_eq!(tools(&chat, "Edit").last().unwrap()["state"], "denied");
    stage.idle(&session).await;

    // Réglée au terminal : la demande disparaît sans qu'on réponde ici.
    let request = stage.ask(&session, "autorisation").await;
    stage.keys(&session, "1");
    stage.chat(&session, "réglée au terminal", |chat| requests(chat).is_empty()).await;
    let approve = json!({ "type": "choice", "id": "allow", "message": null });
    assert_eq!(stage.reply(&session, &request, approve).await.0, StatusCode::CONFLICT);
    stage.idle(&session).await;
    assert!(!stage.waiting(&session).await);

    // L'agent redémarre pendant l'attente : la demande revient sous le même identifiant.
    let request = stage.ask(&session, "plan").await;
    assert_eq!(request["content"]["type"], "plan");
    stage.kill();
    stage.start().await;
    let chat = stage.chat(&session, "demande revenue", |chat| !requests(chat).is_empty()).await;
    assert_eq!(requests(&chat)[0]["id"], request["id"]);
    assert!(stage.waiting(&session).await);
    let approve = json!({ "type": "choice", "id": "edits", "message": null });
    assert_eq!(stage.reply(&session, &request, approve).await.0, StatusCode::NO_CONTENT);
    stage.chat(&session, "plan approuvé", |chat| says(chat, "Le plan est approuvé")).await;
    stage.idle(&session).await;

    let (status, commands) =
        stage.call(Method::GET, &format!("/v1/sessions/{session}/chat/commands"), None).await;
    assert_eq!(status, StatusCode::OK);
    assert!(commands.as_array().unwrap().iter().any(|command| command["name"] == "compact"));
    assert_eq!(stage.send(&session, "/compact").await.0, StatusCode::ACCEPTED);
    stage
        .chat(&session, "compactage", |chat| {
            let items = chat["items"].as_array().unwrap();
            items.iter().any(|item| item["content"]["kind"] == "compacted")
        })
        .await;
}

/// Un Codex dont le service ne démarre pas : version trop ancienne, service refusé.
const CODEX_WITHOUT_SERVICE: &str = r#"#!/bin/sh
[ "$1" = app-server ] && exit 1
echo "codex lance [$*]"
exec sleep 60
"#;

#[tokio::test(flavor = "multi_thread")]
async fn codex_starts_as_before_when_its_conversation_cannot_be_linked() {
    let mut stage = Stage::new();
    stage.program("codex", CODEX_WITHOUT_SERVICE);
    let day = stage.paths.home.join(".codex/sessions/2026/12/23");
    std::fs::create_dir_all(&day).unwrap();
    std::fs::write(day.join("rollout-2026-12-23T10-00-00-conv-1.jsonl"), "").unwrap();
    stage.start().await;
    let body = json!({"kind": "codex", "cwd": "atelier-velo"});
    let (status, session) = stage.call(Method::POST, "/v1/sessions", Some(body)).await;
    assert_eq!(status, StatusCode::CREATED, "{session}");
    let id = session["id"].as_str().unwrap().to_owned();

    let start = Instant::now();
    loop {
        let target = format!("={id}:");
        let mut capture = stage.tmux();
        capture.args(["capture-pane", "-p", "-t", &target]).stdout(Stdio::piped());
        let screen = String::from_utf8_lossy(&capture.output().unwrap().stdout).into_owned();
        // Ni `--remote` ni autre argument ajouté.
        if screen.contains("codex lance []") {
            break;
        }
        assert!(start.elapsed() < Duration::from_secs(20), "{screen}");
        tokio::time::sleep(Duration::from_millis(100)).await;
    }

    // Sans conversation certaine, le chat attend et n'écrit rien.
    stage.chat(&id, "attente", |chat| chat["state"] == "starting").await;
    let path = format!("/v1/sessions/{id}/chat/messages");
    let (status, error) = stage.call(Method::POST, &path, Some(json!({"text": "salut"}))).await;
    assert_eq!(status, StatusCode::CONFLICT);
    assert_eq!(error["error"]["code"], "session_starting");

    // Ce que le relais note, puis ce qu'il laisse quand Codex rend le terminal au shell.
    let link = stage.paths.state().join("codex").join(format!("{id}.link"));
    std::fs::create_dir_all(link.parent().unwrap()).unwrap();
    let session = format!("/v1/sessions/{id}");
    for noted in ["conv-1", "closed conv-1"] {
        std::fs::write(&link, noted).unwrap();
        // Laisse à l'agent le temps de relire la note.
        tokio::time::sleep(Duration::from_millis(2500)).await;
        let (_, seen) = stage.call(Method::GET, &session, None).await;
        assert_eq!(seen["conversation_id"], "conv-1", "{noted}");
    }
    stage.chat(&id, "quitté", |chat| chat["state"] == "closed").await;
    let (status, error) = stage.call(Method::POST, &path, Some(json!({"text": "salut"}))).await;
    assert_eq!(status, StatusCode::CONFLICT);
    assert_eq!(error["error"]["code"], "tool_closed");

    let (status, _) = stage.call(Method::DELETE, &format!("/v1/sessions/{id}"), None).await;
    assert_eq!(status, StatusCode::NO_CONTENT);
}

/// Chaque compte a son propre service Codex : celui que l'on quitte répondrait encore, avec le compte
/// à sa limite, si le chat ne changeait pas aussi.
#[tokio::test(flavor = "multi_thread")]
async fn the_chat_follows_codex_to_its_new_account() {
    let mut stage = Stage::new();
    let codex = "#!/bin/sh\n[ \"$1\" = login ] && echo Logged in && exit\n[ \"$1\" = app-server ] && exit 1\nexec sleep 60\n";
    stage.program("codex", codex);
    let home = stage.paths.home.clone();
    let service = |name: &str| {
        let dir = home.join(name);
        UnixListener::bind(dir.join("app-server-control/app-server-control.sock")).unwrap()
    };
    for name in [".codex", ".codex-perso"] {
        let dir = stage.paths.home.join(name);
        std::fs::create_dir_all(dir.join("sessions/2026/12/23")).unwrap();
        std::fs::create_dir_all(dir.join("app-server-control")).unwrap();
    }
    let first = service(".codex");
    let journal = "sessions/2026/12/23/rollout-2026-12-23T10-00-00-conv-1.jsonl";
    std::fs::write(stage.paths.home.join(".codex").join(journal), "{}\n").unwrap();
    stage.start().await;
    let perso = stage.paths.home.join(".codex-perso");
    let account = json!({ "tool": "codex", "label": "Perso", "config_dir": perso });
    let (status, known) = stage.call(Method::POST, "/v1/accounts", Some(account)).await;
    assert_eq!(status, StatusCode::CREATED, "{known}");
    let known = known["accounts"].as_array().unwrap();
    let other = known.iter().find(|account| account["label"] == "Perso").unwrap()["id"].clone();

    let (_, session) =
        stage.call(Method::POST, "/v1/sessions", Some(json!({ "kind": "codex" }))).await;
    let id = session["id"].as_str().unwrap();
    let link = stage.paths.state().join("codex").join(format!("{id}.link"));
    std::fs::create_dir_all(link.parent().unwrap()).unwrap();
    let reached = async |service: &UnixListener| {
        let start = Instant::now();
        loop {
            // Le relais écrit sa propre note en démarrant.
            std::fs::write(&link, "conv-1").unwrap();
            let wait = tokio::time::timeout(Duration::from_millis(500), service.accept());
            if let Ok(connected) = wait.await {
                return connected.unwrap().0;
            }
            assert!(start.elapsed() < Duration::from_secs(15), "service du compte jamais joint");
        }
    };
    let mut old = reached(&first).await;

    let path = format!("/v1/sessions/{id}/account");
    let (status, moved) =
        stage.call(Method::POST, &path, Some(json!({ "account_id": other }))).await;
    assert_eq!((status, &moved["conversation_id"]), (StatusCode::OK, &json!("conv-1")), "{moved}");
    assert!(perso.join(journal).is_file());
    let _new = reached(&service(".codex-perso")).await;
    // Plus personne ne parle à l'ancien.
    let ended = async { while old.read(&mut [0; 1024]).await.is_ok_and(|read| read > 0) {} };
    tokio::time::timeout(Duration::from_secs(5), ended).await.expect("ancien service encore suivi");
}

/// Quitter l'outil laisse un shell dans le terminal : un message y serait exécuté.
#[tokio::test(flavor = "multi_thread")]
async fn nothing_is_typed_in_the_shell_left_by_a_tool() {
    let mut stage = Stage::new();
    stage.start().await;
    let body = json!({"kind": "claude", "cwd": "atelier-velo"});
    let (status, session) = stage.call(Method::POST, "/v1/sessions", Some(body)).await;
    assert_eq!(status, StatusCode::CREATED, "{session}");
    let id = session["id"].as_str().unwrap().to_owned();
    stage.chat(&id, "prêt", |chat| chat["state"] == "ready").await;
    let answered = |text: &'static str| {
        move |chat: &Value| {
            let said = chat["items"].as_array().unwrap().iter().any(|item| {
                item["content"]["type"] == "assistant"
                    && item["content"]["text"].as_str().unwrap().contains(text)
            });
            said && chat["busy"] == false
        }
    };
    assert_eq!(stage.send(&id, "bonjour").await.0, StatusCode::ACCEPTED);
    let before = stage.chat(&id, "réponse", answered("Reçu : bonjour")).await;

    stage.keys(&id, "C-c");
    // Avant même que l'agent ait remarqué le départ, puis après.
    let start = Instant::now();
    let refused = loop {
        let (status, answer) = stage.send(&id, "touch INJECTE\ntouch INJECTE").await;
        if status == StatusCode::CONFLICT && answer["error"]["code"] == "tool_closed" {
            break answer;
        }
        assert!(start.elapsed() < Duration::from_secs(10), "{status} {answer}");
        tokio::time::sleep(Duration::from_millis(5)).await;
    };
    assert_eq!(refused["error"]["code"], "tool_closed");
    let after = stage.chat(&id, "fermé", |chat| chat["state"] == "closed").await;
    assert_eq!(after["busy"], false);
    assert!(!after["items"].as_array().unwrap().is_empty());
    let (status, _) = stage.send(&id, "touch INJECTE\ntouch INJECTE").await;
    assert_eq!(status, StatusCode::CONFLICT);
    tokio::time::sleep(Duration::from_millis(500)).await;
    assert!(!stage.paths.home.join("atelier-velo/INJECTE").exists());

    // Un shell occupé n'est pas fermé sous les pieds de l'utilisateur.
    let reopen = format!("/v1/sessions/{id}/reopen");
    for key in ["sleep 30", "Enter"] {
        stage.keys(&id, key);
    }
    tokio::time::sleep(Duration::from_millis(700)).await;
    let (status, error) = stage.call(Method::POST, &reopen, None).await;
    assert_eq!(
        (status, &error["error"]["code"]),
        (StatusCode::CONFLICT, &json!("session_running"))
    );
    stage.keys(&id, "C-c");
    tokio::time::sleep(Duration::from_millis(500)).await;

    // Au repos, la session reprend la même conversation.
    let (status, reopened) = stage.call(Method::POST, &reopen, None).await;
    assert_eq!(status, StatusCode::OK, "{reopened}");
    assert_eq!(reopened["conversation_id"], session["conversation_id"]);
    let again = stage.chat(&id, "rouvert", |chat| chat["state"] == "ready").await;
    assert!(
        again["items"].as_array().unwrap().len() >= before["items"].as_array().unwrap().len(),
        "{again:#}"
    );
    assert_eq!(stage.send(&id, "encore").await.0, StatusCode::ACCEPTED);
    stage.chat(&id, "réponse", answered("Reçu : encore")).await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_plain_terminal_has_no_conversation() {
    let mut stage = Stage::new();
    stage.start().await;
    let (_, session) =
        stage.call(Method::POST, "/v1/sessions", Some(json!({ "kind": "shell" }))).await;
    let path = format!("/v1/sessions/{}/chat", session["id"].as_str().unwrap());
    let (status, body) = stage.call(Method::GET, &path, None).await;
    assert_eq!(
        (status, &body["error"]["code"]),
        (StatusCode::NOT_FOUND, &json!("chat_unavailable"))
    );
}

/// La limite atteinte se voit sur la session, jusqu'au message suivant.
#[tokio::test(flavor = "multi_thread")]
async fn a_session_stopped_by_its_limit_says_so_until_the_next_message() {
    let mut stage = Stage::new();
    stage.start().await;
    let (_, session) =
        stage.call(Method::POST, "/v1/sessions", Some(json!({ "kind": "claude" }))).await;
    assert_eq!(session["limited"], false);
    let id = session["id"].as_str().unwrap();
    stage.chat(id, "démarrage", |chat| chat["state"] == "ready").await;
    for (text, limited) in [("limite", true), ("bonjour", false)] {
        let (status, sent) = stage.send(id, text).await;
        assert!(status.is_success(), "{sent}");
        let start = Instant::now();
        loop {
            let (_, session) = stage.call(Method::GET, &format!("/v1/sessions/{id}"), None).await;
            if session["limited"] == limited {
                break;
            }
            assert!(start.elapsed() < Duration::from_secs(20), "{session}");
            tokio::time::sleep(Duration::from_millis(100)).await;
        }
        stage.idle(id).await;
    }
}

/// Plusieurs demandes à la suite, une limite au milieu et un agent relancé : chacune part une seule
/// fois, dans l'ordre, sans qu'aucune app ne soit ouverte.
#[tokio::test(flavor = "multi_thread")]
async fn queued_messages_leave_one_by_one() {
    let mut stage = Stage::new();
    stage.start().await;
    let request = json!({ "kind": "claude", "cwd": "~/atelier-velo" });
    let (_, session) = stage.call(Method::POST, "/v1/sessions", Some(request)).await;
    let id = session["id"].as_str().unwrap().to_owned();
    stage.chat(&id, "démarrage", |chat| chat["state"] == "ready").await;
    assert!(stage.send(&id, "relectures").await.0.is_success());

    let path = format!("/v1/sessions/{id}/queue");
    let add = async |stage: &Stage, text: &str| {
        let (status, queue) = stage.call(Method::POST, &path, Some(json!({ "text": text }))).await;
        assert_eq!(status, StatusCode::CREATED, "{queue}");
        queue
    };
    let until = async |stage: &Stage, what: &str, ready: &dyn Fn(&Value) -> bool| {
        let start = Instant::now();
        loop {
            let (_, queue) = stage.call(Method::GET, &path, None).await;
            if ready(&queue) {
                return queue;
            }
            assert!(start.elapsed() < Duration::from_secs(40), "attente : {what}\n{queue:#}");
            tokio::time::sleep(Duration::from_millis(100)).await;
        }
    };
    add(&stage, "Première").await;
    add(&stage, "limite").await;
    add(&stage, "Retirée").await;
    let queue = add(&stage, "Dernière").await;
    let removed = queue["items"].as_array().unwrap().iter().find(|item| item["text"] == "Retirée");
    let removed = format!("{path}/{}", removed.unwrap()["id"].as_str().unwrap());
    assert_eq!(stage.call(Method::DELETE, &removed, None).await.0, StatusCode::OK);
    assert_eq!(stage.call(Method::DELETE, &removed, None).await.0, StatusCode::NOT_FOUND);
    let (_, listed) = stage.call(Method::GET, &format!("/v1/sessions/{id}"), None).await;
    assert_eq!(listed["queued"], 3, "{listed}");

    // La limite interrompt la deuxième : la reprise passe devant, à l'heure du compte.
    let queue = until(&stage, "limite", &|queue| {
        queue["hold"] == "limit"
            && queue["resumes_at_ms"].as_i64().unwrap() > relay_agent::util::now_ms() + 3_600_000
    })
    .await;
    let texts: Vec<&str> = queue["items"]
        .as_array()
        .unwrap()
        .iter()
        .map(|item| item["text"].as_str().unwrap())
        .collect();
    assert_eq!((texts, &queue["items"][0]["resume"]), (vec!["Continue", "Dernière"], &json!(true)));
    let (_, listed) = stage.call(Method::GET, &format!("/v1/sessions/{id}"), None).await;
    assert_eq!((&listed["queued"], &listed["queue_hold"]), (&json!(2), &json!("limit")));

    // L'heure passe pendant que l'agent est relancé.
    stage.kill();
    let file = stage.paths.state().join("queue.json");
    let mut saved: Value = serde_json::from_slice(&std::fs::read(&file).unwrap()).unwrap();
    saved[&id]["limit"]["until_ms"] = json!(1);
    std::fs::write(&file, saved.to_string()).unwrap();
    stage.start().await;
    until(&stage, "fin de la suite", &|queue| queue["items"] == json!([])).await;
    let chat = stage.chat(&id, "dernière réponse", |chat| says(chat, "Reçu : Dernière")).await;
    let said = chat["items"].as_array().unwrap().iter().map(|item| &item["content"]);
    let said: Vec<&str> = said
        .filter(|content| content["type"] == "user")
        .map(|content| content["text"].as_str().unwrap())
        .collect();
    assert_eq!(said[said.len() - 4..], ["Première", "limite", "Continue", "Dernière"]);

    // Arrêter l'outil retient la suite, qui repart sur demande.
    stage.idle(&id).await;
    assert!(stage.send(&id, "question").await.0.is_success());
    stage.chat(&id, "question", |chat| !requests(chat).is_empty()).await;
    add(&stage, "Après la question").await;
    until(&stage, "question", &|queue| queue["hold"] == "question").await;
    let interrupt = format!("/v1/sessions/{id}/chat/interrupt");
    assert!(stage.call(Method::POST, &interrupt, None).await.0.is_success());
    stage.idle(&id).await;
    until(&stage, "pause", &|queue| queue["hold"] == "paused").await;
    let resumed = stage.call(Method::PUT, &path, Some(json!({ "paused": false }))).await;
    assert_eq!((resumed.0, &resumed.1["hold"]), (StatusCode::OK, &Value::Null));
    stage.chat(&id, "reprise", |chat| says(chat, "Reçu : Après la question")).await;
}

/// Un hook sans agent, ou hors d'une session Relay, sort en silence et sans échec.
#[test]
fn a_hook_without_an_agent_says_nothing() {
    let stage = Stage::new();
    let input = r#"{"hook_event_name":"PermissionRequest","tool_name":"Bash","tool_input":{}}"#;
    for session in [Some("r-absente"), None] {
        let mut command = stage.command(BINARY);
        command.arg("hook").stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped());
        if let Some(session) = session {
            command.env("RELAY_SESSION", session);
        }
        let mut child = command.spawn().unwrap();
        std::io::Write::write_all(&mut child.stdin.take().unwrap(), input.as_bytes()).unwrap();
        let output = child.wait_with_output().unwrap();
        assert!(output.status.success() && output.stdout.is_empty() && output.stderr.is_empty());
    }
}

/// Ce que Claude ou Codex ferait du serveur d'équipe de sa session.
struct Tools {
    child: Child,
    output: std::io::BufReader<std::process::ChildStdout>,
}

impl Tools {
    fn open(stage: &Stage, session: &str) -> Self {
        let mut command = stage.command(BINARY);
        command.args(["team", "--session", session, "--socket"]).arg(stage.paths.admin_socket());
        let mut child = command.stdin(Stdio::piped()).stdout(Stdio::piped()).spawn().unwrap();
        let output = std::io::BufReader::new(child.stdout.take().unwrap());
        Self { child, output }
    }

    fn request(&mut self, method: &str, params: &Value) -> Value {
        use std::io::{BufRead, Write};
        let message = json!({ "jsonrpc": "2.0", "id": 7, "method": method, "params": params });
        let input = self.child.stdin.as_mut().unwrap();
        // Une annonce, puis la demande : seule la seconde reçoit une réponse.
        writeln!(input, r#"{{"jsonrpc":"2.0","method":"notifications/initialized"}}"#).unwrap();
        writeln!(input, "{message}").unwrap();
        let mut line = String::new();
        self.output.read_line(&mut line).unwrap();
        let answer: Value = serde_json::from_str(&line).unwrap();
        assert_eq!(answer["id"], 7, "{answer}");
        answer
    }

    /// Texte rendu par un outil ; `Err` s'il a refusé.
    fn call(&mut self, name: &str, arguments: Value) -> Result<String, String> {
        let answer = self.request("tools/call", &json!({ "name": name, "arguments": arguments }));
        let result = &answer["result"];
        let text = result["content"][0]["text"].as_str().unwrap().to_owned();
        if result["isError"] == true { Err(text) } else { Ok(text) }
    }
}

impl Drop for Tools {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn a_team_works_in_copies_and_its_lead_is_told() {
    let mut stage = Stage::new();
    let project = stage.paths.home.join("repos/atelier-velo");
    std::fs::create_dir_all(&project).unwrap();
    let home = stage.paths.home.clone();
    let git = |folder: &Path, args: &[&str]| {
        let mut command = Command::new("git");
        command.env_clear().env("HOME", &home).env("PATH", "/usr/bin:/bin");
        command.args(["-c", "user.name=Essai", "-c", "user.email=essai@example.com"]).args(args);
        assert!(command.current_dir(folder).status().unwrap().success(), "git {args:?}");
    };
    git(&project, &["init", "-q", "-b", "main"]);
    std::fs::write(project.join("index.html"), "un").unwrap();
    git(&project, &["add", "-A"]);
    git(&project, &["commit", "-qm", "Début"]);
    std::fs::write(project.join("brouillon"), "").unwrap();
    stage.start().await;
    let open = async |more: Value| {
        let mut request = json!({ "kind": "claude", "cwd": project });
        request.as_object_mut().unwrap().extend(more.as_object().unwrap().clone());
        let (status, session) = stage.call(Method::POST, "/v1/sessions", Some(request)).await;
        assert_eq!(status, StatusCode::CREATED, "{session}");
        session
    };

    // Une session seule dans sa copie se rattache toujours au projet.
    let alone = open(json!({ "copy": { "name": "Page d’accueil" } })).await;
    let copy = stage.paths.home.join("worktrees/atelier-velo-page-d-accueil");
    assert_eq!(
        (&alone["cwd"], &alone["project_path"], &alone["name"]),
        (&json!(copy), &json!(project), &json!("Page d’accueil"))
    );
    let (_, projects) = stage.call(Method::GET, "/v1/projects", None).await;
    let id = projects[0]["id"].as_str().unwrap().to_owned();
    let removal = format!("/v1/projects/{id}/copies?path={}", copy.display());
    let (status, refused) = stage.call(Method::DELETE, &removal, None).await;
    assert_eq!((status, &refused["error"]["code"]), (StatusCode::CONFLICT, &json!("copy_in_use")));
    let session = format!("/v1/sessions/{}", alone["id"].as_str().unwrap());
    assert!(
        Tools::open(&stage, alone["id"].as_str().unwrap()).call("list_agents", json!({})).is_err()
    );
    stage.call(Method::DELETE, &session, None).await;
    let detail = format!("/v1/projects/{id}?folder={}", copy.display());
    let (_, shown) = stage.call(Method::GET, &detail, None).await;
    assert_eq!((&shown["git"]["branch"], &shown["files"]), (&json!("page-d-accueil"), &json!([])));

    // Relu puis enregistré dans la copie, sans toucher au projet. Sa branche reste, avec ce travail.
    std::fs::write(copy.join("index.html"), "deux").unwrap();
    let changes = format!("/v1/projects/{id}/changes?folder={}", copy.display());
    let (_, read) = stage.call(Method::GET, &changes, None).await;
    assert_eq!(
        (&read["branch"], &read["files"][0]["added"]),
        (&json!("page-d-accueil"), &json!(1))
    );
    git(&project, &["config", "user.name", "Essai"]);
    git(&project, &["config", "user.email", "essai@example.com"]);
    let commit = format!("/v1/projects/{id}/commit?folder={}", copy.display());
    let wanted = json!({ "message": "Accueil", "head": read["head"], "files": read["files"] });
    let (status, made) = stage.call(Method::POST, &commit, Some(wanted)).await;
    assert_eq!((status, &made["subject"]), (StatusCode::OK, &json!("Accueil")));
    let (_, read) = stage.call(Method::GET, &changes, None).await;
    assert_eq!((&read["head"], &read["files"]), (&made["hash"], &json!([])));
    let project_changes = format!("/v1/projects/{id}/changes");
    let (_, read) = stage.call(Method::GET, &project_changes, None).await;
    assert_eq!(read["files"][0]["path"], "brouillon");

    let (status, removed) = stage.call(Method::DELETE, &removal, None).await;
    assert_eq!((status, &removed["kept_branch"]), (StatusCode::OK, &json!("page-d-accueil")));
    let (status, _) = stage.call(Method::GET, &detail, None).await;
    assert_eq!((status, copy.exists()), (StatusCode::NOT_FOUND, false));

    let lead = open(json!({ "team": true })).await;
    let lead = lead["id"].as_str().unwrap();
    // Le faux outil commence avec un sous-agent au travail, que la file attendrait.
    stage.chat(lead, "démarrage", |chat| chat["state"] == "ready").await;
    assert!(stage.send(lead, "relectures").await.0.is_success());
    let mut tools = Tools::open(&stage, lead);
    let hello = tools.request("initialize", &json!({ "protocolVersion": "2025-03-26" }));
    assert_eq!(hello["result"]["protocolVersion"], "2025-03-26");
    assert!(hello["result"]["instructions"].as_str().unwrap().contains("start_agent"));
    assert_eq!(tools.request("server/discover", &json!({}))["error"]["code"], -32601);
    let listed = tools.request("tools/list", &json!({}));
    assert_eq!(listed["result"]["tools"].as_array().unwrap().len(), 5);

    let task = json!({ "name": "Tarifs", "task": "Écris la page des tarifs" });
    let started = tools.call("start_agent", task.clone()).unwrap();
    assert!(started.contains("branche tarifs") && started.contains("1 fichier(s)"), "{started}");
    assert!(tools.call("start_agent", task).unwrap_err().contains("existe déjà"));
    let (_, sessions) = stage.call(Method::GET, "/v1/sessions", None).await;
    let member = sessions.as_array().unwrap().iter().find(|one| one["lead"] == lead).unwrap();
    let folder = Path::new(member["cwd"].as_str().unwrap());
    assert_eq!((&member["name"], &member["project_path"]), (&json!("Tarifs"), &json!(project)));

    // Celle qui dirige est prévenue sans avoir rien demandé.
    let told = |chat: &Value| chat.to_string().contains("Relay : « Tarifs » a rendu la main");
    stage.chat(lead, "avis de fin", told).await;
    let said = tools.call("read_agent", json!({ "agent": "tarifs" })).unwrap();
    assert!(said.starts_with("« Tarifs » : a rendu la main. Sa réponse :"), "{said}");

    std::fs::write(folder.join("tarifs.html"), "").unwrap();
    git(folder, &["add", "-A"]);
    git(folder, &["commit", "-qm", "Tarifs"]);
    let state = tools.call("list_agents", json!({})).unwrap();
    assert!(state.contains("Branche tarifs, 1 commit(s) à réunir"), "{state}");
    git(&project, &["merge", "-q", "tarifs"]);
    let closed = tools.call("close_agent", json!({ "agent": "Tarifs" })).unwrap();
    assert!(closed.contains("sont retirées") && !folder.exists(), "{closed}");

    // Fermé avant d'avoir fini, par l'utilisateur.
    let long = json!({ "name": "Contact", "task": "autorisation" });
    tools.call("start_agent", long).unwrap();
    let (_, sessions) = stage.call(Method::GET, "/v1/sessions", None).await;
    let member = sessions.as_array().unwrap().iter().find(|one| one["lead"] == lead).unwrap();
    let path = format!("/v1/sessions/{}", member["id"].as_str().unwrap());
    stage.call(Method::DELETE, &path, None).await;
    let told =
        |chat: &Value| chat.to_string().contains("« Contact » a été fermé par l'utilisateur");
    stage.chat(lead, "avis de fermeture", told).await;
}

/// Dépôt d'un commit dans le dossier du projet.
///
/// Pas `atelier-velo` : le faux Claude y laisse un sous-agent au travail, qui interdirait le retour.
fn repository(stage: &Stage) -> std::path::PathBuf {
    let project = stage.paths.home.join("boulangerie");
    std::fs::create_dir_all(&project).unwrap();
    std::fs::write(project.join("horaires.txt"), "9 h\n").unwrap();
    for args in [&["init", "-q", "-b", "main"][..], &["add", "-A"], &["commit", "-qm", "base"]] {
        let mut git = stage.command("git");
        git.args(["-c", "user.name=Test", "-c", "user.email=test@example.com"]);
        assert!(git.args(args).current_dir(&project).status().unwrap().success(), "{args:?}");
    }
    project
}

async fn points(stage: &Stage, session: &str, count: usize) -> Value {
    let path = format!("/v1/sessions/{session}/points");
    let start = Instant::now();
    loop {
        let (status, points) = stage.call(Method::GET, &path, None).await;
        assert_eq!(status, StatusCode::OK, "{points}");
        if points["items"].as_array().unwrap().len() == count {
            return points;
        }
        assert!(start.elapsed() < Duration::from_secs(20), "{count} points : {points}");
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn each_request_keeps_one_point_from_the_app_or_the_terminal() {
    let mut stage = Stage::new();
    let project = repository(&stage);
    stage.start().await;
    let request = json!({ "kind": "claude", "cwd": "~/boulangerie" });
    let (_, session) = stage.call(Method::POST, "/v1/sessions", Some(request)).await;
    let session = session["id"].as_str().unwrap().to_owned();
    stage.chat(&session, "prêt", |chat| chat["state"] == "ready").await;

    std::fs::write(project.join("horaires.txt"), "10 h\n").unwrap();
    assert_eq!(stage.send(&session, "bonjour").await.0, StatusCode::ACCEPTED);
    stage.chat(&session, "réponse", |chat| says(chat, "bonjour") && chat["busy"] == false).await;
    // Le hook de l'outil annonce le même message : il n'ajoute pas de point.
    let first = points(&stage, &session, 1).await;
    assert_eq!(first["items"][0]["text"], "bonjour");

    stage.keys(&session, "salut");
    stage.keys(&session, "Enter");
    let both = points(&stage, &session, 2).await;
    assert_eq!(both["items"][0]["text"], "salut");
    stage.chat(&session, "réponse", |chat| says(chat, "salut") && chat["busy"] == false).await;

    std::fs::write(project.join("horaires.txt"), "cassé\n").unwrap();
    let point = first["items"][0]["id"].as_str().unwrap();
    let path = format!("/v1/sessions/{session}/points/{point}");
    let (status, detail) = stage.call(Method::GET, &path, None).await;
    assert_eq!((status, &detail["files"][0]["path"]), (StatusCode::OK, &json!("horaires.txt")));
    let (status, restored) = stage.call(Method::POST, &format!("{path}/restore"), None).await;
    assert_eq!((status, &restored["files"]), (StatusCode::OK, &json!(1)), "{restored}");
    assert_eq!(std::fs::read_to_string(project.join("horaires.txt")).unwrap(), "10 h\n");

    // Git en panne : aucun point, mais le message part.
    let index = project.join(".git/index");
    let sound = std::fs::read(&index).unwrap();
    std::fs::write(&index, "abîmé").unwrap();
    assert_eq!(stage.send(&session, "quand même").await.0, StatusCode::ACCEPTED);
    stage.chat(&session, "réponse", |chat| says(chat, "quand même") && chat["busy"] == false).await;
    std::fs::write(&index, sound).unwrap();
    // Les deux demandes et le point pris avant le retour : rien de plus.
    points(&stage, &session, 3).await;

    // Au travail dans le dossier, l'outil interdit le retour.
    stage.ask(&session, "question").await;
    let (status, refused) = stage.call(Method::POST, &format!("{path}/restore"), None).await;
    assert_eq!((status, &refused["error"]["code"]), (StatusCode::CONFLICT, &json!("session_busy")));

    stage.call(Method::DELETE, &format!("/v1/sessions/{session}"), None).await;
    let mut git = stage.command("git");
    git.args(["for-each-ref", "refs/relay"]).current_dir(&project).stdout(Stdio::piped());
    assert!(git.output().unwrap().stdout.is_empty());
}

#[tokio::test(flavor = "multi_thread")]
async fn a_ticket_is_given_to_an_agent_in_its_own_copy() {
    let mut stage = Stage::new();
    let project = repository(&stage);
    let mut git = stage.command("git");
    git.args(["remote", "add", "origin", "git@github.com:exemple/atelier.git"]);
    assert!(git.current_dir(&project).status().unwrap().success());
    let issue = json!({ "number": 12, "title": "Horaires faux", "state": "OPEN",
        "url": "https://github.com/exemple/atelier/issues/12", "body": "Ils ouvrent à 10 h.",
        "comments": { "totalCount": 0, "nodes": [] } });
    let answer = json!({ "data": { "viewer": { "login": "lou" }, "repository": { "issue": issue },
        "r0": { "hasIssuesEnabled": true, "issues": { "totalCount": 1, "nodes": [issue] } } } });
    std::fs::write(stage.paths.home.join("reponse"), answer.to_string()).unwrap();
    stage.program("gh", "#!/bin/sh\ncat \"$HOME/reponse\"\n");
    let config = json!({ "port": 0, "tailscale": false, "roots": [stage.paths.home] });
    std::fs::write(stage.paths.config().join("config.json"), config.to_string()).unwrap();
    stage.start().await;
    let (_, projects) = stage.call(Method::GET, "/v1/projects", None).await;
    let atelier = projects.as_array().unwrap().iter().find(|one| one["name"] == "boulangerie");
    let id = atelier.unwrap()["id"].as_str().unwrap().to_owned();

    let path = format!("/v1/projects/{id}/issues/12/start");
    let wanted = json!({ "kind": "claude", "note": "Sans toucher au reste" });
    let (status, session) = stage.call(Method::POST, &path, Some(wanted.clone())).await;
    assert_eq!(status, StatusCode::CREATED, "{session}");
    assert_eq!(session["name"], "ticket-12-Horaires-faux");
    assert!(session["cwd"].as_str().unwrap().contains("/worktrees/"), "{session}");
    let session = session["id"].as_str().unwrap().to_owned();

    // La demande part d'elle-même quand l'outil est prêt.
    let asked = |chat: &Value| {
        let items = chat["items"].as_array().unwrap().iter();
        items.map(|item| item["content"].to_string()).any(|content| content.contains("Closes #12"))
    };
    stage.chat(&session, "demande du ticket", asked).await;
    let (_, issues) = stage.call(Method::GET, "/v1/issues", None).await;
    assert_eq!(issues["repositories"][0]["issues"][0]["session_id"], session.as_str(), "{issues}");

    let (status, refused) = stage.call(Method::POST, &path, Some(wanted)).await;
    assert_eq!(
        (status, &refused["error"]["code"]),
        (StatusCode::CONFLICT, &json!("issue_in_progress"))
    );
}
