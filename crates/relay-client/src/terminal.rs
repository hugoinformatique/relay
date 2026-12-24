//! Terminal affiché : suit une session de l'agent et la reprend seul, à l'octet près, après une coupure.

use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;

use futures_util::{SinkExt, StreamExt};
use relay_protocol::stream::{
    ClientMessage, FRAME_OUTPUT, FRAME_SNAPSHOT, ServerMessage, decode_frame,
};
use serde::Serialize;
use tokio::sync::{Notify, mpsc};
use tokio_tungstenite::tungstenite::Message;

use crate::failure::Failure;
use crate::link::{Link, Socket, Status};

/// Au-delà, on attend que l'interface ait dessiné avant de lire la suite.
const MAX_PENDING: usize = 768 * 1024;
const SILENCE_LIMIT: Duration = Duration::from_secs(60);

/// Premier octet de chaque message envoyé à l'interface.
pub const OUTPUT: u8 = 1;
/// Repart d'un écran vide, puis dessine la suite.
pub const SNAPSHOT: u8 = 2;
/// Objet JSON [`Notice`].
pub const NOTICE: u8 = 3;

#[derive(Debug, Serialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Notice {
    /// La saisie est possible.
    Live,
    Reconnecting,
    Size {
        cols: u16,
        rows: u16,
    },
    Ended {
        interrupted: bool,
    },
    Failed {
        failure: Failure,
    },
}

pub type Sink = Arc<dyn Fn(Vec<u8>) + Send + Sync>;

enum Command {
    Input(Vec<u8>),
    Resize(u16, u16),
    Theme(String, String),
}

pub struct Terminal {
    commands: mpsc::UnboundedSender<Command>,
    flow: Arc<Flow>,
    task: tokio::task::JoinHandle<()>,
}

#[derive(Default)]
struct Flow {
    pending: AtomicUsize,
    drained: Notify,
}

impl Drop for Terminal {
    fn drop(&mut self) {
        self.task.abort();
    }
}

enum End {
    Finished,
    Lost,
}

struct State {
    session: String,
    position: Option<(String, u64)>,
    size: (u16, u16),
    theme: Option<(String, String)>,
    sink: Sink,
    flow: Arc<Flow>,
}

impl Terminal {
    pub fn open(link: Arc<Link>, session: String, cols: u16, rows: u16, sink: Sink) -> Self {
        let (commands, inbox) = mpsc::unbounded_channel();
        let flow = Arc::new(Flow::default());
        let state = State {
            session,
            position: None,
            size: (cols, rows),
            theme: None,
            sink,
            flow: Arc::clone(&flow),
        };
        Self { commands, flow, task: tokio::spawn(state.run(link, inbox)) }
    }

    pub fn input(&self, data: Vec<u8>) {
        let _ = self.commands.send(Command::Input(data));
    }

    pub fn resize(&self, cols: u16, rows: u16) {
        let _ = self.commands.send(Command::Resize(cols, rows));
    }

    /// Couleurs de l'interface, pour les programmes qui s'y adaptent.
    pub fn theme(&self, foreground: String, background: String) {
        let _ = self.commands.send(Command::Theme(foreground, background));
    }

    /// L'interface a fini de dessiner `size` octets.
    pub fn drawn(&self, size: usize) {
        let update = |pending: usize| Some(pending.saturating_sub(size));
        let _ = self.flow.pending.try_update(Ordering::AcqRel, Ordering::Acquire, update);
        self.flow.drained.notify_one();
    }
}

impl State {
    fn notify(&self, notice: &Notice) {
        let mut message = vec![NOTICE];
        if serde_json::to_writer(&mut message, notice).is_ok() {
            (self.sink)(message);
        }
    }

    async fn run(mut self, link: Arc<Link>, mut inbox: mpsc::UnboundedReceiver<Command>) {
        let mut status = link.status();
        loop {
            let online = status.wait_for(|status| matches!(status, Status::Online { .. }));
            // La saisie faite pendant une coupure est écartée : l'exécuter plus tard surprendrait.
            tokio::select! {
                result = online => if result.is_err() { return },
                command = inbox.recv() => match command {
                    Some(command) => { self.remember(&command); continue }
                    None => return,
                }
            }
            match link.socket(&self.path()).await {
                Ok(socket) => {
                    if matches!(self.follow(socket, &mut inbox).await, End::Finished) {
                        return;
                    }
                }
                Err(failure) if permanent(&failure) => {
                    self.notify(&Notice::Failed { failure });
                    return;
                }
                Err(_) => {}
            }
            self.notify(&Notice::Reconnecting);
            link.poke();
            tokio::time::sleep(Duration::from_millis(400)).await;
        }
    }

    fn path(&self) -> String {
        let (cols, rows) = self.size;
        let mut path = format!("/v1/sessions/{}/stream?cols={cols}&rows={rows}", self.session);
        if let Some((epoch, since)) = &self.position {
            path.push_str(&format!("&since={since}&epoch={epoch}"));
        }
        path
    }

    fn remember(&mut self, command: &Command) {
        match command {
            Command::Resize(cols, rows) => self.size = (*cols, *rows),
            Command::Theme(front, back) => self.theme = Some((front.clone(), back.clone())),
            Command::Input(_) => {}
        }
    }

    async fn follow(
        &mut self,
        socket: Socket,
        inbox: &mut mpsc::UnboundedReceiver<Command>,
    ) -> End {
        let (mut output, mut input) = socket.split();
        if let Some((foreground, background)) = self.theme.clone() {
            let theme = ClientMessage::Theme { foreground, background };
            if output.send(control(&theme)).await.is_err() {
                return End::Lost;
            }
        }
        let flow = Arc::clone(&self.flow);
        loop {
            let paused = flow.pending.load(Ordering::Acquire) > MAX_PENDING;
            tokio::select! {
                message = input.next(), if !paused => {
                    let Some(Ok(message)) = message else { return End::Lost };
                    if let Some(end) = self.receive(message) {
                        return end;
                    }
                }
                () = flow.drained.notified(), if paused => {}
                () = tokio::time::sleep(SILENCE_LIMIT), if !paused => return End::Lost,
                command = inbox.recv() => {
                    let Some(command) = command else { return End::Finished };
                    self.remember(&command);
                    let message = match command {
                        Command::Input(data) => Message::Binary(data.into()),
                        Command::Resize(cols, rows) => control(&ClientMessage::Resize { cols, rows }),
                        Command::Theme(foreground, background) => {
                            control(&ClientMessage::Theme { foreground, background })
                        }
                    };
                    if output.send(message).await.is_err() {
                        return End::Lost;
                    }
                }
            }
        }
    }

    fn receive(&mut self, message: Message) -> Option<End> {
        match message {
            Message::Binary(frame) => {
                let (kind, seq, data) = decode_frame(&frame)?;
                let (epoch, position) = self.position.as_mut()?;
                let _ = epoch;
                let kind = match kind {
                    FRAME_SNAPSHOT => {
                        *position = seq;
                        SNAPSHOT
                    }
                    FRAME_OUTPUT => {
                        *position = seq + data.len() as u64;
                        OUTPUT
                    }
                    _ => return None,
                };
                let mut message = Vec::with_capacity(data.len() + 1);
                message.push(kind);
                message.extend_from_slice(data);
                self.flow.pending.fetch_add(data.len(), Ordering::AcqRel);
                (self.sink)(message);
            }
            Message::Text(text) => match serde_json::from_str(&text) {
                Ok(ServerMessage::Hello { epoch, resumed, cols, rows, .. }) => {
                    let since = self.position.take().map_or(0, |(_, since)| since);
                    self.position = Some((epoch, if resumed { since } else { 0 }));
                    self.notify(&size(cols, rows));
                    self.notify(&Notice::Live);
                }
                Ok(
                    ServerMessage::Snapshot { cols, rows } | ServerMessage::Resized { cols, rows },
                ) => {
                    self.notify(&size(cols, rows));
                }
                Ok(ServerMessage::Ended { interrupted }) => {
                    self.notify(&Notice::Ended { interrupted });
                    return Some(End::Finished);
                }
                Err(_) => {}
            },
            Message::Close(_) => return Some(End::Lost),
            _ => {}
        }
        None
    }
}

/// Une taille annoncée par le serveur réserve de la mémoire dans l'interface : elle est bornée.
fn size(cols: u16, rows: u16) -> Notice {
    Notice::Size { cols: cols.clamp(1, 1000), rows: rows.clamp(1, 1000) }
}

fn control(message: &ClientMessage) -> Message {
    Message::Text(serde_json::to_string(message).unwrap_or_default().into())
}

fn permanent(failure: &Failure) -> bool {
    ["session_not_found", "session_interrupted", "unauthorized"].contains(&&*failure.code)
}
