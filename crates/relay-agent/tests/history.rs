//! Conversations passées de bout en bout : vrai agent, vrai tmux et vrai git, faux `claude` qui note
//! ses arguments, dans un home jetable.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::os::unix::fs::{PermissionsExt, symlink};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

use http_body_util::{BodyExt, Full};
use hyper::{Method, Request, StatusCode};
use hyper_util::rt::TokioIo;
use relay_agent::paths::Paths;
use serde_json::{Value, json};
use tokio::net::UnixStream;

const BINARY: &str = env!("CARGO_BIN_EXE_relay-agent");
const FAKE_CLAUDE: &str = r#"#!/bin/sh
case "$*" in
  *--resume*) echo "$PWD $*" >> "$HOME/reprises"; exec sleep 300 ;;
esac
"#;

struct Stage {
    dir: tempfile::TempDir,
    paths: Paths,
    agent: Option<Child>,
}

impl Stage {
    async fn start() -> Self {
        let dir = tempfile::tempdir().unwrap();
        let paths = Paths::at(dir.path().canonicalize().unwrap());
        std::fs::create_dir_all(paths.config()).unwrap();
        std::fs::write(paths.config().join("config.json"), r#"{"port":0,"tailscale":false}"#)
            .unwrap();
        std::fs::create_dir_all(paths.home.join(".local/bin")).unwrap();
        let mut stage = Self { dir, paths, agent: None };
        // Celle de la machine ne doit jamais être touchée.
        for (name, body) in [("claude", FAKE_CLAUDE), ("crontab", "#!/bin/sh\nexit 0\n")] {
            let path = stage.paths.home.join(".local/bin").join(name);
            std::fs::write(&path, body).unwrap();
            std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).unwrap();
        }
        symlink(BINARY, stage.paths.binary()).unwrap();
        stage.agent = Some(stage.command(BINARY).args(["run", "--detached"]).spawn().unwrap());
        let start = Instant::now();
        while stage.request(Method::GET, "/v1/health", None).await.is_none() {
            assert!(start.elapsed() < Duration::from_secs(15), "l'agent ne répond pas");
            tokio::time::sleep(Duration::from_millis(30)).await;
        }
        stage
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

    fn git(&self, folder: &Path, args: &[&str]) {
        let mut command = self.command("git");
        command.arg("-C").arg(folder).args(["-c", "user.name=Essai", "-c", "user.email=e@x.test"]);
        assert!(command.args(args).status().unwrap().success(), "git {args:?}");
    }

    async fn request(
        &self,
        method: Method,
        path: &str,
        body: Option<Value>,
    ) -> Option<(StatusCode, Value)> {
        let stream = UnixStream::connect(self.paths.admin_socket()).await.ok()?;
        let (mut sender, connection) =
            hyper::client::conn::http1::handshake(TokioIo::new(stream)).await.ok()?;
        tokio::spawn(connection);
        let body = body.map(|body| body.to_string()).unwrap_or_default();
        let request = Request::builder()
            .method(method)
            .uri(path)
            .header("host", "relay")
            .header("content-type", "application/json")
            .body(Full::new(bytes::Bytes::from(body)))
            .unwrap();
        let response = sender.send_request(request).await.ok()?;
        let status = response.status();
        let body = response.into_body().collect().await.ok()?.to_bytes();
        Some((status, serde_json::from_slice(&body).unwrap_or(Value::Null)))
    }

    async fn get(&self, path: &str) -> (StatusCode, Value) {
        self.request(Method::GET, path, None).await.expect("l'agent ne répond pas")
    }

    async fn open(&self, kind: &str, id: &str) -> (StatusCode, Value) {
        let body = json!({"kind": kind, "conversation_id": id});
        let sent = self.request(Method::POST, "/v1/conversations/open", Some(body));
        sent.await.expect("l'agent ne répond pas")
    }

    /// Un journal de Claude Code écrit à l'instant, dans ce dossier.
    fn conversation(&self, id: &str, cwd: &Path, request: &str) {
        let at = jiff::Timestamp::now().to_string();
        let line = |kind: &str, content: Value| {
            let message = json!({"role": kind, "content": content});
            let line = json!({"type": kind, "uuid": "u", "timestamp": at, "cwd": cwd,
                "sessionId": id, "isSidechain": false, "message": message});
            format!("{line}\n")
        };
        let dir = self.paths.home.join(".claude/projects/-essai");
        std::fs::create_dir_all(&dir).unwrap();
        let answer = json!([{"type": "text", "text": "Voilà qui est fait."}]);
        let text = line("user", json!(request)) + &line("assistant", answer);
        std::fs::write(dir.join(format!("{id}.jsonl")), text).unwrap();
    }
}

impl Drop for Stage {
    fn drop(&mut self) {
        if let Some(mut agent) = self.agent.take() {
            let _ = agent.kill();
            let _ = agent.wait();
        }
        let bundled = self.paths.bundled_tmux();
        let tmux = if bundled.exists() { bundled } else { PathBuf::from("tmux") };
        let mut command = self.command(tmux);
        let _ = command.arg("-S").arg(self.paths.tmux_socket()).arg("kill-server").status();
        let _ =
            self.command("pkill").args(["-f", &format!("{}/", self.dir.path().display())]).status();
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn a_found_conversation_is_reopened_once_in_its_folder() {
    let stage = Stage::start().await;
    let folder = stage.paths.home.join("atelier");
    std::fs::create_dir_all(&folder).unwrap();
    let id = "736bb687-4510-4d13-9e3c-17acdf92473e";
    stage.conversation(id, &folder, "Réparer le portail");
    stage.conversation("disparue", &stage.paths.home.join("parti"), "Le volet");

    let (status, found) = stage.get("/v1/search?q=reparer%20PORTAIL").await;
    assert_eq!(status, StatusCode::OK, "{found}");
    let one = &found["conversations"][0];
    assert_eq!(found["conversations"].as_array().unwrap().len(), 1);
    assert_eq!((one["conversation_id"].as_str(), &one["session_id"]), (Some(id), &Value::Null));
    assert_eq!(one["name"], "Réparer le portail");
    assert_eq!(one["account_id"], "claude");
    assert_eq!(found["partial"], false);
    let (status, error) = stage.get("/v1/search?q=a").await;
    assert_eq!(
        (status, error["error"]["code"].as_str()),
        (StatusCode::UNPROCESSABLE_ENTITY, Some("query_too_short"))
    );

    let code = |body: &Value| body["error"]["code"].as_str().map(str::to_owned);
    for forged in ["../../../etc/passwd", "--dangerously-skip-permissions", "736bb687", ""] {
        let (status, body) = stage.open("claude", forged).await;
        assert_eq!(
            (status, code(&body).as_deref()),
            (StatusCode::NOT_FOUND, Some("conversation_not_found")),
            "{forged}"
        );
    }
    let (status, body) = stage.open("codex", id).await;
    assert_eq!(
        (status, code(&body).as_deref()),
        (StatusCode::NOT_FOUND, Some("conversation_not_found"))
    );
    let (status, body) = stage.open("claude", "disparue").await;
    assert_eq!((status, code(&body).as_deref()), (StatusCode::CONFLICT, Some("folder_missing")));

    let (status, session) = stage.open("claude", id).await;
    assert_eq!(status, StatusCode::CREATED, "{session}");
    assert_eq!(session["conversation_id"], id);
    assert_eq!(session["account_id"], "claude");
    assert_eq!(session["cwd"], folder.to_str().unwrap());
    let launched = stage.paths.home.join("reprises");
    let start = Instant::now();
    while !launched.exists() {
        assert!(start.elapsed() < Duration::from_secs(20), "claude n'a pas été relancé");
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    let (_, again) = stage.open("claude", id).await;
    assert_eq!(again["id"], session["id"]);
    let (_, sessions) = stage.get("/v1/sessions").await;
    assert_eq!(sessions.as_array().unwrap().len(), 1);
    let line = std::fs::read_to_string(launched).unwrap();
    assert!(line.starts_with(folder.to_str().unwrap()), "{line}");
    assert!(line.trim_end().ends_with(&format!("--resume {id}")), "{line}");

    let (_, found) = stage.get("/v1/search?q=portail").await;
    assert_eq!(found["conversations"][0]["session_id"], session["id"]);
    assert_eq!(found["conversations"][0]["name"], session["name"]);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_digest_files_a_copy_under_its_project() {
    let stage = Stage::start().await;
    let project = stage.paths.home.join("repos/atelier");
    let copy = stage.paths.home.join("copies/atelier-relay-1");
    let outside = stage.paths.home.join("ailleurs");
    std::fs::create_dir_all(&project).unwrap();
    std::fs::create_dir_all(&outside).unwrap();
    stage.git(&project, &["init", "-q", "-b", "main"]);
    stage.git(&project, &["commit", "-q", "--allow-empty", "-m", "Premier"]);
    stage.git(&project, &["worktree", "add", "-q", "-b", "relay-1", copy.to_str().unwrap()]);
    stage.git(&copy, &["commit", "-q", "--allow-empty", "-m", "Dans la copie"]);
    stage.conversation("copie", &copy, "Travailler dans la copie");
    stage.conversation("hors", &outside, "Hors projet");

    let (status, digest) = stage.get("/v1/digest?timezone=UTC").await;
    assert_eq!(status, StatusCode::OK, "{digest}");
    let projects = digest["projects"].as_array().unwrap();
    assert_eq!(projects.len(), 1, "{digest}");
    assert_eq!(
        (projects[0]["name"].as_str(), projects[0]["path"].as_str()),
        (Some("atelier"), project.to_str())
    );
    let conversation = &projects[0]["conversations"][0];
    assert_eq!(conversation["conversation_id"], "copie");
    assert_eq!(conversation["state"], "done");
    assert_eq!(conversation["requests"], 1);
    assert_eq!(conversation["answered"], "Voilà qui est fait.");
    let subjects: Vec<&str> = projects[0]["commits"]
        .as_array()
        .unwrap()
        .iter()
        .map(|commit| commit["subject"].as_str().unwrap())
        .collect();
    assert_eq!(subjects.len(), 2);
    assert!(subjects.contains(&"Dans la copie"));
    assert_eq!(projects[0]["commits_total"], 2);
    assert_eq!(digest["elsewhere"][0]["conversation_id"], "hors");

    let (_, past) = stage.get("/v1/digest?timezone=UTC&day=2020-01-01").await;
    assert_eq!((&past["projects"], &past["elsewhere"]), (&json!([]), &json!([])));
}
