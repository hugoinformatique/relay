//! Lien certain entre un terminal et sa conversation Codex.
//!
//! Rien, chez Codex, ne relie un terminal à une conversation encore vide. Relay lance donc Codex
//! derrière un relais propre à la session (`relay-agent codex-bridge`, dans le panneau tmux) : le
//! terminal parle au service de Codex à travers lui, et l'identifiant de la conversation est noté au
//! passage. Le relais vit avec le terminal, pas avec l'agent. Au moindre empêchement, Codex est
//! lancé seul, comme sans Relay : le chat attend alors le premier message.

use std::collections::HashSet;
use std::os::unix::process::{CommandExt, ExitStatusExt};
use std::path::{Path, PathBuf};
use std::process::{ExitCode, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

use futures_util::{SinkExt, StreamExt};
use rustix::process::{Pid, Signal, kill_process};
use serde_json::Value;
use tokio::net::{UnixListener, UnixStream};
use tokio::process::{Child, Command};
use tokio::signal::unix::{SignalKind, signal};
use tokio::time::timeout;
use tokio_tungstenite::tungstenite::Message;
use tokio_tungstenite::tungstenite::protocol::WebSocketConfig;

use super::{SOCKET, str_of};
use crate::util::{create_private_dir, write_atomic};

/// Sous-commande de `relay-agent`.
pub const COMMAND: &str = "codex-bridge";
const DIR: &str = "codex";
const CLOSED: &str = "closed";
const DAEMON_TIMEOUT: Duration = Duration::from_secs(30);
const STOP_TIMEOUT: Duration = Duration::from_secs(3);
const HELP_TIMEOUT: Duration = Duration::from_secs(5);
/// Au-delà, un Codex qui échoue n'a pas échoué à cause du relais.
const EARLY: Duration = Duration::from_secs(10);

/// Ce que le relais a noté pour une session.
#[derive(Debug, PartialEq, Eq)]
pub enum Linked {
    /// Conversation affichée par le terminal.
    Open(String),
    /// Codex a quitté le terminal ; la dernière conversation, si elle est connue.
    Closed(Option<String>),
}

fn file(state_dir: &Path, session: &str, extension: &str) -> PathBuf {
    state_dir.join(DIR).join(format!("{session}.{extension}"))
}

fn valid(id: &str) -> bool {
    !id.is_empty() && id.len() <= 64 && id.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-')
}

#[must_use]
pub fn linked(state_dir: &Path, session: &str) -> Option<Linked> {
    let text = std::fs::read_to_string(file(state_dir, session, "link")).ok()?;
    match text.split_once(' ') {
        Some((CLOSED, id)) => Some(Linked::Closed(valid(id).then(|| id.to_owned()))),
        _ if text == CLOSED => Some(Linked::Closed(None)),
        _ => valid(&text).then_some(Linked::Open(text)),
    }
}

/// Oublie ce qu'un terminal précédent a laissé.
pub fn forget(state_dir: &Path, session: &str) {
    let _ = std::fs::remove_file(file(state_dir, session, "link"));
    let _ = std::fs::remove_file(file(state_dir, session, "sock"));
}

/// La conversation a un journal : sans lui, `codex resume` la refuse.
#[must_use]
pub fn resumable(config_dir: &Path, id: &str) -> bool {
    journal(config_dir, id).is_some()
}

#[must_use]
pub fn journal(config_dir: &Path, id: &str) -> Option<PathBuf> {
    fn search(dir: &Path, suffix: &str, depth: u8) -> Option<PathBuf> {
        std::fs::read_dir(dir).ok()?.flatten().find_map(|entry| {
            if entry.file_type().is_ok_and(|kind| kind.is_dir()) {
                (depth > 0).then(|| search(&entry.path(), suffix, depth - 1))?
            } else {
                entry.file_name().to_string_lossy().ends_with(suffix).then(|| entry.path())
            }
        })
    }
    // `sessions/année/mois/jour/rollout-date-id.jsonl`.
    search(&config_dir.join("sessions"), &format!("-{id}.jsonl"), 3)
}

/// Les demandes du terminal qui changent la conversation affichée, sur une connexion.
#[derive(Default)]
struct Watcher {
    asked: HashSet<String>,
}

impl Watcher {
    fn sent(&mut self, message: &Value) {
        let opens = matches!(
            str_of(message, "method"),
            Some("thread/start" | "thread/resume" | "thread/fork")
        );
        if let Some(id) = message.get("id").filter(|_| opens) {
            self.asked.insert(id.to_string());
        }
    }

    /// La conversation désormais affichée. Ni les conversations éphémères (titres, `/side`) ni les
    /// sous-agents ne comptent.
    fn received(&mut self, message: &Value) -> Option<String> {
        if message.get("method").is_some() || !self.asked.remove(&message.get("id")?.to_string()) {
            return None;
        }
        let thread = message.get("result")?.get("thread")?;
        let lasting = thread.get("ephemeral").and_then(Value::as_bool) == Some(false);
        let main = thread.get("parentThreadId").is_none_or(Value::is_null);
        str_of(thread, "id").filter(|id| lasting && main && valid(id)).map(str::to_owned)
    }
}

struct Bridge {
    program: PathBuf,
    daemon: PathBuf,
    link: PathBuf,
    current: Mutex<Option<String>>,
    /// Le service a répondu au terminal à travers le relais.
    served: AtomicBool,
}

impl Bridge {
    fn note(&self, conversation: String) {
        let mut current = self.current.lock().unwrap_or_else(PoisonError::into_inner);
        // Sans fichier, le chat attend : rien à signaler au terminal.
        let _ = write_atomic(&self.link, conversation.as_bytes());
        *current = Some(conversation);
    }

    fn close(&self) {
        let current = self.current.lock().unwrap_or_else(PoisonError::into_inner);
        let text =
            current.as_ref().map_or_else(|| CLOSED.to_owned(), |id| format!("{CLOSED} {id}"));
        let _ = write_atomic(&self.link, text.as_bytes());
    }

    /// Démarre le service de Codex s'il ne tourne pas.
    async fn start_daemon(&self) -> bool {
        let mut command = Command::new(&self.program);
        command.args(["app-server", "daemon", "start"]);
        // Aucun tube : le service lancé en hériterait et l'attente ne finirait pas.
        command.stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null());
        matches!(timeout(DAEMON_TIMEOUT, command.status()).await, Ok(Ok(status)) if status.success())
    }

    /// Relaie une connexion du terminal, sans rien changer aux messages.
    async fn relay(self: Arc<Self>, terminal: UnixStream) {
        let service = match UnixStream::connect(&self.daemon).await {
            Ok(service) => service,
            // Le service a pu être arrêté ou remplacé pendant la session.
            Err(_) => {
                self.start_daemon().await;
                let Ok(service) = UnixStream::connect(&self.daemon).await else { return };
                service
            }
        };
        let config = WebSocketConfig::default().max_message_size(None).max_frame_size(None);
        let Ok(terminal) =
            tokio_tungstenite::accept_async_with_config(terminal, Some(config)).await
        else {
            return;
        };
        let Ok((service, _)) =
            tokio_tungstenite::client_async_with_config("ws://localhost/", service, Some(config))
                .await
        else {
            return;
        };
        let (mut to_terminal, mut from_terminal) = terminal.split();
        let (mut to_service, mut from_service) = service.split();
        let watcher = Mutex::new(Watcher::default());
        let watcher = || watcher.lock().unwrap_or_else(PoisonError::into_inner);
        let up = async {
            while let Some(Ok(message)) = from_terminal.next().await {
                if let Message::Text(text) = &message
                    && let Ok(value) = serde_json::from_str(text)
                {
                    watcher().sent(&value);
                }
                // Chaque côté répond lui-même à ses `ping`.
                if (message.is_text() || message.is_binary())
                    && to_service.send(message).await.is_err()
                {
                    break;
                }
            }
        };
        let down = async {
            while let Some(Ok(message)) = from_service.next().await {
                if let Message::Text(text) = &message
                    && !watcher().asked.is_empty()
                    && let Ok(value) = serde_json::from_str(text)
                    && let Some(conversation) = watcher().received(&value)
                {
                    self.note(conversation);
                }
                if message.is_text() || message.is_binary() {
                    if to_terminal.send(message).await.is_err() {
                        break;
                    }
                    self.served.store(true, Ordering::Relaxed);
                }
            }
        };
        tokio::select! { () = up => {}, () = down => {} }
    }
}

/// Arrête Codex avec le relais, pour ne pas le laisser orphelin dans le panneau. `SIGTERM` d'abord :
/// le lanceur npm de Codex le transmet à son binaire, ce qu'il ne peut pas faire d'un `SIGKILL`.
async fn stop(child: &mut Child) {
    let pid = child.id().and_then(|id| Pid::from_raw(i32::try_from(id).ok()?));
    if let Some(pid) = pid {
        let _ = kill_process(pid, Signal::TERM);
    }
    if timeout(STOP_TIMEOUT, child.wait()).await.is_err() {
        let _ = child.start_kill();
        let _ = child.wait().await;
    }
}

/// `stty` sur le terminal du panneau ; rend ce qu'il écrit.
async fn stty(args: &[&str]) -> Option<String> {
    let mut command = Command::new("stty");
    command.args(args).stdin(Stdio::inherit()).stderr(Stdio::null());
    let output = command.output().await.ok().filter(|output| output.status.success())?;
    String::from_utf8(output.stdout).ok()
}

/// Depuis qu'il se sert de lui-même de son service, Codex a une option pour s'en passer.
const ALONE: &str = "--no-daemon";

/// Vrai si ce Codex la connaît : un plus ancien refuserait de s'ouvrir avec elle.
async fn can_be_alone(program: &Path) -> bool {
    let mut command = Command::new(program);
    command.arg("--help").stdin(Stdio::null()).kill_on_drop(true);
    let help = timeout(HELP_TIMEOUT, command.output()).await;
    matches!(help, Ok(Ok(help)) if String::from_utf8_lossy(&help.stdout).contains(ALONE))
}

/// Codex seul, à la place du relais.
fn plain(program: &Path, alone: bool, args: &[String]) -> ExitCode {
    let alone = alone.then_some(ALONE);
    let error = std::process::Command::new(program).args(alone).args(args).exec();
    eprintln!("relay-agent: {}: {error}", program.display());
    ExitCode::FAILURE
}

/// `command` : le programme Codex, puis ses arguments (`resume <id>` à la réouverture).
pub fn run(state_dir: &Path, session: &str, command: &[String]) -> ExitCode {
    let Some((program, args)) = command.split_first() else { return ExitCode::FAILURE };
    let program = PathBuf::from(program);
    let runtime = tokio::runtime::Builder::new_current_thread().enable_all().build();
    let Ok(runtime) = runtime else { return plain(&program, false, args) };
    if let Some(code) = runtime.block_on(bridge(state_dir, session, &program, args)) {
        return code;
    }
    let alone = runtime.block_on(can_be_alone(&program));
    plain(&program, alone, args)
}

/// `None` : le relais n'a pas pu servir, Codex est à lancer seul.
async fn bridge(
    state_dir: &Path,
    session: &str,
    program: &Path,
    args: &[String],
) -> Option<ExitCode> {
    let codex_home = std::env::var_os("CODEX_HOME")
        .filter(|value| !value.is_empty())
        .map(PathBuf::from)
        .or_else(|| Some(PathBuf::from(std::env::var_os("HOME")?).join(".codex")))?;
    let cwd = std::env::current_dir().ok()?;
    create_private_dir(state_dir).ok()?;
    create_private_dir(&state_dir.join(DIR)).ok()?;
    forget(state_dir, session);
    let bridge = Arc::new(Bridge {
        program: program.to_path_buf(),
        daemon: codex_home.join(SOCKET),
        link: file(state_dir, session, "link"),
        current: Mutex::default(),
        served: AtomicBool::new(false),
    });
    if !bridge.start_daemon().await {
        return None;
    }
    let socket = file(state_dir, session, "sock");
    let listener = UnixListener::bind(&socket).ok()?;
    let accepting = tokio::spawn({
        let bridge = Arc::clone(&bridge);
        async move {
            while let Ok((terminal, _)) = listener.accept().await {
                tokio::spawn(Arc::clone(&bridge).relay(terminal));
            }
        }
    });
    // Ctrl-C vise Codex : le relais doit rester tant que Codex est là.
    let _interrupt = signal(SignalKind::interrupt()).ok()?;
    let _quit = signal(SignalKind::quit()).ok()?;
    let mut hangup = signal(SignalKind::hangup()).ok()?;
    let mut terminate = signal(SignalKind::terminate()).ok()?;

    let modes = stty(&["-g"]).await;
    let started = Instant::now();
    let mut child = Command::new(program)
        .arg("--remote")
        .arg(format!("unix://{}", socket.display()))
        // Sans `-C`, Codex travaillerait dans le dossier du service.
        .arg("-C")
        .arg(cwd)
        .args(args)
        .spawn()
        .ok()?;
    let status = tokio::select! {
        status = child.wait() => status.ok(),
        // Le panneau se ferme : Codex reçoit le signal lui-même.
        _ = hangup.recv() => None,
        _ = terminate.recv() => {
            stop(&mut child).await;
            // Arrêté de force, Codex laisse le terminal en mode brut.
            if let Some(modes) = &modes {
                stty(&[modes.trim()]).await;
            }
            None
        }
    };
    accepting.abort();
    let _ = std::fs::remove_file(&socket);
    let served = bridge.served.load(Ordering::Relaxed);
    let failed = status.is_some_and(|status| status.code().is_some_and(|code| code != 0));
    if !served && failed && started.elapsed() < EARLY {
        return None;
    }
    bridge.close();
    let code = status.and_then(|status| status.code().or(status.signal().map(|s| 128 + s)));
    Some(u8::try_from(code.unwrap_or(1)).map_or(ExitCode::FAILURE, ExitCode::from))
}

#[cfg(test)]
mod tests {
    use std::io::Write;
    use std::os::unix::fs::PermissionsExt;

    use serde_json::json;

    use super::*;

    fn answer(id: &str, thread: &Value) -> Value {
        json!({"id": id, "result": {"thread": thread}})
    }

    #[test]
    fn only_the_displayed_conversation_is_noted() {
        let mut watcher = Watcher::default();
        let thread = json!({"id": "a-1", "ephemeral": false, "parentThreadId": null});
        watcher.sent(&json!({"id": "read", "method": "thread/read"}));
        assert_eq!(watcher.received(&answer("read", &thread)), None);
        for (id, method) in [("s", "thread/start"), ("r", "thread/resume"), ("f", "thread/fork")] {
            watcher.sent(&json!({"id": id, "method": method}));
            // Une demande du service peut porter le même identifiant.
            assert_eq!(watcher.received(&json!({"id": id, "method": "x"})), None);
            assert_eq!(watcher.received(&answer(id, &thread)).as_deref(), Some("a-1"));
        }
        for other in [
            json!({"id": "b", "ephemeral": true, "parentThreadId": null}),
            json!({"id": "c", "ephemeral": false, "parentThreadId": "a-1"}),
            json!({"id": "../d", "ephemeral": false}),
            json!({"id": "e"}),
        ] {
            watcher.sent(&json!({"id": 7, "method": "thread/start"}));
            assert_eq!(watcher.received(&json!({"id": 7, "result": {"thread": other}})), None);
        }
        assert!(watcher.asked.is_empty());
    }

    #[test]
    fn links_are_read_back() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::create_dir(dir.path().join(DIR)).unwrap();
        let read = |text: &str| {
            std::fs::write(file(dir.path(), "r-1", "link"), text).unwrap();
            linked(dir.path(), "r-1")
        };
        assert_eq!(read("a-1"), Some(Linked::Open("a-1".into())));
        assert_eq!(read("closed a-1"), Some(Linked::Closed(Some("a-1".into()))));
        assert_eq!(read("closed"), Some(Linked::Closed(None)));
        assert_eq!(read("../x"), None);
        forget(dir.path(), "r-1");
        assert_eq!(linked(dir.path(), "r-1"), None);
    }

    #[test]
    fn an_empty_conversation_is_not_resumable() {
        let dir = tempfile::tempdir().unwrap();
        let day = dir.path().join("sessions/2026/12/23");
        std::fs::create_dir_all(&day).unwrap();
        std::fs::write(day.join("rollout-2026-12-23T10-00-00-a-1.jsonl"), "").unwrap();
        assert!(resumable(dir.path(), "a-1"));
        assert!(!resumable(dir.path(), "b-2"));
    }

    fn bridge_to(dir: &Path, program: &str) -> Arc<Bridge> {
        Arc::new(Bridge {
            program: program.into(),
            daemon: dir.join("service.sock"),
            link: dir.join("link"),
            current: Mutex::default(),
            served: AtomicBool::new(false),
        })
    }

    #[tokio::test]
    async fn messages_cross_unchanged_and_the_conversation_is_noted() {
        let dir = tempfile::tempdir().unwrap();
        let bridge = bridge_to(dir.path(), "/bin/false");
        let service = UnixListener::bind(&bridge.daemon).unwrap();
        let (terminal, relayed) = UnixStream::pair().unwrap();
        tokio::spawn(Arc::clone(&bridge).relay(relayed));
        let service = tokio::spawn(async move {
            let (stream, _) = service.accept().await.unwrap();
            let mut socket = tokio_tungstenite::accept_async(stream).await.unwrap();
            let asked = socket.next().await.unwrap().unwrap();
            assert!(asked.to_text().unwrap().contains("thread/start"));
            let thread = json!({"id": "a-1", "ephemeral": false});
            let reply = answer("s", &thread).to_string();
            socket.send(Message::text(reply.clone())).await.unwrap();
            (reply, socket)
        });
        let (mut terminal, _) =
            tokio_tungstenite::client_async("ws://localhost/", terminal).await.unwrap();
        let start = json!({"id": "s", "method": "thread/start"}).to_string();
        terminal.send(Message::text(start)).await.unwrap();
        let received = terminal.next().await.unwrap().unwrap();
        let (sent, _socket) = service.await.unwrap();
        assert_eq!(received.to_text().unwrap(), sent);
        // Noté avant d'être transmis : le terminal n'a jamais d'avance sur le chat.
        assert_eq!(std::fs::read_to_string(&bridge.link).unwrap(), "a-1");
        bridge.close();
        assert_eq!(std::fs::read_to_string(&bridge.link).unwrap(), "closed a-1");
    }

    #[tokio::test]
    async fn codex_is_told_to_do_without_its_service_when_it_knows_how() {
        let dir = tempfile::tempdir().unwrap();
        let program = |name: &str, help: &str| {
            let path = dir.path().join(name);
            let mut file = std::fs::File::create(&path).unwrap();
            write!(file, "#!/bin/sh\n[ \"$1\" = --help ] && echo '{help}'\n").unwrap();
            file.set_permissions(PermissionsExt::from_mode(0o700)).unwrap();
            path
        };
        assert!(can_be_alone(&program("recent", "  --no-daemon  Run without the server")).await);
        assert!(!can_be_alone(&program("ancien", "  --remote <ADDR>")).await);
        assert!(!can_be_alone(&dir.path().join("absent")).await);
    }

    #[tokio::test]
    async fn without_the_service_codex_is_launched_alone() {
        let dir = tempfile::tempdir().unwrap();
        let state = dir.path().join("state");
        // Un Codex sans service, ou trop ancien pour la sous-commande.
        let run = bridge(&state, "r-1", Path::new("/bin/false"), &[]).await;
        assert!(run.is_none());
        assert_eq!(linked(&state, "r-1"), None);
    }
}
