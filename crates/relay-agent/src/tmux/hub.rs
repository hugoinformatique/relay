//! Un terminal, relié une seule fois à tmux et partagé entre tous ses spectateurs.

use std::collections::VecDeque;
use std::process::Stdio;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use tokio::process::{Child, ChildStdin};
use tokio::sync::{mpsc, oneshot, watch};

use super::control::{Message, Parser, input_command};
use super::filter::{Filter, Tracked};
use super::ring::{Missing, Ring};
use super::server::Tmux;
use super::snapshot::Screen;
use crate::util::now_ms;

/// Fin du flux gardée en mémoire pour reprendre après une coupure sans instantané.
const RING_CAPACITY: usize = 4 << 20;
const INPUT_CHUNK: usize = 256;
const SNAPSHOT_ATTEMPTS: u8 = 5;
const FOREGROUND: &str = "foreground";
const TITLE: &str = "title";

#[derive(Debug, Clone)]
pub struct Snapshot {
    /// Position à partir de laquelle le direct prolonge l'instantané.
    pub seq: u64,
    pub cols: u16,
    pub rows: u16,
    pub data: Vec<u8>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Ended {
    /// Le programme s'est terminé ou la session a été fermée.
    Closed,
    /// tmux a disparu : les programmes ont été perdus.
    Interrupted,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Notice {
    Program,
    Resized,
    Ended(Ended),
}

#[derive(Debug, thiserror::Error)]
#[error("terminal is no longer available")]
pub struct Gone;

enum Command {
    Input(Vec<u8>),
    Resize { cols: u16, rows: u16 },
    Theme { foreground: String, background: String },
    Snapshot(oneshot::Sender<Snapshot>),
}

/// Retire les signes d'animation placés en tête, les caractères de contrôle et l'excès de longueur.
fn clean_title(title: &str) -> String {
    let readable = title.trim_start_matches(|c: char| !c.is_alphanumeric());
    readable.chars().filter(|c| !c.is_control()).take(120).collect::<String>().trim_end().to_owned()
}

#[derive(Debug)]
struct Shared {
    ring: Ring,
    cols: u16,
    rows: u16,
    ended: Option<Ended>,
    foreground: Option<String>,
    title: Option<String>,
    last_activity_ms: Option<i64>,
    tracked: Tracked,
}

#[derive(Debug)]
pub struct Hub {
    pub name: String,
    /// Distingue deux numérotations du même terminal.
    pub epoch: String,
    shared: Mutex<Shared>,
    changed: watch::Sender<()>,
    commands: mpsc::Sender<Command>,
    viewers: AtomicU32,
}

/// Présence d'un client. Elle prend fin quand la valeur est détruite.
pub struct Viewer(Arc<Hub>);

impl Drop for Viewer {
    fn drop(&mut self) {
        self.0.viewers.fetch_sub(1, Ordering::Relaxed);
    }
}

pub struct Start {
    pub name: String,
    pub epoch: String,
    pub cols: u16,
    pub rows: u16,
    /// Suivi conservé par une exécution précédente de l'agent.
    pub tracked: Tracked,
}

impl Hub {
    pub fn start(
        tmux: Tmux,
        start: Start,
        notices: mpsc::UnboundedSender<(String, Notice)>,
    ) -> Arc<Self> {
        let (commands, inbox) = mpsc::channel(64);
        let hub = Arc::new(Self {
            name: start.name,
            epoch: start.epoch,
            shared: Mutex::new(Shared {
                ring: Ring::new(RING_CAPACITY),
                cols: start.cols,
                rows: start.rows,
                ended: None,
                foreground: None,
                title: None,
                last_activity_ms: None,
                tracked: start.tracked.clone(),
            }),
            changed: watch::Sender::new(()),
            commands,
            viewers: AtomicU32::new(0),
        });
        let actor = Actor {
            tmux,
            // Référence faible : le relais s'arrête quand plus personne ne tient le terminal.
            hub: Arc::downgrade(&hub),
            notices,
            filter: Filter::with_state(start.tracked),
            pending: VecDeque::new(),
            waiting: Vec::new(),
            attempts: 0,
        };
        tokio::spawn(actor.run(inbox));
        hub
    }

    fn lock(&self) -> MutexGuard<'_, Shared> {
        self.shared.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub fn view(self: &Arc<Self>) -> Viewer {
        self.viewers.fetch_add(1, Ordering::Relaxed);
        Viewer(Arc::clone(self))
    }

    pub fn viewers(&self) -> u32 {
        self.viewers.load(Ordering::Relaxed)
    }

    pub fn size(&self) -> (u16, u16) {
        let shared = self.lock();
        (shared.cols, shared.rows)
    }

    pub fn ended(&self) -> Option<Ended> {
        self.lock().ended
    }

    pub fn foreground(&self) -> Option<String> {
        self.lock().foreground.clone()
    }

    /// Titre publié par le programme, sans ses signes d'animation.
    pub fn title(&self) -> Option<String> {
        self.lock().title.clone()
    }

    pub fn last_activity_ms(&self) -> Option<i64> {
        self.lock().last_activity_ms
    }

    pub fn tracked(&self) -> Tracked {
        self.lock().tracked.clone()
    }

    pub fn position(&self) -> u64 {
        self.lock().ring.end()
    }

    pub fn read(&self, position: u64, limit: usize) -> Result<Vec<u8>, Missing> {
        self.lock().ring.read(position, limit)
    }

    /// Signale toute nouveauté : sortie, taille ou fin.
    pub fn subscribe(&self) -> watch::Receiver<()> {
        self.changed.subscribe()
    }

    async fn send(&self, command: Command) -> Result<(), Gone> {
        self.commands.send(command).await.map_err(|_| Gone)
    }

    pub async fn input(&self, data: Vec<u8>) -> Result<(), Gone> {
        self.send(Command::Input(data)).await
    }

    pub async fn resize(&self, cols: u16, rows: u16) -> Result<(), Gone> {
        let (cols, rows) = (cols.clamp(2, 1000), rows.clamp(1, 500));
        self.send(Command::Resize { cols, rows }).await
    }

    pub async fn theme(&self, foreground: String, background: String) -> Result<(), Gone> {
        self.send(Command::Theme { foreground, background }).await
    }

    pub async fn snapshot(&self) -> Result<Snapshot, Gone> {
        let (reply, answer) = oneshot::channel();
        self.send(Command::Snapshot(reply)).await?;
        answer.await.map_err(|_| Gone)
    }
}

/// Réponses attendues, dans l'ordre d'envoi.
struct Pending {
    purpose: Purpose,
    /// Commandes de la ligne dont la réponse manque encore.
    missing: usize,
    replies: Vec<Vec<Vec<u8>>>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Purpose {
    Ignore,
    Pane,
    /// Première lecture de l'écran, pour savoir quoi capturer.
    Probe,
    Capture {
        alternate: bool,
    },
}

struct Actor {
    tmux: Tmux,
    hub: std::sync::Weak<Hub>,
    notices: mpsc::UnboundedSender<(String, Notice)>,
    filter: Filter,
    pending: VecDeque<Pending>,
    waiting: Vec<oneshot::Sender<Snapshot>>,
    attempts: u8,
}

struct Link {
    // Gardé pour que tmux perde ce client quand le lien est abandonné.
    _child: Child,
    stdin: ChildStdin,
    messages: mpsc::Receiver<Message>,
    pane: Option<String>,
}

impl Actor {
    async fn run(mut self, mut inbox: mpsc::Receiver<Command>) {
        let ended = loop {
            let Some(name) = self.hub.upgrade().map(|hub| hub.name.clone()) else { return };
            match self.attach(&name).await {
                Ok(mut link) => {
                    if self.relay(&mut link, &mut inbox).await.is_none() {
                        return;
                    }
                }
                Err(error) => tracing::warn!(%error, session = name, "tmux attach failed"),
            }
            // Le lien est coupé. Si la session vit encore, tmux a seulement écarté ce client.
            if self.tmux.is_gone().await {
                break Ended::Interrupted;
            }
            if self.tmux.lacks(&name).await {
                break Ended::Closed;
            }
            self.pending.clear();
            self.with_shared(|shared| shared.ring.skip());
            tokio::time::sleep(std::time::Duration::from_millis(200)).await;
        };
        self.with_shared(|shared| shared.ended = Some(ended));
        self.notify(Notice::Ended(ended));
    }

    fn with_shared<T>(&self, change: impl FnOnce(&mut Shared) -> T) -> Option<T> {
        let hub = self.hub.upgrade()?;
        let result = change(&mut hub.lock());
        hub.changed.send_replace(());
        Some(result)
    }

    fn notify(&self, notice: Notice) {
        if let Some(hub) = self.hub.upgrade() {
            let _ = self.notices.send((hub.name.clone(), notice));
        }
    }

    async fn attach(&mut self, name: &str) -> std::io::Result<Link> {
        let mut child = self
            .tmux
            .command()
            .args(["-C", "attach-session", "-t", &format!("={name}")])
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()?;
        let closed = || std::io::Error::other("tmux pipe is missing");
        let stdin = child.stdin.take().ok_or_else(closed)?;
        let stdout = child.stdout.take().ok_or_else(closed)?;
        let (sender, messages) = mpsc::channel(256);
        // Lecture à part : `read_until` perdrait des octets si une autre branche l'interrompait.
        tokio::spawn(async move {
            let mut reader = BufReader::with_capacity(1 << 16, stdout);
            let mut parser = Parser::default();
            let mut line = Vec::new();
            while reader.read_until(b'\n', &mut line).await.is_ok_and(|read| read > 0) {
                let content = line.strip_suffix(b"\n").unwrap_or(&line);
                if let Some(message) = parser.line(content)
                    && sender.send(message).await.is_err()
                {
                    return;
                }
                line.clear();
            }
        });
        let mut link = Link { _child: child, stdin, messages, pane: None };
        let target = format!("display-message -p -t ={name}: '#{{pane_id}}'");
        self.ask(&mut link, Purpose::Pane, &[target]).await?;
        Ok(link)
    }

    async fn ask(
        &mut self,
        link: &mut Link,
        purpose: Purpose,
        commands: &[String],
    ) -> std::io::Result<()> {
        let mut line = commands.join(" ; ");
        line.push('\n');
        self.pending.push_back(Pending { purpose, missing: commands.len(), replies: Vec::new() });
        link.stdin.write_all(line.as_bytes()).await
    }

    /// Relaie jusqu'à la perte du lien. `None` si plus personne ne tient le terminal.
    async fn relay(&mut self, link: &mut Link, inbox: &mut mpsc::Receiver<Command>) -> Option<()> {
        loop {
            let result = tokio::select! {
                message = link.messages.recv() => match message {
                    None | Some(Message::Exit) => return Some(()),
                    Some(message) => self.receive(link, message).await,
                },
                command = inbox.recv(), if link.pane.is_some() => {
                    self.execute(link, command?).await
                }
            };
            if result.is_err() {
                return Some(());
            }
        }
    }

    async fn receive(&mut self, link: &mut Link, message: Message) -> std::io::Result<()> {
        match message {
            Message::Output { pane, data } if link.pane.as_ref() == Some(&pane) => {
                let mut clean = Vec::with_capacity(data.len());
                self.filter.feed(&data, &mut clean);
                let tracked = self.filter.tracked.clone();
                self.with_shared(|shared| {
                    shared.ring.push(&clean);
                    shared.last_activity_ms = Some(now_ms());
                    shared.tracked = tracked;
                });
            }
            Message::Subscription { name, value } if name == FOREGROUND || name == TITLE => {
                // Un titre animé change chaque seconde : seule sa partie lisible compte.
                let value = if name == TITLE { clean_title(&value) } else { value };
                let value = Some(value).filter(|value| !value.is_empty());
                let changed = self.with_shared(|shared| {
                    let current =
                        if name == TITLE { &mut shared.title } else { &mut shared.foreground };
                    std::mem::replace(current, value.clone()) != value
                });
                if changed == Some(true) {
                    self.notify(Notice::Program);
                }
            }
            Message::Reply { ok, lines } => return self.reply(link, ok, lines).await,
            _ => {}
        }
        Ok(())
    }

    async fn reply(
        &mut self,
        link: &mut Link,
        ok: bool,
        lines: Vec<Vec<u8>>,
    ) -> std::io::Result<()> {
        let Some(current) = self.pending.front_mut() else { return Ok(()) };
        current.replies.push(lines);
        current.missing = current.missing.saturating_sub(1);
        // Après une erreur, tmux abandonne le reste de la ligne : aucune autre réponse ne viendra.
        if ok && current.missing > 0 {
            return Ok(());
        }
        let Some(done) = self.pending.pop_front() else { return Ok(()) };
        match done.purpose {
            Purpose::Ignore => Ok(()),
            Purpose::Pane => {
                let pane = done.replies.first().and_then(|lines| lines.first());
                let pane = pane.map(|line| String::from_utf8_lossy(line).into_owned());
                let Some(pane) = pane.filter(|pane| ok && pane.starts_with('%')) else {
                    return Err(std::io::Error::other("tmux did not name the pane"));
                };
                link.pane = Some(pane.clone());
                let (cols, rows) = self.hub.upgrade().map_or((80, 24), |hub| hub.size());
                self.ask(link, Purpose::Ignore, &[format!("refresh-client -C {cols}x{rows}")])
                    .await?;
                for (name, value) in [(FOREGROUND, "pane_current_command"), (TITLE, "pane_title")] {
                    let watch = format!("refresh-client -B '{name}:{pane}:#{{{value}}}'");
                    self.ask(link, Purpose::Ignore, &[watch]).await?;
                }
                self.probe(link).await
            }
            Purpose::Probe => {
                let screen = done.replies.first().and_then(|lines| Screen::parse(lines));
                match (screen, link.pane.clone()) {
                    (Some(screen), Some(pane)) if ok => {
                        let mut commands = vec![Screen::query(&pane)];
                        commands.extend(screen.captures(&pane));
                        let purpose = Purpose::Capture { alternate: screen.alternate() };
                        self.ask(link, purpose, &commands).await
                    }
                    _ => self.retry(link).await,
                }
            }
            Purpose::Capture { alternate } => {
                let mut replies = done.replies.into_iter();
                let screen = replies.next().and_then(|lines| Screen::parse(&lines));
                let captures: Result<[Vec<Vec<u8>>; 3], _> = replies.collect::<Vec<_>>().try_into();
                match (screen, captures) {
                    // L'écran a pu basculer entre les deux lectures : les captures seraient fausses.
                    (Some(screen), Ok(captures)) if ok && screen.alternate() == alternate => {
                        self.deliver(&screen, &captures);
                        Ok(())
                    }
                    _ => self.retry(link).await,
                }
            }
        }
    }

    /// Lance un instantané si quelqu'un en attend un et qu'aucun n'est en route.
    async fn probe(&mut self, link: &mut Link) -> std::io::Result<()> {
        let busy = self
            .pending
            .iter()
            .any(|pending| matches!(pending.purpose, Purpose::Probe | Purpose::Capture { .. }));
        let Some(pane) = link.pane.clone().filter(|_| !busy && !self.waiting.is_empty()) else {
            return Ok(());
        };
        self.ask(link, Purpose::Probe, &[Screen::query(&pane)]).await
    }

    async fn retry(&mut self, link: &mut Link) -> std::io::Result<()> {
        self.attempts += 1;
        if self.attempts >= SNAPSHOT_ATTEMPTS {
            tracing::warn!("snapshot abandoned after {SNAPSHOT_ATTEMPTS} attempts");
            self.attempts = 0;
            self.waiting.clear();
        }
        self.probe(link).await
    }

    /// Toute la sortie antérieure à la capture est déjà dans le tampon : tmux conserve l'ordre.
    fn deliver(&mut self, screen: &Screen, captures: &[Vec<Vec<u8>>; 3]) {
        self.attempts = 0;
        screen.correct(&mut self.filter.tracked);
        let data = screen.render(captures, &self.filter.tracked);
        let tracked = self.filter.tracked.clone();
        let seq = self.with_shared(|shared| {
            shared.tracked = tracked;
            shared.ring.end()
        });
        let Some(seq) = seq else { return };
        let snapshot = Snapshot { seq, cols: screen.cols(), rows: screen.rows(), data };
        for waiting in self.waiting.drain(..) {
            let _ = waiting.send(snapshot.clone());
        }
    }

    async fn execute(&mut self, link: &mut Link, command: Command) -> std::io::Result<()> {
        let Some(pane) = link.pane.clone() else { return Ok(()) };
        match command {
            Command::Input(data) => {
                for chunk in data.chunks(INPUT_CHUNK) {
                    self.ask(link, Purpose::Ignore, &[input_command(&pane, chunk)]).await?;
                }
                Ok(())
            }
            Command::Resize { cols, rows } => {
                let changed = self.with_shared(|shared| {
                    let changed = (shared.cols, shared.rows) != (cols, rows);
                    (shared.cols, shared.rows) = (cols, rows);
                    changed
                });
                if changed == Some(true) {
                    self.notify(Notice::Resized);
                }
                self.ask(link, Purpose::Ignore, &[format!("refresh-client -C {cols}x{rows}")]).await
            }
            Command::Theme { foreground, background } => {
                // Disponible depuis tmux 3.5. Avant, tmux répond avec ses couleurs par défaut.
                if self.tmux.version < (3, 5) {
                    return Ok(());
                }
                for (code, color) in [(10, foreground), (11, background)] {
                    if let Some(color) = x11_color(&color) {
                        let report = format!("{pane}:\\033]{code};{color}\\033\\\\");
                        let command = format!("refresh-client -r \"{report}\"");
                        self.ask(link, Purpose::Ignore, &[command]).await?;
                    }
                }
                Ok(())
            }
            Command::Snapshot(reply) => {
                self.waiting.push(reply);
                self.probe(link).await
            }
        }
    }
}

/// `#rrggbb` vers `rgb:rr/gg/bb`. Tout autre texte est refusé : il finirait dans une commande tmux.
fn x11_color(color: &str) -> Option<String> {
    let digits = color.strip_prefix('#')?;
    let valid = digits.len() == 6 && digits.bytes().all(|byte| byte.is_ascii_hexdigit());
    valid.then(|| format!("rgb:{}/{}/{}", &digits[..2], &digits[2..4], &digits[4..]))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn colors_are_validated() {
        assert_eq!(x11_color("#1a2B3c").as_deref(), Some("rgb:1a/2B/3c"));
        for hostile in ["", "#12345", "#12345\"", "#é345", "1a2b3c0", "#1a2b3c; kill-server"] {
            assert_eq!(x11_color(hostile), None);
        }
    }
}
